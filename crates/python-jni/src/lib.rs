//! JNI entry points for `io.github.g42l.mathelier.python.NativePython`. Call them from one
//! thread with a large stack; it owns the interpreter.

use jni::objects::{GlobalRef, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use mathelier_python::memory::Limited;
use mathelier_python::{Host, Program, Python};
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

/// Enough for lists of millions of numbers, and little enough to leave the app
/// alone on a phone with 2 GB.
#[global_allocator]
static MEMORY: Limited = Limited::new(400_000_000);

thread_local! {
    /// Not dropped when the thread ends: by then, the thread's data that
    /// RustPython needs for that may be gone, and Rust would abort.
    static PYTHON: RefCell<Option<ManuallyDrop<Python>>> = const { RefCell::new(None) };
}

struct JavaHost {
    vm: JavaVM,
    host: GlobalRef,
}

impl JavaHost {
    fn call(&self, method: &str, text: &str, error: Option<bool>) {
        let Ok(mut env) = self.vm.get_env() else { return };
        // Frees the text's reference: a script can print for hours.
        let _ = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
            let text = env.new_string(text)?;
            match error {
                Some(e) => env.call_method(&self.host, method, "(Ljava/lang/String;Z)V", &[(&text).into(), e.into()])?,
                None => env.call_method(&self.host, method, "(Ljava/lang/String;)V", &[(&text).into()])?,
            };
            Ok(())
        });
        let _ = env.exception_clear();
    }
}

impl Host for JavaHost {
    fn write(&self, text: &str, error: bool) {
        self.call("write", text, Some(error));
    }

    fn event(&self, json: &str) {
        self.call("event", json, None);
    }

    fn input(&self) -> Option<String> {
        let mut env = self.vm.get_env().ok()?;
        let line = env
            .with_local_frame(8, |env| -> jni::errors::Result<Option<String>> {
                let line = env.call_method(&self.host, "input", "()Ljava/lang/String;", &[] as &[JValue])?.l()?;
                if line.is_null() {
                    return Ok(None);
                }
                Ok(Some(env.get_string(&JString::from(line))?.into()))
            })
            .ok()
            .flatten();
        let _ = env.exception_clear();
        line
    }
}

/// Rust aborts when it runs out of memory. To Android that is a crash of the
/// app: it may tell the user so, and after a few it stops restarting Python.
/// This process only exists for the script, so it can just end instead.
#[cfg(target_os = "android")]
fn end_quietly_without_memory() {
    use mathelier_python::memory::REFUSED;
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::OnceLock;

    static PREVIOUS: OnceLock<libc::sigaction> = OnceLock::new();

    extern "C" fn aborted(_signal: libc::c_int) {
        // SAFETY: all of this is allowed in a signal handler.
        unsafe {
            if REFUSED.load(Relaxed) {
                libc::_exit(1);
            }
            // A real crash: let Android report it.
            if let Some(previous) = PREVIOUS.get() {
                libc::sigaction(libc::SIGABRT, previous, std::ptr::null_mut());
                libc::raise(libc::SIGABRT);
            }
        }
    }

    PREVIOUS.get_or_init(|| {
        // SAFETY: zeros are a valid `sigaction`, and the handler lives forever.
        unsafe {
            let mut previous: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGABRT, std::ptr::null(), &mut previous);
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = aborted as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_ONSTACK;
            libc::sigaction(libc::SIGABRT, &action, std::ptr::null_mut());
            previous
        }
    });
}

#[cfg(not(target_os = "android"))]
fn end_quietly_without_memory() {}

/// Rust prints panics to a place where Android shows them to nobody.
#[cfg(target_os = "android")]
fn log_panics() {
    use std::ffi::{c_char, c_int, CString};
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    const ERROR: c_int = 6;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let text = CString::new(info.to_string().replace('\0', " ")).expect("no zeros are left");
            // SAFETY: both strings end with a zero and outlive the call.
            unsafe { __android_log_write(ERROR, c"MathelierPython".as_ptr(), text.as_ptr()) };
        }));
    });
}

#[cfg(not(target_os = "android"))]
fn log_panics() {}

fn with_host(mut env: JNIEnv, text: JString, host: JObject, run: impl FnOnce(String, Rc<dyn Host>)) {
    let connect = |env: &mut JNIEnv| -> jni::errors::Result<(String, Rc<JavaHost>)> {
        let text = env.get_string(&text)?.into();
        Ok((text, Rc::new(JavaHost { vm: env.get_java_vm()?, host: env.new_global_ref(host)? })))
    };
    let Ok((text, host)) = connect(&mut env) else { return };
    log_panics();
    end_quietly_without_memory();
    // A panic must never unwind into the JVM.
    if catch_unwind(AssertUnwindSafe(|| run(text, host.clone()))).is_err() {
        host.write("The Python interpreter failed. Run the script again.\n", true);
    }
}

/// `program` is a [`Program`] as JSON.
#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_python_NativePython_run(
    env: JNIEnv,
    _this: JObject,
    program: JString,
    host: JObject,
) {
    with_host(env, program, host, |program, host| {
        drop(PYTHON.take().map(ManuallyDrop::into_inner));
        match serde_json::from_str::<Program>(&program) {
            Ok(program) => PYTHON.set(Some(ManuallyDrop::new(Python::run(program, host)))),
            Err(e) => host.write(&format!("{e}\n"), true),
        }
    });
}

/// The memory in use, in bytes.
#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_python_NativePython_usedMemory(_env: JNIEnv, _this: JObject) -> i64 {
    MEMORY.used() as i64
}

/// Runs a line with the variables of the last script.
#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_python_NativePython_line(env: JNIEnv, _this: JObject, line: JString, host: JObject) {
    with_host(env, line, host, |line, host| {
        PYTHON.with_borrow_mut(|python| match python {
            Some(python) => python.line(&line, host),
            None => *python = Some(ManuallyDrop::new(Python::run(Program { source: line, ..Default::default() }, host))),
        });
    });
}
