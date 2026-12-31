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

#[test]
fn derivatives_have_checked_steps() {
    let mut s = Session::default();
    for (input, expected) in [
        ("diff(x^2*sin(3x),x)", "2*x*sin(3*x)+3*x^2*cos(3*x)"),
        ("diff(sin(x)/x,x)", "(x*cos(x)-sin(x))/x^2"),
        ("diff(sqrt(1+x^2),x)", "x/sqrt(1+x^2)"),
        ("diff(tan(x)^2,x)", ""),
        ("diff(1/cos(x),x)", ""),
        ("diff(e^(2t)*cos(t),t)", ""),
        ("diff(2^x,x)", "ln(2)*2^x"),
        ("diff(x^x,x)", ""),
        ("diff(log10(x)+log(x),x)", ""),
        ("diff(0.5x^2-1.5x,x)", "x-1.5"),
        ("diff(ln(sqrt(x)+1),x)", ""),
        ("diff(asin(2x)+acos(x)+atan(x^2),x)", ""),
        ("diff(sinh(x)*cosh(x)-tanh(x),x)", ""),
        ("diff(cot(x),x)", ""),
        ("diff(x(x+1),x)", "2*x+1"),
        ("diff((x+1)^2*(x-1)^3,x)", ""),
        ("diff(a*x^n,x)", ""),
        ("diff(x^(-1/2)+x^(2/3),x)", ""),
        ("diff(exp(sin(x^2)),x)", ""),
        ("diff((x^2+1)/(x^2-1),x)", ""),
        ("diff(sin(x)^2+cos(x)^2,x)", ""),
        ("diff(-(x+1)/2,x)", ""),
        ("diff(pi*x^2/4,x)", ""),
        ("diff(1/(x*ln(x)),x)", ""),
    ] {
        let found = steps(&mut s, input).unwrap_or_else(|| panic!("no steps for {input}"));
        println!("{input}");
        for step in found["steps"].as_array().unwrap() {
            let lines: Vec<String> = step["lines"].as_array().unwrap().iter().map(|l| {
                let row = try_pretty(l.as_str().unwrap()).unwrap_or_else(|| panic!("{l}"));
                mathelier_core::math::linear(&row).unwrap()
            }).collect();
            println!("   {}  |  {}", step["text"].as_str().unwrap(), lines.join("  ;  "));
        }
        println!("   = {}", answers(&found)[0]);
        if !expected.is_empty() {
            assert_eq!(answers(&found), [expected], "{input}");
        }
    }
    for line in ["f(x):=x^2+1", "k:=3", "g(x):=sin(k*x)"] {
        submit(&mut s, line, giac);
    }
    let found = steps(&mut s, "diff(f(x)*g(x),x)").unwrap();
    assert_eq!(found["steps"][0]["lines"][0], "diff((x^2+1)*sin(3*x),x)");
    submit(&mut s, "x:=2", giac);
    assert!(steps(&mut s, "diff(x^2,x)").is_none());
}

/// Prints the steps with `--nocapture`, to read them.
fn show(input: &str, found: &Value) {
    println!("{input}");
    for step in found["steps"].as_array().unwrap() {
        let lines: Vec<String> = step["lines"].as_array().unwrap().iter().map(|l| {
            let row = try_pretty(l.as_str().unwrap()).unwrap_or_else(|| panic!("{l}"));
            mathelier_core::math::linear(&row).unwrap()
        }).collect();
        println!("   {}  |  {}", step["text"].as_str().unwrap(), lines.join("  ;  "));
    }
    println!("   = {}", answers(found)[0]);
}

#[test]
fn integrals_have_checked_steps() {
    let mut s = Session::default();
    for (input, expected) in [
        ("integrate(x^2,x)", "x^3/3+C"),
        ("integrate(3x^2-4x+5,x)", "x^3-2*x^2+5*x+C"),
        ("integrate(1/x,x)", "ln(abs(x))+C"),
        ("integrate(cos(3x),x)", "sin(3*x)/3+C"),
        ("integrate(5*e^(2x),x)", ""),
        ("integrate((2x+1)^5,x)", ""),
        ("integrate(sqrt(x),x)", ""),
        ("integrate(1/sqrt(x),x)", ""),
        ("integrate(x*sqrt(x),x)", ""),
        ("integrate(x*(x+1),x)", ""),
        ("integrate((x^2+1)/x,x)", ""),
        ("integrate(x*e^x,x)", "x*e^x-e^x+C"),
        ("integrate(x^2*e^x,x)", ""),
        ("integrate(x*cos(2x),x)", ""),
        ("integrate((3x-1)*sin(x),x)", ""),
        ("integrate(ln(x),x)", "x*ln(x)-x+C"),
        ("integrate(x^2*ln(x),x)", ""),
        ("integrate(ln(x)^2,x)", ""),
        ("integrate(ln(x)/x,x)", ""),
        ("integrate(x*e^(x^2),x)", ""),
        ("integrate(x^3*e^(x^2),x)", ""),
        ("integrate(x*sqrt(x^2+1),x)", ""),
        ("integrate(x/(x^2+1),x)", ""),
        ("integrate(sin(x)*cos(x),x)", ""),
        ("integrate(sin(x)^3*cos(x),x)", ""),
        ("integrate(tan(x),x)", ""),
        ("integrate(tan(x)^2,x)", ""),
        ("integrate(sin(x)^2,x)", ""),
        ("integrate(cos(3x)^2,x)", ""),
        ("integrate(sin(x)^3,x)", ""),
        ("integrate(1/(1+x^2),x)", "atan(x)+C"),
        ("integrate(1/(x^2+4),x)", ""),
        ("integrate(1/(x^2+3),x)", ""),
        ("integrate(1/sqrt(9-4x^2),x)", ""),
        ("integrate(1/(x^2-1),x)", ""),
        ("integrate((x+3)/(x^2+x-2),x)", ""),
        ("integrate(x^2/(x+1),x)", ""),
        ("integrate((x+1)/(x^2+1),x)", ""),
        ("integrate(atan(x),x)", ""),
        ("integrate(x*sqrt(x+1),x)", ""),
        ("integrate(e^x/(1+e^x),x)", ""),
        ("integrate(2^x,x)", ""),
        ("integrate(k*x^n,x)", ""),
        ("integrate(1/(x*ln(x)),x)", ""),
        ("integrate(0.5x+1.5,x)", ""),
        ("integrate(sqrt(4x),x)", ""),
        ("integrate(x/e^(2x),x)", ""),
        ("integrate((x^2+2)^3,x)", ""),
        ("integrate(1/cos(x)^2,x)", "tan(x)+C"),
        ("integrate(x^2,x,0,1)", "1/3"),
        ("integrate(sin(x),x,0,pi)", "2"),
        ("integrate(x*e^x,x,0,1)", "1"),
        ("integrate(1/x,x,-2,-1)", "-ln(2)"),
        ("integrate(x^2-x,x,-1,2)", ""),
        ("integrate(1/sqrt(x),x,0,4)", "4"),
        ("integrate(x,x,3,1)", "-4"),
    ] {
        let found = steps(&mut s, input).unwrap_or_else(|| panic!("no steps for {input}"));
        show(input, &found);
        if !expected.is_empty() {
            assert_eq!(answers(&found), [expected], "{input}");
        }
    }
    for input in [
        "integrate(1/x,x,-1,1)", "integrate(1/x^2,x,-1,1)", "integrate(1/cos(x)^2,x,0,pi)", "integrate(e^(-x^2),x)",
        "integrate(sin(x)/x,x)", "integrate(x^x,x)", "integrate(e^(-x),x,0,infinity)", "integrate(C*x,x)",
    ] {
        assert!(steps(&mut s, input).is_none(), "{input}");
    }
    submit(&mut s, "f(x):=x^2+1", giac);
    let found = steps(&mut s, "integrate(f(x),x,0,3)").unwrap();
    assert_eq!(answers(&found), ["12"]);
}

fn build(next: &mut dyn FnMut(u64) -> u64, depth: u32) -> String {
    if depth == 0 {
        let (a, b) = (next(5) + 2, next(4) + 2);
        return match next(6) {
            0 => "x".into(),
            1 => format!("{a}*x"),
            2 => format!("x^{b}"),
            3 => format!("({a}*x-{b})"),
            4 => format!("(x^2+{a})"),
            _ => format!("{a}"),
        };
    }
    let a = build(next, depth - 1);
    let b = build(next, depth - 1);
    match next(11) {
        0 => format!("({a}+{b})"),
        1 => format!("({a}-{b})"),
        2 | 3 => format!("({a}*{b})"),
        4 => format!("({a})/({b})"),
        5 => format!("({a})^{}", next(3) + 2),
        6 => format!("sin({a})"),
        7 => format!("e^({a})"),
        8 => format!("ln({a})"),
        9 => format!("sqrt({a})"),
        _ => format!("cos({a})"),
    }
}

/// Random functions, some three rules deep.
#[test]
fn many_derivatives() {
    let mut seed = 11u64;
    let mut next = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let mut s = Session::default();
    let (mut with, mut without, mut refused, mut slowest) = (0, Vec::new(), Vec::new(), Duration::ZERO);
    for k in 0..400 {
        let input = format!("diff({},x)", build(&mut next, 1 + k % 3));
        submit(&mut s, &input, giac);
        let entry = s.document.history.last().unwrap();
        let Some(worked) = s.document.steps(entry) else {
            without.push(input);
            continue;
        };
        let start = std::time::Instant::now();
        let result = giac(entry.setup(), &worked.request());
        slowest = slowest.max(start.elapsed());
        match result {
            Ok(v) if worked.passes(&v.exact) => with += 1,
            other => refused.push(format!("{input}\n     {}\n     {other:?}", worked.request())),
        }
    }
    println!("{with} with steps, slowest {slowest:?}\nwithout {}: {without:#?}", without.len());
    println!("refused {}:", refused.len());
    refused.iter().for_each(|r| println!("{}", &r[..r.len().min(1500)]));
    assert!(with > 300);
}

/// Products, quotients and functions of random pieces. Most integrals can't be
/// solved like this; what matters is that nothing shown is wrong.
#[test]
fn many_integrals() {
    let mut seed = 5u64;
    let mut next = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let mut s = Session::default();
    let (mut with, mut without, mut refused, mut slowest) = (0, Vec::new(), Vec::new(), Duration::ZERO);
    for k in 0..400 {
        let body = build(&mut next, 1 + k % 2);
        let input = if k % 4 == 3 { format!("integrate({body},x,1,2)") } else { format!("integrate({body},x)") };
        submit(&mut s, &input, giac);
        let entry = s.document.history.last().unwrap();
        let start = std::time::Instant::now();
        let worked = s.document.steps(entry);
        slowest = slowest.max(start.elapsed());
        let Some(worked) = worked else {
            without.push(input);
            continue;
        };
        match giac(entry.setup(), &worked.request()) {
            Ok(v) if worked.passes(&v.exact) => with += 1,
            other => refused.push(format!("{input}\n     {}\n     {other:?}", worked.request())),
        }
    }
    println!("{with} with steps, slowest search {slowest:?}\nwithout {}: {without:#?}", without.len());
    println!("refused {}:", refused.len());
    refused.iter().for_each(|r| println!("{}", &r[..r.len().min(1800)]));
    assert!(with > 200);
}

/// Poles in all places: a definite integral over one has no steps.
#[test]
fn poles_are_noticed() {
    let mut s = Session::default();
    for pole in ["0", "0.3", "1/3", "-0.123", "0.999", "sqrt(2)/2"] {
        for f in ["1/(x-P)", "1/(x-P)^2", "1/(x-P)^3", "x/(x-P)", "2x/(x^2-(P)^2)", "1/(x-P)+x"] {
            let input = format!("integrate({},x,-1,1)", f.replace('P', &format!("({pole})")));
            if input.contains("2x/") && pole == "0" {
                continue;
            }
            submit(&mut s, &input, giac);
            assert!(s.document.steps(s.document.history.last().unwrap()).is_none(), "{input}");
        }
    }
}

fn check(cases: &[(&str, &[&str])]) {
    let mut s = Session::default();
    for (input, expected) in cases {
        let found = steps(&mut s, input).unwrap_or_else(|| panic!("no steps for {input}"));
        assert_eq!(answers(&found), *expected, "{input}");
        for line in found["steps"].as_array().unwrap().iter().flat_map(|s| s["lines"].as_array().unwrap()) {
            assert!(try_pretty(line.as_str().unwrap()).is_some(), "{input}: {line}");
        }
        for answer in answers(&found) {
            assert!(try_pretty(&answer).is_some(), "{input}: {answer}");
        }
        assert!(try_pretty(found["equation"].as_str().unwrap()).is_some(), "{input}");
    }
}

#[test]
fn systems_have_checked_steps() {
    check(&[
        ("solve([x+y=3,x-y=1],[x,y])", &["x=2", "y=1"]),
        ("linsolve([2x+3y=7,5x-2y=8],[x,y])", &["x=2", "y=1"]),
        ("solve([x=2y+1,3x+y=10],[x,y])", &["x=3", "y=1"]),
        ("solve([x/2+y=3,0.5x-y=1/3],[x,y])", &["x=10/3", "y=4/3"]),
        ("solve([2x+y-z=1,x-y=0,x+z=3],[x,y,z])", &["x=1", "y=1", "z=2"]),
        ("solve([x+y=3,2x+2y=6],[x,y])", &["x=-y+3"]),
        ("solve([x+y=3,x+y=4],[x,y])", &[]),
    ]);
    let mut s = Session::default();
    for input in ["solve([x*y=3,x+y=4],[x,y])", "solve([x+y=3],[x,y])", "solve([x+y=3,x-y=1],[x,x])"] {
        assert!(steps(&mut s, input).is_none(), "{input}");
    }
}

#[test]
fn inequalities_have_checked_steps() {
    check(&[
        ("solve(2x+3>7,x)", &["x>2"]),
        ("solve(5-2x>=1,x)", &["x<=2"]),
        ("solve(3<x/2-1,x)", &["x>8"]),
        ("solve(0.5x<1.5,x)", &["x<3"]),
        ("solve(x+1<x+2,x)", &[]),
        ("solve(x^2-5x+6<0,x)", &["x>2 and x<3"]),
        ("solve(x^2-5x+6>=0,x)", &["x<=2 or x>=3"]),
        ("solve(-x^2+4>=0,x)", &["x>=-2 and x<=2"]),
        ("solve(x^2-2>0,x)", &["x<-sqrt(2) or x>sqrt(2)"]),
        ("solve(x^2-2x+1<=0,x)", &["x=1"]),
        ("solve(x^2>0,x)", &["x<0 or x>0"]),
        ("solve(x^2+x+1<0,x)", &[]),
    ]);
}

#[test]
fn limits_have_checked_steps() {
    check(&[
        ("limit(x^2+1,x,2)", &["5"]),
        ("limit((x^2-1)/(x-1),x,1)", &["2"]),
        ("limit((x^3-3x+2)/(x-1)^2,x,1)", &["3"]),
        ("limit((3x^2+1)/(2x^2-x),x,infinity)", &["3/2"]),
        ("limit((x+1)/(x^2+3),x,inf)", &["0"]),
        ("limit(x^3-5x^2,x,-inf)", &["-inf"]),
        ("limit(sin(x)/x,x,0)", &["1"]),
        ("limit((1-cos(x))/x^2,x,0)", &["1/2"]),
        ("limit(ln(x)/x,x,inf)", &["0"]),
        ("limit(x^2*e^(-x),x,inf)", &["0"]),
        ("limit(((3+h)^2-3^2)/h,h,0)", &["6"]),
        ("limit((x-3)/((x-3)*(x-8)),x,3)", &["1/-5"]),
    ]);
    let mut s = Session::default();
    for input in ["limit(1/x,x,0)", "limit(abs(x)/x,x,0)", "limit(sin(x),x,inf)", "limit(floor(x),x,1)"] {
        assert!(steps(&mut s, input).is_none(), "{input}");
    }
}

#[test]
fn higher_derivatives_have_checked_steps() {
    check(&[
        ("diff(x^3,x,2)", &["6*x"]),
        ("diff(x^3,x,x)", &["6*x"]),
        ("diff(x^4,x$2)", &["12*x^2"]),
        ("diff(diff(x^4,x),x)", &["12*x^2"]),
        ("diff(sin(x),x,3)", &["-cos(x)"]),
        ("diff(x^2,x,3)", &["0"]),
        ("diff(1/(x+1),x,2)", &["2/(x+1)^3"]),
    ]);
}

/// What the template for systems writes still gets its steps.
#[test]
fn systems_from_the_template_have_steps() {
    let mut s = Session::default();
    let mut key = |action: Value| -> Value {
        let answer = s.call(&json!({ "op": "edit", "field": "calculator", "action": action }).to_string());
        serde_json::from_str(&answer).unwrap()
    };
    key(json!({ "do": "insert", "template": "system" }));
    key(json!({ "do": "type", "text": "x+y=3" }));
    key(json!({ "do": "down" }));
    let editor = key(json!({ "do": "type", "text": "x−y=1" }));
    let text = editor["ok"]["text"].as_str().unwrap_or_else(|| panic!("{editor}")).to_string();
    assert_eq!(text, "solve([x+y=3,x-y=1],[x,y])");
    assert!(steps(&mut s, &text).is_some());
}

/// Texts and lines of the steps, once the CAS has checked them.
fn told(s: &mut Session, input: &str) -> String {
    let found = steps(s, input).unwrap_or_else(|| panic!("no steps for {input}"));
    let one = |step: &Value| format!("{} | {}", step["text"].as_str().unwrap(), step["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect::<Vec<_>>().join(" ; "));
    let all: Vec<String> = found["steps"].as_array().unwrap().iter().map(one).collect();
    let answers: Vec<&str> = found["answers"].as_array().unwrap().iter().map(|a| a["exact"].as_str().unwrap()).collect();
    format!("{}\n{}: {}", all.join("\n"), found["conclusion"].as_str().unwrap(), answers.join(" ; "))
}

#[test]
fn factoring_step_by_step() {
    let mut s = Session::default();
    for (input, part) in [
        ("factor(x^2-5x+6)", "they are −2 and −3 | (x-2)*(x-3)"),
        ("factor(2x^3-8x)", "Take out the common factor 2x | 2*x*(x^2-4)"),
        ("factor(4x^2+12x+9)", "(a + b)² | (2*x+3)^2"),
        ("factor(6x^2+x-2)", "| 6*x^2-3*x+4*x-2 ; 3*x*(2*x-1)+2*(2*x-1) ; (2*x-1)*(3*x+2)"),
        ("factor(x^4-1)", "x² + 1 is never zero"),
        ("factor(x^3-6x^2+11x-6)", "x³ − 6x² + 11x − 6 is zero for x = 1. So divide by x − 1"),
    ] {
        let text = told(&mut s, input);
        assert!(text.contains(part), "{input}: {text}");
    }
    for input in ["factor(12)", "factor(x^2-2)", "factor(x*y)", "factor(x+1)", "factor(0.5x^2-2)"] {
        assert!(steps(&mut s, input).is_none(), "{input}");
    }
}

#[test]
fn trigonometry_step_by_step() {
    let mut s = Session::default();
    for (input, answers) in [
        ("solve(sin(x)=1/2,x)", "x=pi/6+2*pi*k ; x=5*pi/6+2*pi*k"),
        ("solve(2cos(3x)+1=0,x)", "x=2*pi/9+2*pi/3*k ; x=-2*pi/9+2*pi/3*k"),
        ("solve(tan(x/2)=-sqrt(3),x)", "x=-2*pi/3+2*pi*k"),
        ("solve(cos(x-pi/3)=1,x)", "x=pi/3+2*pi*k"),
        ("solve(sin(x)=1/3,x)", "x=asin(1/3)+2*pi*k ; x=-asin(1/3)+pi+2*pi*k"),
        ("solve(sin(k)=0,k)", "k=2*pi*n ; k=pi+2*pi*n"),
        ("solve(sin(x)=2,x)", "There is no real solution: "),
    ] {
        let text = told(&mut s, input);
        assert!(text.ends_with(answers), "{input}: {text}");
    }
    call(&mut s, json!({ "op": "set_degrees", "degrees": true })).unwrap();
    let text = told(&mut s, "solve(cos(2x)=1/2,x)");
    assert!(text.ends_with("x=30+180*k ; x=-30+180*k"), "{text}");
    for input in ["solve(sin(x)=x,x)", "solve(sin(x)+cos(x)=0,x)", "solve(sin(x^2)=0,x)"] {
        assert!(steps(&mut s, input).is_none(), "{input}");
    }
}

#[test]
fn matrices_step_by_step() {
    let mut s = Session::default();
    steps(&mut s, "A:=[[2,1],[7,4]]");
    for (input, part) in [
        ("det(A)", "| 2*4-1*7"),
        ("det([[1,2,3],[0,4,5],[1,0,6]])", "| 4*det([[1,3],[1,6]])-5*det([[1,2],[1,0]])"),
        ("inv(A)", "| [[4,-1],[-7,2]]"),
        ("rref([[1,2,5],[3,4,6]])", "R2 − 3·R1 | [[1,2,5],[0,-2,-9]]"),
        ("rref([[0,2,1],[2,4,3],[1,1,1]])", "swap R1 and R3"),
    ] {
        let text = told(&mut s, input);
        assert!(text.contains(part), "{input}: {text}");
    }
    for input in ["det([[x,1],[1,2]])", "rref([[1,0],[0,1]])", "inv([[1,2],[2,4]])"] {
        assert!(steps(&mut s, input).is_none(), "{input}");
    }
}
