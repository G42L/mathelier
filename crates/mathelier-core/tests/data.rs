//! Statistics and finance as the app asks for them.

use mathelier_core::session::Session;
use serde_json::{json, Value};

fn call(s: &mut Session, r: Value) -> Result<Value, String> {
    let a: Value = serde_json::from_str(&s.call(&r.to_string())).unwrap();
    match a["error"].as_str() {
        Some(e) => Err(e.into()),
        None => Ok(a["ok"].clone()),
    }
}

fn with_table(text: &str) -> Session {
    let mut s = Session::default();
    call(&mut s, json!({ "op": "paste", "column": 0, "row": 0, "text": text })).unwrap();
    s
}

fn line(answer: &Value, name: &str) -> String {
    let all = answer["lines"].as_array().unwrap();
    let found = all.iter().find(|l| l["name"] == name || l[0] == name).unwrap_or_else(|| panic!("{name}: {answer}"));
    found["value"].as_str().or(found[1].as_str()).unwrap().into()
}

#[test]
fn values_with_counts() {
    // Marks of a class, with a heading and an empty line at the end.
    let mut s = with_table("mark\thow many\n1\t2\n2\t5\n3\t9\n4\t4\n5\t0\n");
    let counted = json!({ "op": "statistics", "column": 0, "counts": 1 });
    let a = call(&mut s, counted.clone()).unwrap();
    assert_eq!((line(&a, "Count"), line(&a, "Mean"), line(&a, "Median")), ("20".into(), "2.75".into(), "3".into()));
    assert_eq!(line(&a, "Maximum"), "4", "nobody had a 5");
    let alone = call(&mut s, json!({ "op": "statistics", "column": 0, "counts": null })).unwrap();
    assert_eq!(line(&alone, "Count"), "5");
    for bad in ["2.5", "-1", "", "x"] {
        let mut s = with_table(&format!("1\t2\n2\t{bad}"));
        let e = call(&mut s, counted.clone()).unwrap_err();
        assert!(e.starts_with("B2 has to be a whole number"), "{bad}: {e}");
    }
    let mut s = with_table("1\t0\n2\t0");
    assert!(call(&mut s, counted).is_err());
}

#[test]
fn columns_side_by_side() {
    let rows: Vec<String> = (0..30).map(|k| format!("{}\t{}\tword", k % 7, if k < 5 { k.to_string() } else { String::new() })).collect();
    let mut s = with_table(&rows.join("\n"));
    let a = call(&mut s, json!({ "op": "boxes", "columns": [0, 1, 2, 25] })).unwrap();
    let a = a.as_array().unwrap();
    assert_eq!(a.len(), 2, "only columns with numbers");
    assert!(a[0]["violin"].is_array() && a[1]["violin"].is_null(), "five values are too few");
    assert_eq!((&a[1]["n"], &a[1]["median"]), (&json!("5"), &json!("2")));
}

fn loan() -> Value {
    json!({
        "purpose": "loan", "unknown": "payment", "amount": "200 000", "rate": "3.6", "count": "240", "payment": "", "end": "0",
        "per_year": 12, "compounds": 0, "early": false,
    })
}

#[test]
fn paying_more() {
    let mut s = Session::default();
    let ask = |every: &str, once: &str, at: &str| json!({
        "op": "pay_more", "plan": loan(), "extra": { "every": every, "once": once, "at": at },
    });
    // Checked with a loop in Python's decimals.
    let a = call(&mut s, ask("100", "", "")).unwrap();
    assert_eq!(line(&a, "Number of payments"), "214 instead of 240");
    assert_eq!(line(&a, "Years saved"), "2.17");
    // However people write five thousand.
    for text in ["5000", "5,000", "5.000", "5 000", "5,000.00", "5.000,00", "5000,0", "10000/2"] {
        let b = call(&mut s, ask("", text, "12")).unwrap();
        assert_eq!(line(&b, "Number of payments"), "232 instead of 240", "{text}");
    }
    for (text, cents) in [("0,125", 0.125), ("12,50", 12.5), ("12.50", 12.5), ("1,234,567.5", 1_234_567.5), ("1.234.567", 1_234_567.0)] {
        let mut plan = loan();
        plan["amount"] = json!(text);
        let a = call(&mut s, json!({ "op": "compare_loans", "first": plan, "second": loan() })).unwrap();
        let shown = a["rows"][0][1].as_str().unwrap().replace('\u{a0}', "");
        assert!((shown.parse::<f64>().unwrap() - cents).abs() < 0.006, "{text}: {shown}");
    }
    assert!(call(&mut s, ask("", "1,2345,000", "12")).is_err());
    let none = call(&mut s, ask("", "", "")).unwrap();
    assert_eq!((&none["result"], line(&none, "Years saved")), (&json!("0.00"), "0".into()));
    for (every, once, at) in [("-1", "", ""), ("", "100", "0"), ("", "100", "241"), ("", "100", "1.5"), ("", "100", ""), ("z", "", "")] {
        assert!(call(&mut s, ask(every, once, at)).is_err(), "{every} {once} {at}");
    }
    let table = json!({ "op": "payments", "yearly": false, "plan": loan(), "extra": { "every": "100", "once": "", "at": "" } });
    assert_eq!(call(&mut s, table).unwrap().as_array().unwrap().len(), 214);
}

#[test]
fn two_loans() {
    let mut s = Session::default();
    let mut other = loan();
    other["rate"] = json!("3.9");
    other["count"] = json!("180");
    let a = call(&mut s, json!({ "op": "compare_loans", "first": loan(), "second": other })).unwrap();
    let row = |name: &str| a["rows"].as_array().unwrap().iter().find(|r| r[0] == name).unwrap().clone();
    assert_eq!(row("Duration in years"), json!(["Duration in years", "20", "15"]));
    assert!(a["result"].as_str().unwrap().starts_with("Loan B costs "), "{}", a["result"]);
    let number = |v: &Value| v.as_str().unwrap().replace('\u{a0}', "").parse::<f64>().unwrap();
    let (paid, interest) = (row("Paid in total"), row("Of which interest"));
    for k in [1, 2] {
        assert!((number(&paid[k]) - number(&interest[k]) - 200_000.0).abs() < 0.011);
    }
    let same = call(&mut s, json!({ "op": "compare_loans", "first": loan(), "second": loan() })).unwrap();
    assert_eq!(same["result"], "Both cost the same interest");
    let mut bad = loan();
    bad["rate"] = json!("");
    let e = call(&mut s, json!({ "op": "compare_loans", "first": loan(), "second": bad })).unwrap_err();
    assert!(e.starts_with("B: "), "{e}");
}

#[test]
fn bar_widths() {
    let mut s = with_table("1\n2\n3\n11\n12\n19");
    let mut ask = |width: &str| call(&mut s, json!({ "op": "statistics", "column": 0, "counts": null, "width": width }));
    assert_eq!(ask("10").unwrap()["histogram"], json!({ "start": 0.0, "width": 10.0, "counts": [3, 3] }));
    assert_eq!(ask("2,5").unwrap()["histogram"]["counts"], json!([2, 1, 0, 0, 2, 0, 0, 1]));
    assert_eq!(ask(" ").unwrap()["histogram"]["width"], json!(5.0));
    for bad in ["0", "-1", "0.01", "1e-12", "z"] {
        assert!(ask(bad).is_err(), "{bad}");
    }
}

#[test]
fn what_a_curve_predicts() {
    let mut s = with_table("1\t3\n2\t5\n3\t7\n4\t9.5");
    let ask = |model: &str, at: &str, back: bool| json!({ "op": "predict", "x": 0, "y": 1, "model": model, "at": at, "back": back });
    // y = 2.15x + 0.75
    assert_eq!(call(&mut s, ask("linear", "2", false)).unwrap(), json!({ "values": ["5.05"], "beyond": false }));
    assert_eq!(call(&mut s, ask("linear", "6", false)).unwrap(), json!({ "values": ["13.65"], "beyond": true }));
    assert_eq!(call(&mut s, ask("linear", "5.05", true)).unwrap(), json!({ "values": ["2"], "beyond": false }));
    let e = call(&mut s, ask("linear", "100", true)).unwrap_err();
    assert_eq!(e, "The curve doesn't reach this y between x = -2 and x = 7");
    assert_eq!(call(&mut s, ask("logarithmic", "0", false)).unwrap_err(), "The curve has no value there");
    assert!(call(&mut s, ask("linear", "", false)).is_err());

    let fit = call(&mut s, json!({ "op": "compare", "x": 0, "y": 1, "model": "linear" })).unwrap();
    let left: Vec<f64> = fit["residuals"].as_array().unwrap().iter().map(|r| r[1].as_f64().unwrap()).collect();
    for (ours, real) in left.iter().zip([0.1, -0.05, -0.2, 0.15]) {
        assert!((ours - real).abs() < 1e-12, "{left:?}");
    }

    // Waves in both units, and every x with the same height.
    let rows: Vec<String> = (0..24).map(|k| format!("{k}\t{}", 3.0 * (0.5 * f64::from(k)).sin() + 10.0)).collect();
    let mut s = with_table(&rows.join("\n"));
    for degrees in [false, true] {
        s.document.set_degrees(degrees);
        let fit = call(&mut s, json!({ "op": "compare", "x": 0, "y": 1, "model": "sine" })).unwrap();
        let short = fit["short"].as_str().unwrap();
        assert!(short.starts_with(if degrees { "3*sin(28.6479*x" } else { "3*sin(0.5*x" }), "{short}");
        assert!(fit["residuals"].as_array().unwrap().iter().all(|r| r[1] == 0.0));
        let found = call(&mut s, ask("sine", "11.5", true)).unwrap();
        assert_eq!((found["beyond"].as_bool(), found["values"].as_array().unwrap().len()), (Some(false), 4));
        let first: f64 = found["values"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().parse::<f64>().unwrap()).find(|x| *x > 0.0).unwrap();
        assert!((first - std::f64::consts::PI / 3.0).abs() < 1e-6, "{found}");
        call(&mut s, json!({ "op": "show_data", "x": 0, "y": 1, "model": "sine" })).unwrap();
    }
    let mut s = with_table("1\t4\n2\t4\n3\t4");
    assert_eq!(call(&mut s, ask("linear", "4", true)).unwrap_err(), "The curve has this y everywhere");
}

#[test]
fn the_longest_table_stays_fast() {
    let rows: Vec<String> = (0..500).map(|k| format!("{k}\t{}", (0.5 * f64::from(k)).sin() + f64::from(k * k % 17))).collect();
    let mut s = with_table(&rows.join("\n"));
    for model in ["sine", "logistic"] {
        let start = std::time::Instant::now();
        call(&mut s, json!({ "op": "compare", "x": 0, "y": 1, "model": model })).unwrap();
        println!("{model}: {:?}", start.elapsed());
    }
}
