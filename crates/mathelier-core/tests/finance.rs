use mathelier_core::session::Session;
use serde_json::{json, Value};

fn call(s: &mut Session, request: Value) -> Value {
    serde_json::from_str(&s.call(&request.to_string())).unwrap()
}

fn loan() -> Value {
    json!({
        "op": "finance", "purpose": "loan", "unknown": "payment", "amount": "200 000", "rate": "3,6",
        "count": "20*12", "payment": "", "end": "0", "per_year": 12, "compounds": 0, "early": false,
    })
}

#[test]
fn loans() {
    let mut s = Session::default();
    let answer = call(&mut s, loan());
    let ok = &answer["ok"];
    assert_eq!(ok["result"], "1\u{a0}170.22", "{answer}");
    assert_eq!(ok["lines"][0], json!(["Paid in total", "280\u{a0}853.50"]));
    assert_eq!(ok["lines"][1], json!(["Of which interest", "80\u{a0}853.50"]));
    assert_eq!(ok["lines"][2], json!(["Duration in years", "20"]));
    assert_eq!(ok["lines"][3], json!(["Effective yearly rate", "3.659998 %"]));
    let points = ok["points"].as_array().unwrap();
    assert_eq!((points[0].clone(), points.last().unwrap().clone()), (json!([0.0, 200000.0]), json!([20.0, 0.0])));

    let mut plan = loan();
    plan.as_object_mut().unwrap().remove("op");
    let years = call(&mut s, json!({ "op": "payments", "yearly": true, "plan": plan }));
    assert_eq!(years["ok"].as_array().unwrap().len(), 20);
    let months = call(&mut s, json!({ "op": "payments", "yearly": false, "plan": plan }));
    assert_eq!(months["ok"][0], json!([1, "1\u{a0}170.22", "600.00", "199\u{a0}429.78"]));

    let mut other = loan();
    other["unknown"] = json!("count");
    other["payment"] = json!("1500");
    let answer = call(&mut s, other.clone());
    assert_eq!(answer["ok"]["result"], "170.53");
    assert!(answer["ok"]["note"].as_str().unwrap().starts_with("171 payments"), "{answer}");
    other["payment"] = json!("600");
    assert!(call(&mut s, other)["error"].as_str().unwrap().contains("never"));
    let mut missing = loan();
    missing["rate"] = json!("");
    assert_eq!(call(&mut s, missing)["error"], "The interest rate is missing");
}

#[test]
fn cash_flows_and_rates() {
    let mut s = Session::default();
    call(&mut s, json!({ "op": "paste", "column": 0, "row": 0, "text": "Flow\n-1000\n300\n420\n\n680" }));
    let answer = call(&mut s, json!({ "op": "cash_flows", "column": 0, "rate": "8" }));
    assert_eq!(answer["ok"]["result"], "137.68", "{answer}");
    assert_eq!(answer["ok"]["lines"][0], json!(["Internal rate of return", "13.50459 %"]));
    assert_eq!(answer["ok"]["lines"][2], json!(["Paid back after", "3.41"]));
    let answer = call(&mut s, json!({ "op": "convert_rate", "rate": "12", "compounds": "12", "from_effective": false }));
    assert_eq!(answer["ok"]["result"], "12.6825 %");
}
