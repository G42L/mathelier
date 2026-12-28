//! The app replaces a Python process that holds more than 100 MB between
//! scripts. An idle one has to stay well below that.

use mathelier_python::memory::Limited;
use mathelier_python::{Host, Program, Python};
use std::rc::Rc;

#[global_allocator]
static MEMORY: Limited = Limited::new(400_000_000);

struct Silent;

impl Host for Silent {
    fn write(&self, _text: &str, _error: bool) {}
    fn input(&self) -> Option<String> {
        None
    }
    fn event(&self, _json: &str) {}
}

#[test]
fn idle_python_is_small() {
    let run = |source: &str| Python::run(Program { source: source.into(), ..Default::default() }, Rc::new(Silent));
    let python = run("from mathelier import *\nimport math, random, statistics, fractions, decimal, json, re, datetime");
    let first = MEMORY.used();
    println!("one: {} MB", first / 1_000_000);
    assert!(first < 60_000_000, "{first}");
    drop(python);
    let runs = 20;
    for _ in 0..runs {
        drop(run("import math, random; print(random.random())"));
    }
    println!("each run leaves {} kB", (MEMORY.used().saturating_sub(first)) / runs / 1000);
}
