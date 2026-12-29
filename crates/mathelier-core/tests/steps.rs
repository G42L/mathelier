//! Steps for equations, checked by the real CAS as in the app.

use cas_core::{CasEngine, CasError, Evaluation};
use cas_giac::GiacEngine;
use mathelier_core::pretty::try_pretty;
use mathelier_core::session::{submit, Session};
use serde_json::{json, Value};
use std::time::Duration;

fn giac(setup: &[String], input: &str) -> Result<Evaluation, CasError> {
    GiacEngine.evaluate(setup, input, Duration::from_secs(10))
}

fn call(s: &mut Session, request: Value) -> Result<Value, String> {
    let answer: Value = serde_json::from_str(&s.call(&request.to_string())).unwrap();
    match answer.get("ok") {
        Some(v) => Ok(v.clone()),
        None => Err(answer["error"].as_str().unwrap().into()),
    }
}

/// The steps of the last line: none if the app doesn't offer them.
fn steps(s: &mut Session, input: &str) -> Option<Value> {
    submit(s, input, giac);
    let snapshot = call(s, json!({ "op": "snapshot" })).unwrap();
    let entry = snapshot["history"].as_array().unwrap().last().unwrap().clone();
    if entry["steps"] != true {
        return None;
    }
    let request = call(s, json!({ "op": "prepare_steps", "id": entry["id"] })).unwrap();
    let setup: Vec<String> = serde_json::from_value(request["setup"].clone()).unwrap();
    let text = request["input"].as_str().unwrap();
    let result = giac(&setup, text);
    let found = call(s, json!({ "op": "steps", "id": entry["id"], "result": result }));
    Some(found.unwrap_or_else(|m| panic!("{input}: {m}\n{text}\n{result:?}")))
}

fn answers(v: &Value) -> Vec<String> {
    v["answers"].as_array().unwrap().iter().map(|a| a["exact"].as_str().unwrap().into()).collect()
}

#[test]
fn equations_have_checked_steps() {
    let mut s = Session::default();
    for (input, expected) in [
        ("solve(2x+3=7,x)", vec!["x=2"]),
        ("solve(2x+3=7)", vec!["x=2"]),
        ("solve(5-3t=2(t+1),t)", vec!["t=3/5"]),
        ("x/2+x/3=5", vec!["x=6"]),
        ("solve(3=2x+1,x)", vec!["x=1"]),
        ("solve(3x=1/2,x)", vec!["x=1/6"]),
        ("solve(-x=4,x)", vec!["x=-4"]),
        ("solve(x+1=x+1,x)", vec![]),
        ("solve(x+1=x+2,x)", vec![]),
        ("solve((x+1)^2=x^2+5,x)", vec!["x=2"]),
        ("solve(0.5x+1.2=3,x)", vec!["x=3.6"]),
        ("solve(0.1x=0.3,x)", vec!["x=3"]),
        ("solve(2.5(x+1)=x/0.4-0.1x,x)", vec!["x=-25"]),
        ("solve(1.5x^2-3x=4.5,x)", vec!["x=-1", "x=3"]),
        ("solve(0.5x^2+1.2x=3,x)", vec!["x=(-6-sqrt(186))/5", "x=(-6+sqrt(186))/5"]),
        ("solve(x^2-5x+6=0,x)", vec!["x=2", "x=3"]),
        ("solve(x^2-5x+6,x)", vec!["x=2", "x=3"]),
        ("solve(x^2=9,x)", vec!["x=-3", "x=3"]),
        ("solve(x^2=8,x)", vec!["x=-2*sqrt(2)", "x=2*sqrt(2)"]),
        ("solve(4x^2=3,x)", vec!["x=-sqrt(3)/2", "x=sqrt(3)/2"]),
        ("solve(x^2=0,x)", vec!["x=0"]),
        ("solve(x^2+1=0,x)", vec![]),
        ("solve(x^2+x+1=0,x)", vec![]),
        ("solve(3x^2+4x-1=0,x)", vec!["x=(-2-sqrt(7))/3", "x=(-2+sqrt(7))/3"]),
        ("solve(x^2-2x+1=0,x)", vec!["x=1"]),
        ("solve(2x^2=6x,x)", vec!["x=0", "x=3"]),
        ("solve(x(x+1)=2,x)", vec!["x=-2", "x=1"]),
        ("solve(x(x-4)=0,x)", vec!["x=0", "x=4"]),
        ("solve((x-1)^2*(2x+3)=0,x)", vec!["x=-3/2", "x=1"]),
        ("solve(-3*(x-1)*(x-2)*(x-5)=0,x)", vec!["x=1", "x=2", "x=5"]),
        ("solve(6=x^2-x,x)", vec!["x=-2", "x=3"]),
        ("solve(0=x^2-x-1,x)", vec!["x=(1-sqrt(5))/2", "x=(1+sqrt(5))/2"]),
        ("solve(x^2/3-x/2=1/6,x)", vec!["x=(3-sqrt(17))/4", "x=(3+sqrt(17))/4"]),
        ("solve(-x^2+4x=x-10,x)", vec!["x=-2", "x=5"]),
    ] {
        let found = steps(&mut s, input).unwrap_or_else(|| panic!("no steps for {input}"));
        assert_eq!(answers(&found), expected, "{input}");
        for step in found["steps"].as_array().unwrap() {
            for line in step["lines"].as_array().unwrap() {
                assert!(try_pretty(line.as_str().unwrap()).is_some(), "{line}");
            }
        }
    }
}

#[test]
fn definitions_are_filled_in() {
    let mut s = Session::default();
    for line in ["a:=3", "f(x):=x^2-a*x", "g(t):=2t+1", "k:=x+1"] {
        submit(&mut s, line, giac);
    }
    let found = steps(&mut s, "solve(a*x+1=10,x)").unwrap();
    assert_eq!(answers(&found), ["x=3"]);
    assert_eq!(found["steps"][0]["lines"][0], "3*x+1=10");
    assert_eq!(answers(&steps(&mut s, "solve(f(x)=10,x)").unwrap()), ["x=-2", "x=5"]);
    assert_eq!(answers(&steps(&mut s, "solve(g(x+1)=10,x)").unwrap()), ["x=7/2"]);
    // The steps stay those of the calculation, whatever `a` becomes.
    let id = s.document.history.iter().find(|e| e.input.starts_with("solve(a")).unwrap().id;
    submit(&mut s, "a:=5", giac);
    assert_eq!(answers(&serde_json::to_value(s.document.steps_of(id).unwrap().1).unwrap()), ["x=3"]);
    // `a` is a number, and `k` hides an `x`.
    assert!(steps(&mut s, "solve(a+1=2,a)").is_none());
    assert!(steps(&mut s, "solve(k=2,x)").is_none());
}

#[test]
fn wrong_steps_are_not_shown() {
    let mut s = Session::default();
    submit(&mut s, "solve(2x+3=7,x)", giac);
    let id = s.document.history[0].id;
    for exact in ["[0,0,1,0,0]", "[0]", "undef", "[]"] {
        let result = json!({ "Ok": { "exact": exact, "approx": null } });
        assert!(call(&mut s, json!({ "op": "steps", "id": id, "result": result })).is_err(), "{exact}");
    }
    // An answer that isn't ours.
    submit(&mut s, "solve(2x+3=7,x)", |_, _| Ok(Evaluation { exact: "[5]".into(), approx: None }));
    assert!(s.document.steps(&s.document.history[1]).is_none());
}

/// Hundreds of equations of all shapes; every line of every one is checked.
#[test]
fn many_equations() {
    let mut seed = 7u64;
    let mut next = move |n: i64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as i64 % (2 * n + 1) - n
    };
    let mut s = Session::default();
    let (mut with, mut without) = (0, Vec::new());
    for k in 0..700 {
        let (a, b, c, d, e, f) = (next(9), next(12), next(20), next(6), next(9), next(5));
        let g = f.abs() + 1;
        let input = match k % 7 {
            0 => format!("solve(({a})*x+({b})=({c})*x+({d}),x)"),
            1 => format!("solve(({a})*x^2+({b})*x+({c})=0,x)"),
            2 => format!("solve(({a})*x^2+({b})*x+({c})=({d})*x^2+({e})*x+({f}),x)"),
            3 => format!("solve(({a})*(x+({b}))/{g}-x/3=({c})*x+({d})/4,x)"),
            4 => format!("solve((x+({a}))*(({d})*x+({b}))=({f}),x)"),
            5 => format!("solve({}.{}*x^2+({b})*x=0.{}*x+({d}),x)", a.abs(), g, c.abs()),
            _ => format!("solve((x+({a}))^2=({c})*x^2/{g}+({e}),x)"),
        };
        match steps(&mut s, &input) {
            Some(_) => with += 1,
            None => without.push(input),
        }
    }
    println!("{with} with steps, without: {without:#?}");
    assert!(with > 660);
}
