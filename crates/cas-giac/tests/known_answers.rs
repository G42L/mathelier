use cas_core::{CasEngine, CasError, Evaluation};
use cas_giac::GiacEngine;
use std::time::Duration;

fn eval(input: &str) -> Result<Evaluation, CasError> {
    GiacEngine.evaluate(&[], input, Duration::from_secs(10))
}

fn number(input: &str) -> f64 {
    let v = eval(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let text = v.approx.unwrap_or(v.exact);
    text.parse().unwrap_or_else(|_| panic!("{input} gave {text}"))
}

/// Answers are compared by asking whether the difference simplifies to 0,
/// because several forms of the same result are correct.
#[test]
fn symbolic_answers() {
    for (input, expected) in [
        ("integrate(x*sin(x),x)", "sin(x)-x*cos(x)"),
        ("integrate(1/(x^4+1),x,0,inf)", "pi*sqrt(2)/4"),
        ("integrate(exp(-x^2),x,-inf,inf)", "sqrt(pi)"),
        ("diff(x^x,x)", "x^x*(ln(x)+1)"),
        ("limit((1+1/n)^n,n,inf)", "e"),
        ("limit(sin(x)/x,x,0)", "1"),
        ("sum(1/k^2,k,1,inf)", "pi^2/6"),
        ("factor(x^4-1)", "(x-1)*(x+1)*(x^2+1)"),
        ("det([[1,2],[3,4]])", "-2"),
        ("sqrt(8)", "2*sqrt(2)"),
    ] {
        let difference = format!("simplify(({input})-({expected}))");
        assert_eq!(eval(&difference).unwrap().exact, "0", "{input}");
    }
}

#[test]
fn unevaluated_integrals_do_not_hide_as_answers() {
    let v = eval("integrate(x*sin(x),x)").unwrap();
    assert!(!v.exact.contains("integrate"), "{}", v.exact);
}

/// Checks Giac's definite integrals against Simpson's rule written in Rust,
/// so an error in Giac cannot confirm itself.
#[test]
fn integrals_match_independent_quadrature() {
    fn simpson(f: fn(f64) -> f64, a: f64, b: f64) -> f64 {
        let n = 2000;
        let h = (b - a) / n as f64;
        let inner: f64 = (1..n)
            .map(|i| f(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 })
            .sum();
        (f(a) + inner + f(b)) * h / 3.0
    }
    let cases: [(&str, fn(f64) -> f64, f64, f64); 7] = [
        ("x*sin(x)", |x| x * x.sin(), 0.0, 3.0),
        ("x^2*exp(-x)", |x| x * x * (-x).exp(), 0.0, 4.0),
        ("1/(x^3+1)", |x| 1.0 / (x.powi(3) + 1.0), 0.0, 2.0),
        ("ln(x)^2", |x| x.ln().powi(2), 1.0, 5.0),
        ("sin(x)^3*cos(x)^2", |x| x.sin().powi(3) * x.cos().powi(2), 0.0, 2.0),
        ("atan(x)", |x| x.atan(), 0.0, 1.0),
        ("sqrt(4-x^2)", |x| (4.0 - x * x).sqrt(), 0.0, 1.0),
    ];
    for (text, f, a, b) in cases {
        let giac = number(&format!("integrate({text},x,{a},{b})"));
        let ours = simpson(f, a, b);
        assert!((giac - ours).abs() < 1e-8, "{text}: Giac {giac}, Simpson {ours}");
    }
}

#[test]
fn decimals_appear_only_when_useful() {
    assert_eq!(eval("1+1").unwrap().approx, None);
    assert_eq!(eval("x+1").unwrap().approx, None);
    assert!((number("pi*sqrt(2)/4") - 1.110720734539).abs() < 1e-9);
}

#[test]
fn constants_are_simplified() {
    for (input, expected) in [
        ("sqrt(8)^2", "8"),
        ("(1+sqrt(2))^2", "2*√2+3"),
        ("1/2+1/3", "5/6"),
        ("ifactor(12)", "2^2*3"),
        ("factor(x^2-1)", "(x-1)*(x+1)"),
        ("pi*sqrt(2)/4", "pi*√2/4"),
        ("solve(x^2=8,x)", "[-2*√2,2*√2]"),
    ] {
        assert_eq!(eval(input).unwrap().exact, expected, "{input}");
    }
}

#[test]
fn big_integers_are_exact() {
    assert_eq!(eval("2^100").unwrap().exact, "1267650600228229401496703205376");
}

#[test]
fn definitions_apply_to_one_request_only() {
    let limit = Duration::from_secs(10);
    let setup = ["f(x):=a*x^2".to_string(), "a:=3".to_string()];
    assert_eq!(GiacEngine.evaluate(&setup, "f(2)", limit).unwrap().exact, "12");
    assert_eq!(eval("a+1").unwrap().exact, "a+1");
    assert_eq!(eval("f(2)").unwrap().exact, "f(2)");
}

#[test]
fn errors_are_reported() {
    for bad in ["2+", "sin(", "x*)3", "3 4"] {
        assert!(matches!(eval(bad), Err(CasError::Syntax(_))), "{bad}");
    }
    assert!(matches!(eval("0/0"), Err(CasError::Evaluation(_))));
    assert_eq!(eval("1+1").unwrap().exact, "2", "engine still usable after errors");
}

/// Giac alone overlooks the poles of tangents; giac-sys/build.rs corrects it.
#[test]
fn a_tangent_has_no_fixed_sign() {
    for (input, expected) in [
        ("abs(tan(x+6))", "abs(tan(x+6))"),
        ("abs(tan(5*x-8))", "abs(tan(5*x-8))"),
        ("abs(tan(1/x))", "abs(tan(1/x))"),
        ("sqrt(tan(x+6)^2)", "abs(tan(x+6))"),
        ("sign(tan(x-7))", "sign(tan(x-7))"),
        ("abs(tan(6))", "-tan(6)"),
        ("abs(sin(x)-2)", "-sin(x)+2"),
    ] {
        assert_eq!(eval(input).unwrap().exact, expected, "{input}");
    }
    let slope = eval("subst(diff(abs(tan(x+6)),x),x=0.0)").unwrap();
    assert!((slope.exact.parse::<f64>().unwrap() + 1.0846).abs() < 1e-3, "{}", slope.exact);
}

/// Corrected in giac-sys/build.rs too.
#[test]
fn integrals_of_exponentials_of_powers() {
    // Compared with mpmath.
    for (input, expected) in [
        ("integrate(x*exp(x^3),x,-1,1)", 0.431300867228),
        ("integrate(x*exp(x^3),x,-2,-1)", -0.10142259532),
        ("integrate(exp(x^3),x,-2,1)", 2.23485793227),
        ("integrate(exp(x^5),x,-1,1)", 2.09496817132),
        ("integrate(exp(-x^4),x,-1,2)", 1.75124106845),
    ] {
        assert!((number(input) - expected).abs() < 1e-9, "{input}");
    }
}
