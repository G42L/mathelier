//! Runs Python scripts with RustPython, cut off from the system. Everything a
//! script does reaches the app through a [`Host`].
//!
//! A script can't be interrupted from outside: run it in a process that can be
//! killed.

pub mod memory;

use mathelier_core::eval::{constant, Definition, Definitions};
use mathelier_core::parse::Ast;
use rustpython_vm::builtins::{PyBaseExceptionRef, PyStrRef};
use rustpython_vm::compiler::Mode;
use rustpython_vm::scope::Scope;
use rustpython_vm::{AsObject, Interpreter, PyObjectRef, PyResult, VirtualMachine};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The app's side of a running script.
pub trait Host {
    /// Printed text; `error` for error messages.
    fn write(&self, text: &str, error: bool);
    /// Waits for a line from the user. `None` if there won't be one.
    fn input(&self) -> Option<String>;
    /// Something for the app to act on, as a JSON object with a `type`:
    /// `put` (`name`, `value`), `plot` (`series`) or `line`, the line of the
    /// script where it failed.
    fn event(&self, json: &str);
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Program {
    pub name: String,
    pub source: String,
    /// The user's other scripts, which this one can import.
    #[serde(default)]
    pub scripts: BTreeMap<String, String>,
    /// Numbers and lists of numbers for `mathelier.get`.
    #[serde(default)]
    pub values: serde_json::Map<String, serde_json::Value>,
    /// The calculator's functions, and the variables that they use.
    #[serde(default)]
    pub definitions: Definitions,
    /// Whether those functions take angles in degrees.
    #[serde(default)]
    pub degrees: bool,
}

thread_local! {
    static HOST: RefCell<Option<Rc<dyn Host>>> = const { RefCell::new(None) };
    static VALUES: RefCell<String> = const { RefCell::new(String::new()) };
    static DEFINITIONS: RefCell<Definitions> = RefCell::new(Definitions::new());
}

/// Names of the functions with those of their parameters, as JSON.
fn functions() -> String {
    DEFINITIONS.with_borrow(|all| {
        let functions = all.iter().filter(|(_, d)| !d.params.is_empty());
        let shown = functions.map(|(name, d)| (name.clone(), serde_json::json!({ "params": d.params, "body": d.body })));
        serde_json::Value::Object(shown.collect()).to_string()
    })
}

/// The value of a function, as `{"value": 2.5}`, without a value if there is
/// none, or as `{"error": "…"}`. `arguments` is a JSON list.
fn call(name: &str, arguments: &str) -> String {
    let arguments: Vec<f64> = serde_json::from_str(arguments).unwrap_or_default();
    let ast = Ast::Call(name.into(), arguments.into_iter().map(Ast::Num).collect());
    let answer = match DEFINITIONS.with_borrow(|all| constant(&ast, all)) {
        // Not a number becomes null.
        Ok(value) => serde_json::json!({ "value": value }),
        Err(message) => serde_json::json!({ "error": message }),
    };
    answer.to_string()
}

/// Variables that a script stores also count for functions.
fn define(name: &str, value: &str) {
    let definition = Definition { params: Vec::new(), body: value.into(), approx: None };
    DEFINITIONS.with_borrow_mut(|all| {
        if all.get(name).is_none_or(|d| d.params.is_empty()) {
            all.insert(name.into(), definition);
        }
    });
}

fn host() -> Rc<dyn Host> {
    HOST.with_borrow(|h| h.clone()).expect("a script runs with a host")
}

/// Makes `h` the host until this is dropped.
struct Connected;

impl Connected {
    fn new(h: Rc<dyn Host>) -> Self {
        HOST.set(Some(h));
        Connected
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        HOST.set(None);
    }
}

/// An interpreter with a script's variables. Lines can be run after the script.
pub struct Python {
    interpreter: Interpreter,
    scope: Scope,
    name: String,
}

impl Python {
    /// Starts afresh and runs a program to its end.
    pub fn run(program: Program, h: Rc<dyn Host>) -> Python {
        let _connected = Connected::new(h);
        VALUES.set(serde_json::Value::Object(program.values).to_string());
        let mut definitions = program.definitions;
        definitions.degrees = program.degrees;
        DEFINITIONS.set(definitions);
        let builder = Interpreter::builder(Default::default());
        let native = rustpython_stdlib::stdlib_module_defs(&builder.ctx);
        let interpreter = builder
            .add_native_modules(&native)
            .add_frozen_modules(include!(concat!(env!("OUT_DIR"), "/frozen.rs")))
            .build();
        let scripts = serde_json::to_string(&program.scripts).expect("text always serializes");
        let scope = interpreter.enter(|vm| {
            let prepare = || -> PyResult<Scope> {
                add_host_module(vm)?;
                vm.import("_prelude", 0)?.get_attr("setup", vm)?.call((scripts,), vm)?;
                vm.new_scope_with_main()
            };
            prepare().unwrap_or_else(|e| {
                // Only possible if a module is missing from the build.
                let mut text = String::new();
                let _ = vm.write_exception(&mut text, &e);
                host().write(&format!("Python can't start: {text}"), true);
                vm.new_scope_with_builtins()
            })
        });
        let python = Python { interpreter, scope, name: program.name };
        python.execute(&program.source, Mode::Exec, &python.name);
        python
    }

    /// Runs a line and prints its value, like Python's own console.
    pub fn line(&self, line: &str, h: Rc<dyn Host>) {
        let _connected = Connected::new(h);
        self.execute(line, Mode::Single, "console");
    }

    fn execute(&self, source: &str, mode: Mode, path: &str) {
        self.interpreter.enter(|vm| {
            let result = vm
                .compile(source, mode, path.to_owned())
                .map_err(|e| e.into_pyexception(vm, Some(source)))
                .and_then(|code| vm.run_code_obj(code, self.scope.clone()));
            if let Err(e) = result {
                self.report(e, vm);
            }
            if let Err(e) = vm.import("_prelude", 0).and_then(|p| p.get_attr("finish", vm)?.call((), vm)) {
                self.report(e, vm);
            }
        });
    }

    fn report(&self, e: PyBaseExceptionRef, vm: &VirtualMachine) {
        let args = (e.clone(), self.name.clone());
        let shown = vm.import("_prelude", 0).and_then(|p| p.get_attr("failed", vm)?.call(args, vm));
        if shown.is_err() {
            host().write(&format!("{}\n", e.class().name()), true);
        }
    }
}

fn add_host_module(vm: &VirtualMachine) -> PyResult<()> {
    let module = vm.new_module("_host", vm.ctx.new_dict(), None);
    let write = vm.new_function("write", |kind: PyStrRef, text: PyStrRef| {
        host().write(&text.to_string_lossy(), kind.to_string_lossy() == "error");
    });
    let input = vm.new_function("input", || host().input());
    let event = vm.new_function("event", |json: PyStrRef| host().event(&json.to_string_lossy()));
    let values = vm.new_function("values", || VALUES.with_borrow(Clone::clone));
    let own = vm.new_function("functions", functions);
    let call = vm.new_function("call", |name: PyStrRef, arguments: PyStrRef| {
        call(&name.to_string_lossy(), &arguments.to_string_lossy())
    });
    let define = vm.new_function("define", |name: PyStrRef, value: PyStrRef| {
        define(&name.to_string_lossy(), &value.to_string_lossy());
    });
    let functions: [(&str, PyObjectRef); 7] = [
        ("write", write.into()),
        ("input", input.into()),
        ("event", event.into()),
        ("values", values.into()),
        ("functions", own.into()),
        ("call", call.into()),
        ("define", define.into()),
    ];
    for (name, function) in functions {
        module.set_attr(vm.ctx.intern_str(name), function, vm)?;
    }
    vm.sys_module.get_attr("modules", vm)?.set_item("_host", module.into(), vm)
}
