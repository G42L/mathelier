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

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v}"))
}

#[test]
fn graphs_on_the_page() {
    let mut p = Page::default();
    let ratio = 1.3;
    let add = |after: Option<u64>| json!({ "op": "add_picture", "kind": "graph", "after": after, "ratio": ratio, "marks": { "features": "intersections" } });
    assert!(p.call(add(None)).unwrap_err().contains("draw it in Graphs first"));
    p.do_(json!({ "op": "set_variable", "name": "a", "value": 1.0 }));
    p.do_(json!({ "op": "set_view", "view": { "xmin": -10.0, "xmax": 10.0, "ymin": -13.0, "ymax": 13.0 } }));
    p.do_(json!({ "op": "add_plot", "expr": "x^2-4a" }));
    p.do_(json!({ "op": "add_plot", "expr": "diff(a*x^3/3,x)" }));
    p.do_(json!({ "op": "add_plot", "expr": "2x-1" }));
    let hidden = p.call(json!({ "op": "add_plot", "expr": "sin(x)" })).unwrap();
    p.do_(json!({ "op": "show_plot", "id": hidden, "visible": false }));
    p.do_(json!({ "op": "add_plot", "expr": "x*y", "surface": true }));
    let id = p.call(add(None)).unwrap().as_u64().unwrap();
    let graph = |p: &mut Page| p.notes()[0]["graph"].clone();
    let g = graph(&mut p);
    let exprs: Vec<&str> = g["plots"].as_array().unwrap().iter().map(|p| p["expr"].as_str().unwrap()).collect();
    assert_eq!(exprs, ["x^2-4a", "diff(a*x^3/3,x)", "2x-1"]);
    // Cut to a flatter shape, with circles still round.
    assert_eq!((number(&g["ratio"]), number(&g["view"]["ymax"]), number(&g["view"]["xmax"])), (0.8, 8.0, 10.0));
    assert_eq!(g["variables"][0]["label"], "1");

    // The CAS brings a derivative into a form that can be drawn.
    let plot = g["plots"][1]["id"].as_u64().unwrap();
    assert_eq!(g["plots"][1]["state"], "needs_cas");
    assert!(p.s.document.curve(plot, 300.0, 240.0).is_empty());
    let r = p.call(json!({ "op": "prepare_plot", "id": plot })).unwrap();
    let setup: Vec<String> = serde_json::from_value(r["setup"].clone()).unwrap();
    let result = GiacEngine.evaluate(&setup, r["input"].as_str().unwrap(), Duration::from_secs(10));
    p.do_(json!({ "op": "reduce_plot", "id": plot, "setup": setup, "result": result }));
    assert_eq!(graph(&mut p)["plots"][1]["state"], "ready");
    assert!(!p.s.document.curve(plot, 300.0, 240.0).is_empty());

    // Its own part of the plane, whatever Graphs shows now.
    let line = g["plots"][2]["id"].as_u64().unwrap();
    let before = p.s.document.curve(line, 300.0, 240.0);
    p.do_(json!({ "op": "set_view", "view": { "xmin": 0.0, "xmax": 1.0, "ymin": 0.0, "ymax": 1.0 } }));
    let plots = p.call(json!({ "op": "snapshot" })).unwrap()["plots"].clone();
    for plot in plots.as_array().unwrap() {
        p.do_(json!({ "op": "delete_plot", "id": plot["id"] }));
    }
    assert_eq!(p.s.document.curve(line, 300.0, 240.0), before);
    // It follows the variables, and so do the marked points.
    let features = |p: &mut Page| -> Vec<String> {
        graph(p)["features"].as_array().unwrap().iter().map(|f| f["label"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(features(&mut p)[..2], ["(-1, -3)", "(3, 5)"]);
    p.do_(json!({ "op": "set_variable", "name": "a", "value": 0.25 }));
    assert_eq!(features(&mut p)[..4], ["(-1.1547, 0.333333)", "(1.1547, 0.333333)", "(0, -1)", "(2, 3)"]);

    p.do_(json!({ "op": "reshape_picture", "id": id, "higher": true }));
    let g = graph(&mut p);
    assert_eq!((number(&g["ratio"]), number(&g["view"]["ymax"])), (1.0, 10.0));
    for _ in 0..20 {
        p.do_(json!({ "op": "reshape_picture", "id": id, "higher": false }));
    }
    assert_eq!(number(&graph(&mut p)["ratio"]), 0.3);
    for _ in 0..20 {
        p.do_(json!({ "op": "notes_undo" }));
    }
    assert_eq!(number(&graph(&mut p)["ratio"]), 1.0);

    // Back to Graphs, with the shape that it has there.
    p.do_(json!({ "op": "add_plot", "expr": "cos(x)" }));
    p.do_(json!({ "op": "open_picture", "id": id, "ratio": 1.5 }));
    let s = p.call(json!({ "op": "snapshot" })).unwrap();
    assert_eq!((number(&s["view"]["ymax"]), number(&s["view"]["xmax"])), (15.0, 10.0));
    let visible: Vec<&str> =
        s["plots"].as_array().unwrap().iter().filter(|p| p["visible"] == true).map(|p| p["expr"].as_str().unwrap()).collect();
    assert_eq!(visible, ["x^2-4a", "diff(a*x^3/3,x)", "2x-1"]);
    let last = s["plots"].as_array().unwrap().last().unwrap()["id"].clone();
    p.do_(json!({ "op": "delete_plot", "id": last }));
    p.do_(json!({ "op": "take_picture", "id": id, "ratio": 1.5, "marks": {} }));
    let g = graph(&mut p);
    assert_eq!((g["plots"].as_array().unwrap().len(), g["features"].as_array().unwrap().len()), (2, 0));
    p.do_(json!({ "op": "notes_undo" }));
    assert_eq!(graph(&mut p)["plots"].as_array().unwrap().len(), 3);

    let saved = p.call(json!({ "op": "save" })).unwrap();
    let mut again = Page::default();
    again.do_(json!({ "op": "load", "document": saved }));
    assert_eq!(graph(&mut again), graph(&mut p));
    let mut ids: Vec<u64> = again.notes()[0]["graph"]["plots"].as_array().unwrap().iter().map(|p| p["id"].as_u64().unwrap()).collect();
    ids.push(again.formula("1"));
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 4, "no number twice");
    // A stretched view stays whole.
    again.do_(json!({ "op": "set_view", "view": { "xmin": 0.0, "xmax": 1.0, "ymin": 0.0, "ymax": 500.0 } }));
    again.do_(add(None));
    assert_eq!(number(&again.notes()[2]["graph"]["view"]["ymax"]), 500.0);
    assert!(again.call(json!({ "op": "set_note", "id": id, "text": "x" })).is_err());
    for _ in 0..28 {
        again.do_(add(None));
    }
    assert!(again.call(add(None)).is_err());
}

#[test]
fn drawings_on_the_page() {
    let mut p = Page::default();
    let add = json!({ "op": "add_picture", "kind": "drawing", "after": null, "ratio": 1.0, "marks": {} });
    assert!(p.call(add.clone()).unwrap_err().contains("draw it in Geometry first"));
    p.do_(json!({ "op": "geometry_view", "view": { "xmin": -10.0, "xmax": 10.0, "ymin": -15.0, "ymax": 15.0 }, "width": 700.0 }));
    let touch = |x: f64, y: f64| json!({ "x": x, "y": y, "reach": 0.5, "grid": 0.0 });
    let tap = |p: &mut Page, tool: &str, at: &[(f64, f64)]| {
        p.do_(json!({ "op": "geometry_tool", "tool": tool }));
        for (x, y) in at {
            p.do_(json!({ "op": "geometry_tap", "touch": touch(*x, *y) }));
        }
    };
    tap(&mut p, "circle", &[(0.0, 3.0), (3.0, 3.0)]);
    let id = p.call(add.clone()).unwrap().as_u64().unwrap();
    let d = p.notes()[0]["drawing"].clone();
    // Around the circle: 6 high, and some space.
    assert_eq!((number(&d["ratio"]), number(&d["view"]["ymin"]), number(&d["view"]["ymax"])), (0.5, -2.0, 8.0));
    let objects = |p: &mut Page| p.call(json!({ "op": "note_drawing", "id": id })).unwrap().as_array().unwrap().len();
    assert_eq!(objects(&mut p), 3);
    tap(&mut p, "point", &[(6.0, 6.0)]);
    assert_eq!(objects(&mut p), 3, "a copy");
    let key = |p: &mut Page| p.notes()[0]["drawing"]["key"].clone();
    let old = key(&mut p);
    p.do_(json!({ "op": "take_picture", "id": id, "ratio": 1.0, "marks": {} }));
    assert_eq!(objects(&mut p), 4);
    assert_ne!(key(&mut p), old);
    p.do_(json!({ "op": "notes_undo" }));
    assert_eq!((objects(&mut p), key(&mut p)), (3, old));

    // Opened again, and everything can be brought back.
    p.do_(json!({ "op": "open_picture", "id": id, "ratio": 1.5 }));
    let g = p.call(json!({ "op": "geometry" })).unwrap();
    assert_eq!((g["objects"].as_array().unwrap().len(), number(&g["view"]["ymax"])), (3, 18.0));
    p.do_(json!({ "op": "geometry_undo" }));
    assert_eq!(p.call(json!({ "op": "geometry" })).unwrap()["objects"].as_array().unwrap().len(), 4);
    let saved = p.call(json!({ "op": "save" })).unwrap();
    p.do_(json!({ "op": "load", "document": saved }));
    assert_eq!(objects(&mut p), 3);
}

impl Page {
    /// In the calculator, as the app does it.
    fn calculate(&mut self, input: &str) -> u64 {
        let r = self.call(json!({ "op": "prepare", "input": input })).unwrap();
        let setup: Vec<String> = serde_json::from_value(r["setup"].clone()).unwrap();
        let result = GiacEngine.evaluate(&setup, r["input"].as_str().unwrap(), Duration::from_secs(10));
        self.do_(json!({ "op": "commit", "input": input, "setup": setup, "result": result }));
        let s = self.call(json!({ "op": "snapshot" })).unwrap();
        s["history"].as_array().unwrap().last().unwrap()["id"].as_u64().unwrap()
    }
}

#[test]
fn results_from_the_calculator() {
    let mut p = Page::default();
    let a = p.calculate("a:=3");
    let square = p.calculate("a^2");
    let solved = p.calculate("solve(x^2=a+1,x)");
    p.do_(json!({ "op": "set_variable", "name": "a", "value": 8.0 }));
    let before = p.evaluations;
    for (entry, unfolded) in [(a, false), (square, false), (solved, true)] {
        p.do_(json!({ "op": "add_result", "entry": entry, "unfolded": unfolded }));
    }
    // An old definition isn't made again, but results are those of today.
    assert_eq!(p.results(), ["3", "64", "[-3,3]"]);
    assert_eq!(p.evaluations - before, 2);
    let notes = p.notes();
    assert_eq!(notes[0]["changed"], "Now a = 8");
    assert_eq!((&notes[1]["unfolded"], &notes[2]["unfolded"]), (&json!(false), &json!(true)));
    // The steps are those of today as well.
    let entry = notes[2]["entry"]["id"].clone();
    let r = p.call(json!({ "op": "prepare_steps", "id": entry })).unwrap();
    let setup: Vec<String> = serde_json::from_value(r["setup"].clone()).unwrap();
    let result = GiacEngine.evaluate(&setup, r["input"].as_str().unwrap(), Duration::from_secs(10));
    let steps = p.call(json!({ "op": "steps", "id": entry, "result": result })).unwrap();
    assert!(!steps["steps"].as_array().unwrap().is_empty());
    let worked = notes[2]["worked"].clone();
    p.do_(json!({ "op": "set_variable", "name": "a", "value": 15.0 }));
    p.settle();
    assert_ne!(p.notes()[2]["worked"], worked, "other steps");
    // The history keeps what it had.
    let history = p.call(json!({ "op": "snapshot" })).unwrap()["history"].clone();
    assert_eq!(history[1]["outcome"]["exact"], "9");

    let id = notes[2]["id"].clone();
    p.do_(json!({ "op": "unfold_note", "id": id, "unfolded": false }));
    p.do_(json!({ "op": "notes_undo" }));
    assert_eq!(p.notes()[2]["unfolded"], true);
    p.do_(json!({ "op": "set_note", "id": id, "text": "solve(x^2=9,x)" }));
    assert_eq!(p.notes()[2]["unfolded"], true, "another equation, still with steps");
    for _ in 0..4 {
        p.do_(json!({ "op": "notes_undo" }));
    }
    assert!(p.notes().is_empty());
    assert!(p.call(json!({ "op": "add_result", "entry": 999, "unfolded": false })).is_err());
}

#[test]
fn areas_and_tangents_on_the_page() {
    let mut p = Page::default();
    p.do_(json!({ "op": "set_variable", "name": "a", "value": 1.0 }));
    let hidden = p.call(json!({ "op": "add_plot", "expr": "cos(x)" })).unwrap();
    p.do_(json!({ "op": "show_plot", "id": hidden, "visible": false }));
    let f = p.call(json!({ "op": "add_plot", "expr": "a*x^2" })).unwrap();
    let g = p.call(json!({ "op": "add_plot", "expr": "x+2" })).unwrap();
    let area = |plot: &Value, other: &Value| json!({ "plot": plot, "other": other, "from": "-1", "to": "2a" });
    let add = |area: Value, tangent: Value| {
        let marks = json!({ "features": null, "area": area, "tangent": tangent });
        json!({ "op": "add_picture", "kind": "graph", "after": null, "ratio": 1.0, "marks": marks })
    };
    let id = p.call(add(area(&g, &f), json!({ "plot": f, "x": 1.0 }))).unwrap();
    let graph = |p: &mut Page| p.notes()[0]["graph"].clone();
    let now = graph(&mut p);
    assert_eq!(now["area"]["found"]["size"], "4.5");
    assert_eq!(now["area"]["plot"], now["plots"][1]["id"]);
    assert_eq!(now["tangent"]["line"]["text"], "2*x-1");
    // Cut to fewer heights, but never through what is marked.
    p.do_(json!({ "op": "set_view", "view": { "xmin": -10.0, "xmax": 10.0, "ymin": -10.0, "ymax": 10.0 } }));
    for (x, ymin, ymax) in [(1.0, -8.0, 8.0), (3.0, -6.0, 10.0), (9.0, -8.0, 8.0)] {
        p.do_(add(Value::Null, json!({ "plot": f, "x": x })));
        let view = p.notes().last().unwrap()["graph"]["view"].clone();
        assert_eq!((number(&view["ymin"]), number(&view["ymax"])), (ymin, ymax), "{x}");
        p.do_(json!({ "op": "notes_undo" }));
    }
    let tall = json!({ "plot": g, "other": null, "from": "-10", "to": "6" });
    p.do_(add(tall, Value::Null));
    let last = p.notes().last().unwrap()["graph"].clone();
    assert_eq!((number(&last["ratio"]), number(&last["view"]["ymin"]), number(&last["view"]["ymax"])), (0.9, -9.0, 9.0));
    p.do_(json!({ "op": "notes_undo" }));
    // Both follow.
    p.do_(json!({ "op": "set_variable", "name": "a", "value": 0.5 }));
    let now = graph(&mut p);
    assert_eq!((number(&now["area"]["found"]["to"]), &now["tangent"]["line"]["text"]), (1.0, &json!("x-0.5")));
    // Also when Graphs has nothing any more, and when the file is opened.
    for plot in [&f, &g] {
        p.do_(json!({ "op": "delete_plot", "id": plot }));
    }
    let saved = p.call(json!({ "op": "save" })).unwrap();
    p.do_(json!({ "op": "load", "document": saved }));
    assert_eq!(graph(&mut p), now);
    // Back in Graphs, they belong to the graphs there.
    let marks = p.call(json!({ "op": "open_picture", "id": id, "ratio": 1.0 })).unwrap();
    let plots = p.call(json!({ "op": "snapshot" })).unwrap()["plots"].clone();
    let named = |expr: &str| plots.as_array().unwrap().iter().find(|p| p["expr"] == expr).unwrap()["id"].clone();
    assert_eq!((&marks["area"]["plot"], &marks["area"]["other"]), (&named("x+2"), &named("a*x^2")));
    assert_eq!((&marks["tangent"]["plot"], &marks["area"]["to"]), (&named("a*x^2"), &json!("2a")));
    // Nothing of a graph that isn't on the picture.
    p.do_(add(area(&named("x+2"), &hidden), json!({ "plot": hidden, "x": 1.0 })));
    let other = p.notes()[1]["graph"].clone();
    assert_eq!((&other["area"], &other["tangent"]), (&Value::Null, &Value::Null));
    // A page of version 1.7 knows neither.
    let mut old: Value = p.call(json!({ "op": "save" })).unwrap();
    let text = match &mut old {
        Value::String(s) => s.replace(r#""area":null,"#, "").replace(r#""tangent":null"#, r#""unknown":null"#),
        v => v.to_string().replace(r#""area":null,"#, "").replace(r#""tangent":null"#, r#""unknown":null"#),
    };
    let old = if old.is_string() { json!(text) } else { serde_json::from_str(&text).unwrap() };
    p.do_(json!({ "op": "load", "document": old }));
    assert_eq!(p.notes().len(), 2);
}

/// Whatever the view and the area are, the picture shows all that Graphs did.
#[test]
fn marks_stay_in_view() {
    let mut p = Page::default();
    let f = p.call(json!({ "op": "add_plot", "expr": "x^2/3-4" })).unwrap();
    let mut seed = 99u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..3_000 {
        let (x, y) = (random() * 8.0 - 4.0, random() * 12.0 - 6.0);
        let (half, ratio) = (random() * 15.0 + 0.5, random() * 1.6 + 0.3);
        let all = (y - half * ratio, y + half * ratio);
        p.do_(json!({ "op": "set_view", "view": { "xmin": x - half, "xmax": x + half, "ymin": all.0, "ymax": all.1 } }));
        let (from, to) = (random() * 10.0 - 5.0, random() * 10.0 - 5.0);
        let marks = json!({ "area": { "plot": f, "other": null, "from": from.to_string(), "to": to.to_string() } });
        p.do_(json!({ "op": "add_picture", "kind": "graph", "after": null, "ratio": ratio, "marks": marks }));
        let g = p.notes()[0]["graph"].clone();
        let (low, high) = (number(&g["view"]["ymin"]), number(&g["view"]["ymax"]));
        assert!(low >= all.0 - 1e-9 && high <= all.1 + 1e-9 || ratio < 0.4, "{low} {high} {all:?}");
        for point in g["area"]["found"]["points"].as_array().unwrap() {
            for y in [number(&point[1]), number(&point[2])] {
                let seen = y > all.0 && y < all.1;
                assert!(!seen || (low - 1e-9..=high + 1e-9).contains(&y), "{y} {low} {high}");
            }
        }
        p.do_(json!({ "op": "notes_undo" }));
    }
}
