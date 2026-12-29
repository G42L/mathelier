//! In a file of its own, because the language counts for the whole process.

use mathelier_core::session::Session;
use serde_json::{json, Value};
use std::collections::HashMap;

fn words(code: &str) -> HashMap<String, String> {
    let path = format!("{}/../../android/app/src/main/assets/i18n/{code}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn call(s: &mut Session, request: Value) -> Value {
    serde_json::from_str(&s.call(&request.to_string())).unwrap()
}

#[test]
fn messages_in_other_languages() {
    let mut s = Session::default();
    let prepare = json!({ "op": "prepare", "input": "[1,2]+[1,2,3]" });
    assert_eq!(call(&mut s, prepare.clone())["error"], "The sizes don't fit: a list of 2 and a list of 3 can't be added or subtracted");
    call(&mut s, json!({ "op": "set_words", "words": words("sv") }));
    assert_eq!(
        call(&mut s, prepare.clone())["error"],
        "Storlekarna passar inte ihop: en lista med 2 och en lista med 3 kan inte adderas eller subtraheras"
    );
    assert_eq!(call(&mut s, json!({ "op": "prepare", "input": "sin(" }))["error"], "Syntaxfel: ')' saknas");
    assert_eq!(call(&mut s, json!({ "op": "geometry" }))["ok"]["hint"], "Välj ett verktyg för att börja rita");
    call(&mut s, json!({ "op": "set_words", "words": {} }));
    assert!(call(&mut s, prepare)["error"].as_str().unwrap().starts_with("The sizes"));
}
