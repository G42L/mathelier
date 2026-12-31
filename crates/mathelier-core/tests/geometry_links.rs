use mathelier_core::session::Session;
use serde_json::{json, Value};

/// Measurements in the calculator: they follow the drawing until the
/// variable gets another value.
#[test]
fn geometry_in_the_calculator() {
    let mut s = Session::default();
    let mut call = |r: Value| -> Value { serde_json::from_str(&s.call(&r.to_string())).unwrap() };
    let touch = |x: f64, y: f64| json!({ "x": x, "y": y, "reach": 0.4, "grid": 0.0 });
    let tap = |tool: &str, at: &[(f64, f64)], call: &mut dyn FnMut(Value) -> Value| {
        call(json!({ "op": "geometry_tool", "tool": tool }));
        for (x, y) in at {
            call(json!({ "op": "geometry_tap", "touch": touch(*x, *y) }));
        }
    };
    tap("circle", &[(0.0, 0.0), (3.0, 0.0)], &mut call);
    tap("measure", &[(0.0, 3.0)], &mut call);
    let drawn = call(json!({ "op": "geometry" }));
    let text = |g: &Value| {
        let all = g["ok"]["objects"].as_array().unwrap().clone();
        all.into_iter().find(|o| o["kind"] == "text").unwrap()
    };
    let at = text(&drawn)["label"].clone();
    let label = touch(at["x"].as_f64().unwrap(), at["y"].as_f64().unwrap());
    assert!(call(json!({ "op": "geometry_measured", "touch": touch(-9.0, 9.0) }))["ok"].is_null());
    let found = call(json!({ "op": "geometry_measured", "touch": label }))["ok"].clone();
    assert_eq!(found["quantities"][0], json!({ "what": "Radius", "value": "3", "name": "" }));
    let link = |a: &str, b: &str| json!({ "op": "geometry_link", "id": found["id"], "names": [a, b] });
    for (a, b) in [("sin", ""), ("x", ""), ("r", "r"), ("2a", "")] {
        assert!(call(link(a, b))["error"].is_string(), "{a} {b}");
    }
    assert!(call(link("r", ""))["error"].is_null());
    let value = |name: &str, call: &mut dyn FnMut(Value) -> Value| -> Value {
        let all = call(json!({ "op": "snapshot" }))["ok"]["definitions"].clone();
        all.as_array().unwrap().iter().find(|d| d["name"] == name).map_or(Value::Null, |d| json!(d["text"].as_str().unwrap().split_once(":=").unwrap().1))
    };
    assert_eq!(value("r", &mut call), "3");
    assert!(text(&call(json!({ "op": "geometry" })))["text"].as_str().unwrap().starts_with("r = 3\narea = 28.27"));

    let id = call(json!({ "op": "geometry_grab", "touch": touch(3.0, 0.0) }))["ok"].clone();
    call(json!({ "op": "geometry_drag", "id": id, "touch": touch(5.0, 0.0), "by": { "x": 2.0, "y": 0.0 } }));
    assert_eq!(call(json!({ "op": "geometry_follow" }))["ok"], true);
    assert_eq!(call(json!({ "op": "geometry_follow" }))["ok"], false);
    assert_eq!(value("r", &mut call), "5");
    call(json!({ "op": "geometry_undo" }));
    call(json!({ "op": "geometry_follow" }));
    assert_eq!(value("r", &mut call), "3");

    // Saved and opened again.
    let saved = call(json!({ "op": "save" }))["ok"].clone();
    call(json!({ "op": "load", "document": saved }));
    assert!(text(&call(json!({ "op": "geometry" })))["text"].as_str().unwrap().starts_with("r = 3"));

    // Another value ends it, also after undo.
    call(json!({ "op": "geometry_drag", "id": id, "touch": touch(4.0, 0.0), "by": { "x": 1.0, "y": 0.0 } }));
    call(json!({ "op": "geometry_grab", "touch": touch(4.0, 0.0) }));
    call(json!({ "op": "geometry_drag", "id": id, "touch": touch(6.0, 0.0), "by": { "x": 2.0, "y": 0.0 } }));
    call(json!({ "op": "set_variable", "name": "r", "value": 1.5 }));
    call(json!({ "op": "geometry_follow" }));
    assert_eq!(value("r", &mut call), "1.5");
    call(json!({ "op": "geometry_undo" }));
    call(json!({ "op": "geometry_follow" }));
    assert_eq!(value("r", &mut call), "1.5");
}

/// The angle of a rotation may be an expression with the document's variables.
#[test]
fn angles_of_rotations() {
    let mut s = Session::default();
    let mut call = |r: Value| -> Value { serde_json::from_str(&s.call(&r.to_string())).unwrap() };
    let touch = |x: f64, y: f64| json!({ "x": x, "y": y, "reach": 0.4, "grid": 0.0 });
    call(json!({ "op": "set_variable", "name": "n", "value": 5.0 }));
    call(json!({ "op": "geometry_tool", "tool": "point" }));
    call(json!({ "op": "geometry_tap", "touch": touch(2.0, 0.0) }));
    call(json!({ "op": "geometry_tool", "tool": "rotate" }));
    call(json!({ "op": "geometry_tap", "touch": touch(2.0, 0.0) }));
    let amount = call(json!({ "op": "geometry_tap", "touch": touch(0.0, 0.0) }))["ok"].clone();
    assert_eq!((amount["kind"].as_str(), amount["value"].as_f64()), (Some("angle"), Some(90.0)));
    for bad in ["", "z", "1/0", "2+"] {
        let answer = call(json!({ "op": "geometry_set_amount", "id": amount["id"], "text": bad }));
        assert!(answer["error"].is_string(), "{bad}");
    }
    let set = call(json!({ "op": "geometry_set_amount", "id": amount["id"], "text": "360/n" }));
    assert!(set["error"].is_null(), "{set}");
    let at = touch(2.0 * 72f64.to_radians().cos(), 2.0 * 72f64.to_radians().sin());
    let found = call(json!({ "op": "geometry_amount", "touch": at }))["ok"].clone();
    assert_eq!(found["value"], 72.0);
}
