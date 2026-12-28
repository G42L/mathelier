//! Runs a file with the app's interpreter: `cargo run --release --example script file.py`

use mathelier_python::{Host, Program, Python};
use std::io::BufRead;
use std::rc::Rc;

struct Terminal;

impl Host for Terminal {
    fn write(&self, text: &str, error: bool) {
        if error { eprint!("{text}") } else { print!("{text}") }
    }
    fn input(&self) -> Option<String> {
        std::io::stdin().lock().lines().next()?.ok()
    }
    fn event(&self, json: &str) {
        println!("[{json}]");
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("the path of a script");
    let source = std::fs::read_to_string(&path).expect("a readable script");
    Python::run(Program { name: "main".into(), source, ..Default::default() }, Rc::new(Terminal));
}
