//! Notes, calculated by the real CAS.

use cas_core::CasEngine;
use cas_giac::GiacEngine;
use mathelier_core::session::Session;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Default)]
struct Page {
    s: Session,
    evaluations: usize,
}

impl Page {
    fn call(&mut self, r: Value) -> Result<Value, String> {
        let a: Value = serde_json::from_str(&self.s.call(&r.to_string())).unwrap();
        match a["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(a["ok"].clone()),
        }
    }

    fn notes(&mut self) -> Vec<Value> {
        self.call(json!({ "op": "notes" })).unwrap()["notes"].as_array().unwrap().clone()
    }

    /// Like the app: the first one that isn't up to date, until all are.
    fn settle(&mut self) -> Vec<Value> {
        for _ in 0..500 {
            let notes = self.notes();
            let Some(entry) = notes.iter().map(|n| &n["entry"]).find(|e| e["stale"] == true) else { return notes };
            let r = self.call(json!({ "op": "prepare_entry", "id": entry["id"] })).unwrap();
            let setup: Vec<String> = serde_json::from_value(r["setup"].clone()).unwrap();
            let result = GiacEngine.evaluate(&setup, r["input"].as_str().unwrap(), Duration::from_secs(10));
            self.evaluations += 1;
            self.call(json!({ "op": "update_entry", "id": entry["id"], "setup": setup, "result": result })).unwrap();
        }
        panic!("goes round in circles");
    }

    fn add(&mut self, kind: &str, text: &str, after: Option<u64>) -> u64 {
        self.call(json!({ "op": "add_note", "kind": kind, "text": text, "after": after })).unwrap().as_u64().unwrap()
    }

    fn formula(&mut self, text: &str) -> u64 {
        self.add("formula", text, None)
    }

    /// Results, from top to bottom.
    fn results(&mut self) -> Vec<String> {
        let text = |n: &Value| match &n["entry"]["outcome"] {
            o if o["type"] == "value" => o["exact"].as_str().unwrap().to_string(),
            o if o["type"] == "error" => format!("error: {}", o["message"].as_str().unwrap()),
            o if o["type"] == "defined" => "defined".into(),
            _ => n["text"].as_str().unwrap().into(),
        };
        self.settle().iter().map(text).collect()
    }

    fn do_(&mut self, op: Value) {
        self.call(op).unwrap();
    }
}

#[test]
fn formulas_follow_their_variables() {
    let mut p = Page::default();
    p.add("text", "A ball falls", None);
    p.formula("h:=20");
    p.formula("g:=9.81");
    p.formula("f(t):=h-g*t^2/2");
    let t = p.formula("t1:=sqrt(2h/10)");
    p.formula("t1^2");
    p.formula("solve(x^2=h/5,x)");
    assert_eq!(p.results(), ["A ball falls", "20", "9.81", "defined", "2", "4", "[-2,2]"]);
    // A slider, or the calculator.
    p.do_(json!({ "op": "set_variable", "name": "h", "value": 45.0 }));
    assert_eq!(p.results(), ["A ball falls", "20", "9.81", "defined", "3", "9", "[-3,3]"]);
    let notes = p.notes();
    assert_eq!(notes[1]["changed"], "Now h = 45");
    assert_eq!(notes[1]["plain"], true, "h:=20 needs no result");
    assert_eq!((&notes[4]["changed"], &notes[4]["plain"]), (&Value::Null, &json!(false)));
    assert_eq!((&notes[5]["equal"], &notes[6]["equal"]), (&json!(true), &json!(false)));
    assert_eq!(notes[6]["entry"]["steps"], true);

    // Written again, it counts again.
    let h = notes[1]["id"].as_u64().unwrap();
    p.do_(json!({ "op": "set_note", "id": h, "text": "h:=80" }));
    assert_eq!(p.results()[1..6], ["80", "9.81", "defined", "4", "16"]);
    p.do_(json!({ "op": "notes_undo" }));
    assert_eq!(p.results()[1..6], ["20", "9.81", "defined", "2", "4"]);
    p.do_(json!({ "op": "notes_redo" }));
    assert_eq!(p.results()[4], "4");
    // Changed elsewhere, then gone.
    p.do_(json!({ "op": "delete_note", "id": t }));
    p.do_(json!({ "op": "delete_definition", "name": "g" }));
    p.settle();
    let notes = p.notes();
    assert_eq!(notes[2]["changed"], "g has no value");
    assert_eq!(notes.len(), 6);

    // Nothing is calculated twice, not even after opening the file.
    let saved = p.call(json!({ "op": "save" })).unwrap();
    let results = p.results();
    let before = p.evaluations;
    let mut again = Page::default();
    again.do_(json!({ "op": "load", "document": saved }));
    assert_eq!(again.results(), results);
    assert_eq!((p.evaluations, again.evaluations), (before, 0));
}

#[test]
fn definitions_never_go_round_in_circles() {
    let mut p = Page::default();
    for text in ["a:=1", "a:=a+1", "b:=a+1", "a:=b+1", "c:=b", "b", "u:=w", "w:=2", "u"] {
        p.formula(text);
    }
    let results = p.results();
    assert_eq!(results[5], "3", "{results:?}");
    assert_eq!((results[6].as_str(), results[8].as_str()), ("w", "2"), "w had no value yet");

    let mut seed = 7u32;
    let mut random = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % n
    };
    for _ in 0..150 {
        let mut p = Page::default();
        for _ in 0..8 {
            let name = |i: u32| ["a", "b", "c", "f(2)"][i as usize];
            let (left, x, y) = (random(5), name(random(4)), name(random(4)));
            let body = format!("{x}{}{y}", ["+", "*", "-"][random(3) as usize]);
            p.formula(&match left {
                0..=2 => format!("{}:={}", name(left), if random(3) == 0 { "3".into() } else { body }),
                3 => format!("f(x):=x*{}", ["a", "b", "c", "x"][random(4) as usize]),
                _ => body,
            });
            if random(3) == 0 {
                p.settle();
                p.do_(json!({ "op": "set_variable", "name": name(random(3)), "value": 5.0 }));
            }
        }
        p.settle();
        // Every formula that isn't a definition is right by now.
        for n in p.notes().iter().filter(|n| n["definition"] == false) {
            let input = n["entry"]["input"].clone();
            let now = p.call(json!({ "op": "prepare", "input": input })).unwrap();
            let setup: Vec<String> = serde_json::from_value(now["setup"].clone()).unwrap();
            let result = GiacEngine.evaluate(&setup, now["input"].as_str().unwrap(), Duration::from_secs(10)).unwrap();
            assert_eq!(n["entry"]["outcome"]["exact"], result.exact, "{input}");
        }
    }
}

#[test]
fn writing_moving_and_undoing() {
    let mut p = Page::default();
    let first = p.add("text", "", None);
    for text in ["T", "Tr", "Tri"] {
        p.do_(json!({ "op": "set_note", "id": first, "text": text }));
    }
    p.do_(json!({ "op": "note_typed" }));
    p.do_(json!({ "op": "set_note", "id": first, "text": "Triangles" }));
    p.do_(json!({ "op": "set_note_title", "id": first, "title": true }));
    // Added, but nothing was written.
    p.add("text", "", None);
    p.do_(json!({ "op": "note_typed" }));
    let formula = p.add("formula", "1/2+1/3", Some(first));
    let between = p.add("text", "between", Some(first));
    assert_eq!(p.results(), ["Triangles", "between", "5/6"]);
    p.do_(json!({ "op": "move_note", "id": formula, "up": true }));
    p.do_(json!({ "op": "move_note", "id": formula, "up": true }));
    p.do_(json!({ "op": "move_note", "id": formula, "up": true }));
    assert_eq!(p.results(), ["5/6", "Triangles", "between"]);
    p.do_(json!({ "op": "delete_note", "id": between }));
    for expected in [
        vec!["5/6", "Triangles", "between"], vec!["Triangles", "5/6", "between"], vec!["Triangles", "between", "5/6"],
        vec!["Triangles", "5/6"], vec!["Triangles"], vec!["Triangles"], vec!["Tri"], vec![],
    ] {
        p.do_(json!({ "op": "notes_undo" }));
        assert_eq!(p.results(), expected);
    }
    assert_eq!(p.call(json!({ "op": "notes" })).unwrap()["can_undo"], false);
    for _ in 0..20 {
        p.do_(json!({ "op": "notes_redo" }));
    }
    assert_eq!(p.results(), ["5/6", "Triangles"]);
    assert_eq!(p.evaluations, 1, "the result stayed");

    // Everything deleted from a text: that can be undone.
    p.do_(json!({ "op": "set_note", "id": first, "text": " " }));
    p.do_(json!({ "op": "note_typed" }));
    assert_eq!(p.results(), ["5/6"]);
    p.do_(json!({ "op": "notes_undo" }));
    assert_eq!(p.results(), ["5/6", "Triangles"]);

    // Mistakes are shown where they are.
    p.formula("2+");
    p.formula("1/0*x+undefined(");
    let results = p.results();
    assert!(results[2].starts_with("error") && results[3].starts_with("error"), "{results:?}");
    assert!(p.call(json!({ "op": "set_note", "id": 999, "text": "" })).is_err());
    // A late result of a formula that was changed meanwhile.
    let old = p.formula("1+1");
    let entry = p.notes().last().unwrap()["entry"]["id"].clone();
    p.do_(json!({ "op": "set_note", "id": old, "text": "2+2" }));
    let late = json!({ "op": "update_entry", "id": entry, "setup": [], "result": { "Ok": { "exact": "2", "approx": null } } });
    assert!(p.call(late).is_err());
    assert_eq!(p.results().last().unwrap(), "4");
}
