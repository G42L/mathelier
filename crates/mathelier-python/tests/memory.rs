//! A script that takes all the memory it can get ends its own process.

use mathelier_python::memory::Limited;
use mathelier_python::{Host, Program, Python};
use std::process::Command;
use std::rc::Rc;

#[global_allocator]
static MEMORY: Limited = Limited::new(400_000_000);

struct Stdout;

impl Host for Stdout {
    fn write(&self, text: &str, _error: bool) {
        print!("{text}");
    }
    fn input(&self) -> Option<String> {
        None
    }
    fn event(&self, _json: &str) {}
}

#[test]
fn a_runaway_script_is_stopped() {
    const CHILD: &str = "RUN_THIS_SCRIPT";
    if let Ok(source) = std::env::var(CHILD) {
        Python::run(Program { name: "main".into(), source, ..Default::default() }, Rc::new(Stdout));
        return;
    }
    let run = |source: &str| {
        let me = std::env::current_exe().unwrap();
        Command::new(me).arg("--nocapture").env(CHILD, source).output().unwrap()
    };
    // Generous for ordinary scripts.
    let fine = run("x = list(range(2_000_000)); print('sum', sum(x))");
    assert!(fine.status.success() && String::from_utf8_lossy(&fine.stdout).contains("sum 1999999000000"), "{fine:?}");
    for source in ["x = []\nwhile True: x.append('a' * 1000000)", "x = [1]\nwhile True: x += x", "x = 'ab'\nwhile True: x += x"] {
        let start = std::time::Instant::now();
        let out = run(source);
        let caught = String::from_utf8_lossy(&out.stdout).contains("MemoryError");
        assert!(!out.status.success() || caught, "{source}: {out:?}");
        assert!(start.elapsed().as_secs() < 20, "{source}");
    }
}
