use cas_core::{CasEngine, CasError};
use cas_worker::IsolatedEngine;
use std::time::{Duration, Instant};

fn engine() -> IsolatedEngine {
    IsolatedEngine::new(env!("CARGO_BIN_EXE_cas-worker"))
}

const LIMIT: Duration = Duration::from_secs(2);

#[test]
fn evaluates_in_another_process() {
    let mut cas = engine();
    assert_eq!(cas.evaluate(&[], "6*7", LIMIT).unwrap().exact, "42");
    assert_ne!(cas.process_id(), Some(std::process::id()));
}

/// Giac's own time limit does not stop this one: only killing it works.
#[test]
fn endless_recursion_is_killed_and_the_engine_restarts() {
    let mut cas = engine();
    let setup = ["f(x):=f(x+1)".to_string()];
    let start = Instant::now();
    assert_eq!(cas.evaluate(&setup, "f(1)", LIMIT), Err(CasError::Timeout));
    assert!(start.elapsed() < Duration::from_secs(6));
    assert_eq!(cas.evaluate(&[], "1+1", LIMIT).unwrap().exact, "2");
}

#[test]
fn a_crash_is_an_error_and_the_engine_restarts() {
    let mut cas = engine();
    cas.evaluate(&[], "1+1", LIMIT).unwrap();
    let pid = cas.process_id().unwrap() as libc::pid_t;
    // SIGABRT is what a failed C++ assertion raises.
    // SAFETY: signals our own child process.
    unsafe { libc::kill(pid, libc::SIGABRT) };
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(cas.evaluate(&[], "1+1", LIMIT), Err(CasError::Crashed));
    assert_eq!(cas.evaluate(&[], "1+1", LIMIT).unwrap().exact, "2");
}
