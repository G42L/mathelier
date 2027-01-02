//! Documents from files: what comes back, and what damaged ones do.

use mathelier_core::session::Session;
use serde_json::{json, Value};

fn ask(s: &mut Session, request: Value) -> Result<Value, String> {
    let answer: Value = serde_json::from_str(&s.call(&request.to_string())).unwrap();
    match answer.get("error") {
        Some(e) => Err(e.as_str().unwrap().into()),
        None => Ok(answer["ok"].clone()),
    }
}

/// A document with something of everything.
fn full() -> Session {
    let mut s = Session::default();
    let touch = |x: f64, y: f64| json!({"x": x, "y": y, "reach": 0.4, "grid": 0.0});
    for r in [
        json!({"op": "put", "name": "a", "value": "2.5"}),
        json!({"op": "put", "name": "l", "value": "[1,2,3]"}),
        json!({"op": "commit", "input": "f(x):=a*sin(x)", "result": {"Ok": {"exact": "x->a*sin(x)", "approx": null}}}),
        json!({"op": "commit", "input": "f(1)", "result": {"Ok": {"exact": "5*sin(1)/2", "approx": "2.1"}}}),
        json!({"op": "commit", "input": "1/", "result": {"Err": {"kind": "syntax", "message": "no"}}}),
        json!({"op": "paste", "column": 0, "row": 0, "text": "1\t2\n2\t4.1\n3\t5.9\n4\t=A1+2"}),
        json!({"op": "set_formula", "column": 2, "formula": "A^2"}),
        json!({"op": "add_plot", "expr": "f(x)"}),
        json!({"op": "add_plot", "expr": "x*y", "surface": true}),
        json!({"op": "add_plot", "expr": "diff(f(x),x)"}),
        json!({"op": "show_data", "x": 0, "y": 1, "model": "linear"}),
        json!({"op": "geometry_tool", "tool": "polygon"}),
        json!({"op": "geometry_tap", "touch": touch(0.0, 0.0)}),
        json!({"op": "geometry_tap", "touch": touch(4.0, 0.0)}),
        json!({"op": "geometry_tap", "touch": touch(0.0, 3.0)}),
        json!({"op": "geometry_tap", "touch": touch(0.0, 0.0)}),
        json!({"op": "geometry_tool", "tool": "measure"}),
        json!({"op": "geometry_tap", "touch": touch(1.0, 1.0)}),
        json!({"op": "geometry_tool", "tool": "rotate"}),
        json!({"op": "geometry_tap", "touch": touch(1.0, 1.0)}),
        json!({"op": "geometry_tap", "touch": touch(4.0, 0.0)}),
        json!({"op": "geometry_tool", "tool": "line"}),
        json!({"op": "geometry_tap", "touch": touch(0.0, -5.0)}),
        json!({"op": "geometry_tap", "touch": touch(4.0, -5.0)}),
        json!({"op": "geometry_tool", "tool": "point"}),
        json!({"op": "geometry_tap", "touch": touch(2.0, -5.0)}),
        json!({"op": "geometry_tool", "tool": "midpoint"}),
        json!({"op": "geometry_tap", "touch": touch(2.0, -5.0)}),
        json!({"op": "geometry_tap", "touch": touch(0.0, 0.0)}),
        json!({"op": "geometry_tool", "tool": "locus"}),
        json!({"op": "geometry_tap", "touch": touch(1.0, -2.5)}),
        json!({"op": "geometry_tap", "touch": touch(2.0, -5.0)}),
        json!({"op": "add_note", "kind": "text", "text": "Notes", "after": null}),
        json!({"op": "add_note", "kind": "formula", "text": "b:=a+1", "after": null}),
        json!({"op": "add_note", "kind": "formula", "text": "b^2", "after": null}),
        json!({"op": "add_picture", "kind": "graph", "after": null, "ratio": 1.0, "marks": { "features": "zeros" }}),
        json!({"op": "add_note", "kind": "formula", "text": "solve(x^2=4,x)", "after": null}),
        json!({"op": "add_picture", "kind": "drawing", "after": null, "ratio": 1.0, "marks": {}}),
        json!({"op": "set_script", "name": "main", "source": "print(1)"}),
        json!({"op": "set_degrees", "degrees": true}),
    ] {
        ask(&mut s, r.clone()).unwrap_or_else(|e| panic!("{r}: {e}"));
    }
    s
}

/// Everything the app asks for when it shows a document.
fn look(s: &mut Session) -> Vec<Value> {
    let mut all = Vec::new();
    for r in [
        json!({"op": "snapshot"}),
        json!({"op": "table"}),
        json!({"op": "notes"}),
        json!({"op": "copy"}),
        json!({"op": "geometry"}),
        json!({"op": "scripts"}),
        json!({"op": "fit_view"}),
        json!({"op": "features", "kind": "zeros"}),
        json!({"op": "statistics", "column": 0}),
        json!({"op": "compare", "x": 0, "y": 1, "model": "linear"}),
        json!({"op": "prepare", "input": "f(a)+sum(l)"}),
        json!({"op": "prepare_script", "name": "main"}),
        json!({"op": "pick", "width": 40, "height": 40, "x": 20.0, "y": 20.0}),
    ] {
        all.push(ask(s, r).unwrap_or(Value::Null));
    }
    for p in s.document.plots.clone() {
        s.document.curve(p.id, 50.0, 50.0);
        all.push(ask(s, json!({"op": "trace", "id": p.id, "x": 1.0})).unwrap_or(Value::Null));
    }
    s.document.scene(&[[0, 0, 0]]);
    all
}

#[test]
fn a_file_brings_everything_back() {
    let mut s = full();
    let file = ask(&mut s, json!({"op": "save"})).unwrap();
    let mut t = Session::default();
    ask(&mut t, json!({"op": "load", "document": file})).unwrap();
    assert_eq!(look(&mut s)[0], look(&mut t)[0]);
    assert_eq!(s.document.save(), t.document.save());
    assert!(t.document.degrees() && t.document.definitions.degrees);
}

#[test]
fn a_bad_file_changes_nothing() {
    let mut s = full();
    let before = s.document.save();
    for (file, reason) in [
        ("", "isn't a document"),
        ("hello", "isn't a document"),
        ("{}", "isn't a document"),
        ("[1,2]", "isn't a document"),
        (r#"{"version": 2}"#, "newer version"),
        (r#"{"version": 1}"#, "isn't a document"),
        (&before[..before.len() / 2], "isn't a document"),
    ] {
        let e = ask(&mut s, json!({"op": "load", "document": file})).unwrap_err();
        assert!(e.contains(reason), "{file}: {e}");
        assert_eq!(s.document.save(), before);
    }
}

/// Changes one value somewhere in the document.
fn damage(v: &mut Value, random: &mut impl FnMut(usize) -> usize) {
    let odd = [
        json!(null), json!(0), json!(-1), json!(1e308), json!(u64::MAX), json!(""), json!("(((("), json!("sin(x"),
        json!([]), json!({}), json!(true), json!("x"), json!("é\u{0}"), json!(255), json!(1), json!(2), json!(3), json!(1e-300),
    ];
    let deeper = random(8) > 0;
    match v {
        Value::Array(a) if !a.is_empty() && deeper => {
            let i = random(a.len());
            match random(6) {
                0 => {
                    let copy = a[i].clone();
                    a.push(copy);
                }
                1 => {
                    a.remove(i);
                }
                _ => damage(&mut a[i], random),
            }
        }
        Value::Object(o) if !o.is_empty() && deeper => {
            let key = o.keys().nth(random(o.len())).unwrap().clone();
            damage(&mut o[&key], random);
        }
        _ => *v = odd[random(odd.len())].clone(),
    }
}

/// Never a panic, whatever is in the file.
#[test]
fn damaged_files_are_harmless() {
    let mut seed = 1u64;
    let mut random = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let whole: Value = serde_json::from_str(&full().document.save()).unwrap();
    let mut opened = 0;
    for _ in 0..20_000 {
        let mut file = whole.clone();
        for _ in 0..1 + random(3) {
            damage(&mut file, &mut random);
        }
        let mut s = Session::default();
        let text = file.to_string();
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let loaded = ask(&mut s, json!({"op": "load", "document": text})).is_ok();
            if loaded {
                look(&mut s);
                ask(&mut s, json!({"op": "set_degrees", "degrees": false})).unwrap();
                s.document.commit("1", Err(cas_core::CasError::Timeout));
                look(&mut s);
            }
            loaded
        }));
        match ok {
            Ok(loaded) => opened += usize::from(loaded),
            Err(_) => panic!("{text}"),
        }
    }
    assert!(opened > 2_000, "only {opened} could be opened");
}
