use mathelier_core::session::Session;
use serde_json::{json, Value};

fn ask(s: &mut Session, request: Value) -> Result<Value, String> {
    let answer: Value = serde_json::from_str(&s.call(&request.to_string())).unwrap();
    match answer.get("error") {
        Some(e) => Err(e.as_str().unwrap().into()),
        None => Ok(answer["ok"].clone()),
    }
}

fn values(s: &mut Session) -> Value {
    let script = json!({"op": "set_script", "name": "main", "source": ""});
    ask(s, script).unwrap();
    ask(s, json!({"op": "prepare_script", "name": "main"})).unwrap()["values"].clone()
}

#[test]
fn scripts_are_kept() {
    let mut s = Session::default();
    for (name, source) in [("main", "print(1)"), ("tools", "k = 1"), ("main", "print(2)")] {
        ask(&mut s, json!({"op": "set_script", "name": name, "source": source})).unwrap();
    }
    let saved = s.document.save();
    let again = mathelier_core::document::Document::load(&saved).unwrap();
    assert_eq!(again.scripts, s.document.scripts);
    assert_eq!(again.scripts[0].source, "print(2)");
    let p = ask(&mut s, json!({"op": "prepare_script", "name": "main"})).unwrap();
    assert_eq!((&p["source"], &p["scripts"]), (&json!("print(2)"), &json!({"tools": "k = 1"})));

    for bad in ["", "two words", "1st", "é", "a.py", "tools"] {
        assert!(ask(&mut s, json!({"op": "rename_script", "from": "main", "to": bad})).is_err(), "{bad}");
    }
    ask(&mut s, json!({"op": "rename_script", "from": "main", "to": "first"})).unwrap();
    ask(&mut s, json!({"op": "delete_script", "name": "tools"})).unwrap();
    assert_eq!(ask(&mut s, json!({"op": "scripts"})).unwrap(), json!([{"name": "first", "source": "print(2)"}]));
    let long = "x".repeat(100_001);
    assert!(ask(&mut s, json!({"op": "set_script", "name": "first", "source": long})).is_err());
}

#[test]
fn variables_and_columns_go_both_ways() {
    let mut s = Session::default();
    for (name, value) in [("a", "5.0"), ("third", "1/3"), ("l", "[1,-0.5,1e-05]"), ("none", "[]"), ("big", "1e+30")] {
        ask(&mut s, json!({"op": "put", "name": name, "value": value})).unwrap();
    }
    ask(&mut s, json!({"op": "paste", "column": 0, "row": 0, "text": "1\t4\n2\t\n3\t6"})).unwrap();
    let v = values(&mut s);
    assert_eq!(v["a"], 5.0);
    assert_eq!(v["third"], 1.0 / 3.0);
    assert_eq!(v["l"], json!([1.0, -0.5, 1e-5]));
    assert_eq!(v["none"], json!([]));
    assert_eq!(v["big"], 1e30);
    assert_eq!((&v["A"], &v["B"]), (&json!([1.0, 2.0, 3.0]), &json!([4.0, 6.0])));

    // Only numbers get in: the text ends up in the CAS.
    for bad in ["x", "", "1;purge(a)", "[1,[2]]", "1+", "sin(1)", "/2", "1/", "[1", "--1", "e", "inf"] {
        let r = ask(&mut s, json!({"op": "put", "name": "b", "value": bad}));
        assert!(r.is_err(), "{bad}");
    }
    for bad in ["pi", "sin", "1a", "a b", "x"] {
        let r = ask(&mut s, json!({"op": "put", "name": bad, "value": "1"}));
        assert!(r.is_err(), "{bad}");
    }
}

#[test]
fn scripts_get_functions() {
    let mut s = Session::default();
    let commit = json!({"op": "commit", "input": "f(x):=a*x^2", "result": {"Ok": {"exact": "f(x):=a*x^2", "approx": null}}});
    ask(&mut s, commit).unwrap();
    ask(&mut s, json!({"op": "put", "name": "a", "value": "2"})).unwrap();
    ask(&mut s, json!({"op": "set_degrees", "degrees": true})).unwrap();
    ask(&mut s, json!({"op": "set_script", "name": "main", "source": ""})).unwrap();
    let program = ask(&mut s, json!({"op": "prepare_script", "name": "main"})).unwrap();
    assert_eq!(program["definitions"]["f"]["params"], json!(["x"]));
    assert_eq!(program["definitions"]["a"]["body"], "2");
    assert_eq!(program["degrees"], true);
}
