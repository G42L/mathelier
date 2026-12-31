use mathelier_python::{Host, Program, Python};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Default)]
struct Recorder {
    text: RefCell<String>,
    errors: RefCell<String>,
    events: RefCell<Vec<serde_json::Value>>,
    answers: RefCell<VecDeque<String>>,
}

impl Host for Recorder {
    fn write(&self, text: &str, error: bool) {
        if error { &self.errors } else { &self.text }.borrow_mut().push_str(text);
    }
    fn input(&self) -> Option<String> {
        self.answers.borrow_mut().pop_front()
    }
    fn event(&self, json: &str) {
        self.events.borrow_mut().push(serde_json::from_str(json).unwrap());
    }
}

fn program(source: &str) -> Program {
    Program { name: "main".into(), source: source.into(), ..Default::default() }
}

fn run_program(p: Program) -> (Python, Rc<Recorder>) {
    let r = Rc::new(Recorder::default());
    (Python::run(p, r.clone()), r)
}

fn output(source: &str) -> String {
    let (_, r) = run_program(program(source));
    assert_eq!(*r.errors.borrow(), "", "{source}");
    r.text.take()
}

fn errors(source: &str) -> String {
    run_program(program(source)).1.errors.take()
}

#[test]
fn scripts_print() {
    assert_eq!(output("print('Grüße', 1/4, 2**100)\nfor i in range(3): print(i, end=' ')"), "Grüße 0.25 1267650600228229401496703205376\n0 1 2 ");
    assert_eq!(output("if __name__ == '__main__': print(len(str(7**20000)))"), "16902\n");
}

#[test]
fn useful_modules_work() {
    let all = "math cmath random statistics fractions decimal itertools functools collections json re string \
               datetime calendar time operator heapq bisect numbers copy textwrap dataclasses enum typing \
               csv io hashlib secrets base64 pprint timeit abc contextlib struct array types traceback inspect \
               ast difflib colorsys graphlib unicodedata";
    let source = format!(
        "for m in {all:?}.split():\n  try: __import__(m)\n  except BaseException as e: print(m, repr(e))"
    );
    assert_eq!(output(&source), "");
    let source = "
from fractions import Fraction
from decimal import Decimal, getcontext
from dataclasses import dataclass
import datetime, math, random, statistics, re
print(Fraction(1, 3) + Fraction(1, 6), Decimal(1) / 3, math.gcd(12, 18), math.isclose(math.sin(math.pi / 6), .5))
print(statistics.mean([1, 2, 4]), round(statistics.stdev([1, 2, 4]), 6), statistics.linear_regression([1, 2, 3], [2, 4, 6]))
random.seed(1); a = random.random(); random.seed(1); print(a == random.random(), 0 <= random.randint(0, 9) <= 9)
print(datetime.date(2026, 12, 27).strftime('%d %B'), re.findall(r'\\d+', 'a1b22'))
@dataclass
class P:
    x: int
print(P(3), f'{math.pi:.3f}')
";
    assert_eq!(
        output(source),
        "1/2 0.3333333333333333333333333333 6 True\n2.3333333333333335 1.527525 \
         LinearRegression(slope=2.0, intercept=0.0)\nTrue True\n27 December ['1', '22']\nP(x=3) 3.142\n"
    );
}

/// `random` starts differently each time.
#[test]
fn random_is_random() {
    assert_ne!(output("import random; print(random.random())"), output("import random; print(random.random())"));
}

#[test]
fn there_is_no_way_out() {
    std::env::set_var("MATHELIER_SECRET", "42");
    for attempt in [
        "open('/etc/passwd')",
        "__import__('io').open('/etc/passwd')",
        "__import__('_io').open('/etc/passwd')",
        "__import__('_io').FileIO('/etc/passwd')",
        "__import__('os').listdir('/')",
        "__import__('os').system('ls')",
        "__import__('posix').listdir('/')",
        "__import__('socket').socket()",
        "__import__('_socket').socket()",
        "__import__('subprocess').run('ls')",
        "__import__('ctypes').CDLL(None)",
        "__import__('_ctypes').dlopen('libc.so.6', 0)",
        "__import__('_posixsubprocess')",
        "__import__('mmap')",
        "__import__('_thread').start_new_thread(print, (1,))",
        "__import__('_thread').start_joinable_thread(print)",
        "__import__('os').environ['MATHELIER_SECRET']",
    ] {
        let source = format!("try:\n  {attempt}\n  print('GOT OUT')\nexcept Exception as e: print('no')");
        assert_eq!(output(&source), "no\n", "{attempt}");
    }
}

#[test]
fn mistakes_are_explained_briefly() {
    let source = "def f(x):\n    return 1 / x\n\nprint('before')\nf(0)";
    let (_, r) = run_program(program(source));
    assert_eq!(*r.text.borrow(), "before\n");
    assert_eq!(*r.errors.borrow(), "ZeroDivisionError: division by zero\n  line 2, in f\n  line 5\n");
    assert_eq!(*r.events.borrow(), [serde_json::json!({"type": "line", "line": 2})]);

    let e = errors("x = 1\nif x = 2:\n  pass");
    assert!(e.starts_with("SyntaxError: ") && e.ends_with("\n  line 2\n"), "{e}");
    let e = errors("def f(): return f()\nf()");
    assert!(e.starts_with("RecursionError") && e.contains("more …"), "{e}");
    assert!(errors("import numpy").contains("numpy"));
    assert!(errors("open('x')").contains("no access to files"));
    assert!(errors("x = [0] * 10**14").starts_with("MemoryError"));
    assert_eq!(errors("import sys; sys.exit()"), "");
    assert_eq!(errors("exit_code = 3; raise SystemExit('enough')"), "enough\n");
    assert_eq!(
        errors("try: 1/0\nexcept ZeroDivisionError: [][0]"),
        "ZeroDivisionError: division by zero\n  line 1\nThen, while that was handled:\n\
         IndexError: list index out of range\n  line 2\n"
    );
    // Nested so deeply that a parser without a limit would run out of stack.
    assert!(errors(&format!("x={}1{}", "(".repeat(50_000), ")".repeat(50_000))).contains("Error"));
}

#[test]
fn input_waits_for_an_answer() {
    let r = Rc::new(Recorder::default());
    r.answers.borrow_mut().extend(["Ada".to_string(), "36".to_string()]);
    let source = "name = input('Name? ')\nage = int(input())\nprint(name, age + 1)\ninput()";
    Python::run(program(source), r.clone());
    assert_eq!(*r.text.borrow(), "Name? Ada 37\n");
    assert_eq!(*r.errors.borrow(), "EOFError\n  line 4\n");
}

#[test]
fn lines_continue_after_the_script() {
    let (python, r) = run_program(program("def twice(x): return 2 * x\na = 4"));
    for line in ["twice(a)", "a = 'b'", "twice(a)", "None", "a +", "nope", "_"] {
        python.line(line, r.clone());
    }
    assert_eq!(*r.text.borrow(), "8\n'bb'\n'bb'\n");
    let e = r.errors.borrow();
    assert!(e.contains("SyntaxError") && e.contains("NameError: name 'nope' is not defined"), "{e}");
    // The next run starts afresh.
    assert!(errors("print(a)").starts_with("NameError"));
}

#[test]
fn scripts_import_each_other() {
    let mut p = program("import tools\nfrom tools import double\nprint(double(tools.k))\ntools.broken()");
    let tools = "k = 21\ndef double(x): return 2 * x\ndef broken(): return [][1]\nif __name__ == '__main__': print('no')";
    p.scripts.insert("tools".into(), tools.into());
    let (_, r) = run_program(p);
    assert_eq!(*r.text.borrow(), "42\n");
    assert_eq!(*r.errors.borrow(), "IndexError: list index out of range\n  tools, line 3, in broken\n  line 4\n");
}

#[test]
fn the_calculator_is_within_reach() {
    let mut p = program(
        "from mathelier import *\nfrom fractions import Fraction\nprint(get('a') + 1, sum(get('weight')))\n\
         put('b', get('a') * 2)\nput('c', Fraction(1, 3))\nput('l', [1, 0.5, 10**20])\nprint(get('b'))\n\
         plot([1, 4, 9], label='squares')\nscatter([1, 2], [3, float('inf')])\nshow()\n\
         graph(lambda x: 1 / x, -1, 1, points=3)\nput('d', 1j)",
    );
    p.values = serde_json::from_str(r#"{"a": 2.5, "weight": [1, 2, 3]}"#).unwrap();
    let (python, r) = run_program(p);
    assert_eq!(*r.text.borrow(), "3.5 6\n5.0\n");
    assert!(r.errors.borrow().starts_with("TypeError: only real numbers"), "{:?}", r.errors);
    let events = r.events.borrow().clone();
    let puts: Vec<_> = events.iter().filter(|e| e["type"] == "put").map(|e| e["value"].as_str().unwrap()).collect();
    assert_eq!(puts, ["5.0", "1/3", "[1,0.5,100000000000000000000]"]);
    let plots: Vec<_> = events.iter().filter(|e| e["type"] == "plot").collect();
    assert_eq!(plots.len(), 2, "one shown, one at the end");
    assert_eq!(plots[0]["series"][0]["points"][2], serde_json::json!([2.0, 9.0]));
    assert_eq!(plots[0]["series"][1]["points"][1], serde_json::Value::Null);
    assert_eq!(plots[1]["series"][0]["points"][1], serde_json::Value::Null, "1/0 is a gap");
    python.line("get('nope')", r.clone());
    assert!(r.errors.borrow().contains("there are: a, b, c, l, weight"), "{:?}", r.errors);
}

#[test]
fn functions_of_the_calculator() {
    let mut p = program(
        "from mathelier import *\nf, g = get('f'), get('g')\nprint(f(2), g(3, 4), f)\nput('a', 10)\nprint(f(2))\n\
         print(get('step')(0.5), get('step')(3), get('sine')(90))\n\
         for bad in [lambda: f(1, 2), lambda: f('x'), lambda: get('root')(-1), lambda: get('hard')(1), lambda: get('open')(1), lambda: get('no')]:\n    \
         try:\n        bad()\n    except Exception as e:\n        print(type(e).__name__, e)\n\
         graph(get('root'), -1, 1, points=3)",
    );
    let define = |params: &[&str], body: &str| serde_json::json!({ "params": params, "body": body, "approx": null });
    p.degrees = true;
    p.values = serde_json::from_str(r#"{"a": 3}"#).unwrap();
    p.definitions = serde_json::from_value(serde_json::json!({
        "a": define(&[], "3"), "f": define(&["x"], "a*x^2"), "g": define(&["x", "y"], "sqrt(x^2+y^2)"),
        "step": define(&["x"], "piecewise(0<x<1,x,2)"), "sine": define(&["t"], "sin(t)"),
        "root": define(&["x"], "sqrt(x)"), "hard": define(&["x"], "desolve(y'=y,x)"), "open": define(&["x"], "x+k"),
    }))
    .unwrap();
    let (_, r) = run_program(p);
    assert_eq!(*r.errors.borrow(), "");
    let text = r.text.borrow().clone();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[..3], ["12.0 5.0 f(x) = a*x^2", "40.0", "0.5 2.0 1.0"]);
    assert_eq!(lines[3], "TypeError f() takes 1 number, not 2");
    assert_eq!(lines[4], "TypeError f() takes real numbers, not str");
    assert_eq!(lines[5], "ValueError root(-1) has no real value");
    assert!(lines[6].starts_with("RuntimeError hard() can't be calculated in a script"), "{}", lines[6]);
    assert_eq!(lines[7], "RuntimeError open() can't be calculated in a script: k has no value");
    assert!(lines[8].contains("no variable, function or column 'no'") && lines[8].contains("a, f, g,"), "{}", lines[8]);
    let plot = r.events.borrow().last().unwrap().clone();
    assert_eq!(plot["series"][0]["points"], serde_json::json!([null, [0.0, 0.0], [1.0, 1.0]]));
}

#[test]
fn many_runs_in_a_row() {
    for i in 0..30 {
        assert_eq!(output(&format!("import random, math\nprint({i})")), format!("{i}\n"));
    }
}
