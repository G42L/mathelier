//! Hundreds of calculations as the app does them, compared with the answers of
//! mpmath and SymPy, which scripts/reference_answers.py wrote down.

use cas_core::CasEngine;
use cas_giac::GiacEngine;
use mathelier_core::document::Outcome;
use mathelier_core::eval::{compile, constant, Curve, Definitions};
use mathelier_core::parse::parse;
use mathelier_core::session::{submit, Session};
use serde_json::{json, Value};
use std::time::Duration;

/// The numbers of a result, which may be nested lists.
fn numbers(text: &str) -> Option<Vec<f64>> {
    let mut found = Vec::new();
    let (mut depth, mut item) = (0, String::new());
    for c in text.chars().chain([',']) {
        match c {
            '[' if item.is_empty() => {}
            ']' if depth == 0 => {}
            ',' if depth == 0 => {
                if !item.is_empty() {
                    found.push(constant(&parse(&item).ok()?, &Definitions::new()).ok()?);
                    item.clear();
                }
            }
            _ => {
                depth += (c == '(') as i32 - (c == ')') as i32;
                item.push(c);
            }
        }
    }
    Some(found)
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().map_or(Vec::new(), |a| a.iter().map(|v| v.as_f64().unwrap()).collect())
}

fn compare(line: &Value) -> Result<(), String> {
    let mut session = Session::default();
    if line["degrees"] == true {
        session.call(&json!({"op": "set_degrees", "degrees": true}).to_string());
    }
    submit(&mut session, line["input"].as_str().unwrap(), |setup, input| {
        GiacEngine.evaluate(setup, input, Duration::from_secs(20))
    });
    let entry = session.document.history.last().ok_or("no result")?;
    let Outcome::Value { exact, approx } = &entry.outcome else { return Err(format!("{:?}", entry.outcome)) };
    let points = floats(&line["x"]);
    let slopes = line["slopes"].is_array();
    let mut expected = floats(&line[if slopes { "slopes" } else { "values" }]);
    let mut got = if points.is_empty() {
        numbers(approx.as_ref().unwrap_or(exact)).ok_or(format!("{exact} is no number"))?
    } else {
        let f = compile(exact, &Definitions::new()).map_err(|e| format!("{exact}: {e}"))?;
        // Real results by way of complex numbers are nothing for graphs.
        let of = |x: &f64| if slopes { f.dual(*x).d } else { f.value(*x) };
        let all: Vec<f64> = points.iter().map(of).collect();
        let (seen, wanted) = all.iter().zip(&expected).filter(|(v, _)| !v.is_nan()).unzip();
        expected = wanted;
        seen
    };
    if line["unordered"] == true {
        got.sort_by(f64::total_cmp);
        expected.sort_by(f64::total_cmp);
    }
    let tolerance = 10f64.powi(-(line["digits"].as_i64().unwrap_or(9) as i32));
    let close = |(a, b): (&f64, &f64)| (a - b).abs() <= tolerance * (1.0 + b.abs());
    if got.is_empty() || got.len() != expected.len() || !got.iter().zip(&expected).all(close) {
        return Err(format!("{exact} is {got:?} instead of {expected:?}"));
    }
    if approx.is_some() || points.is_empty() {
        let remarks = session.document.remarks(entry);
        if remarks.pole.is_some() || remarks.doubt.is_some() {
            return Err(format!("needless warning: {remarks:?}"));
        }
    }
    Ok(())
}

#[test]
fn the_calculator_agrees_with_other_software() {
    let file = include_str!("answers.jsonl");
    let lines: Vec<Value> = file.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(lines.len() > 500);
    let wrong: Vec<String> = lines
        .iter()
        .filter_map(|l| compare(l).err().map(|why| format!("{}: {why}", l["input"])))
        .collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), lines.len(), wrong.join("\n"));
}

/// Otherwise nothing above would mean anything.
#[test]
fn wrong_answers_would_be_found() {
    for line in [
        json!({"input": "2+2", "values": [5.0]}),
        json!({"input": "solve(x^2=4,x)", "values": [2.0]}),
        json!({"input": "diff(x^2,x)", "x": [1.0, 2.0], "values": [2.0, 4.1]}),
        json!({"input": "integrate(x,x)", "x": [1.0], "slopes": [2.0]}),
    ] {
        assert!(compare(&line).is_err(), "{line}");
    }
}
