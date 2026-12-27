//! Giac behind the engine-neutral [`CasEngine`] trait.
//!
//! Giac keeps global state and recurses deeply, so one dedicated thread with
//! a large stack owns it for the lifetime of the process.

use cas_core::{validate, CasEngine, CasError, Evaluation};
// Not called from Rust, but this makes Cargo link Giac.
use giac_sys as _;
use std::ffi::{c_char, c_double, c_int, CStr, CString};
use std::sync::{mpsc, OnceLock};
use std::time::Duration;

const STACK_BYTES: usize = 64 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy)]
struct GbResult {
    status: c_int,
    exact: *mut c_char,
    approx: *mut c_char,
}

extern "C" {
    fn gb_eval(
        setup: *const *const c_char,
        count: c_int,
        input: *const c_char,
        limit_seconds: c_double,
    ) -> GbResult;
    fn gb_free(r: GbResult);
}

struct Job {
    setup: Vec<CString>,
    input: CString,
    limit: Duration,
    reply: mpsc::Sender<Result<Evaluation, CasError>>,
}

fn worker() -> &'static mpsc::Sender<Job> {
    static WORKER: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("giac".into())
            .stack_size(STACK_BYTES)
            .spawn(move || {
                for job in rx {
                    let _ = job.reply.send(call(&job.setup, &job.input, job.limit));
                }
            })
            .expect("cannot start the Giac thread");
        tx
    })
}

/// Must only run on the Giac thread.
fn call(setup: &[CString], input: &CStr, limit: Duration) -> Result<Evaluation, CasError> {
    let setup: Vec<*const c_char> = setup.iter().map(|s| s.as_ptr()).collect();
    // SAFETY: `setup` and `input` are NUL-terminated and outlive the call. The bridge
    // catches every C++ exception and returns null or malloc'ed strings,
    // which are copied before `gb_free` releases them exactly once.
    unsafe {
        let raw = gb_eval(setup.as_ptr(), setup.len() as c_int, input.as_ptr(), limit.as_secs_f64());
        let text = |p: *const c_char| {
            (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
        };
        let (exact, approx) = (text(raw.exact), text(raw.approx));
        gb_free(raw);
        let exact = exact.unwrap_or_default();
        match raw.status {
            0 => Ok(Evaluation { exact, approx }),
            1 => Err(CasError::Syntax(exact)),
            3 => Err(CasError::Timeout),
            _ => Err(CasError::Evaluation(exact)),
        }
    }
}

/// Handle to the process-wide Giac thread.
#[derive(Default)]
pub struct GiacEngine;

impl CasEngine for GiacEngine {
    fn evaluate(
        &mut self,
        setup: &[String],
        input: &str,
        limit: Duration,
    ) -> Result<Evaluation, CasError> {
        let text = |s: &str| {
            Ok(CString::new(validate(s)?).expect("NUL rejected by validate"))
        };
        let input = text(input)?;
        let setup = setup.iter().map(|s| text(s)).collect::<Result<_, CasError>>()?;
        let (reply, answer) = mpsc::channel();
        worker().send(Job { setup, input, limit, reply }).map_err(|_| CasError::Crashed)?;
        answer.recv().map_err(|_| CasError::Crashed)?
    }
}
