//! Angles in degrees. Giac's own mode for them gives wrong integrals, so the
//! bridge converts around radians; this checks the results numerically.

use cas_core::{CasEngine, Evaluation, DEGREES};
use cas_giac::GiacEngine;
use std::time::Duration;

fn evaluate(setup: &[&str], input: &str) -> Result<Evaluation, String> {
    let mut all = vec![DEGREES.to_string()];
    all.extend(setup.iter().map(|s| s.to_string()));
    GiacEngine.evaluate(&all, input, Duration::from_secs(10)).map_err(|e| e.to_string())
}

fn exact(input: &str) -> String {
    evaluate(&[], input).unwrap_or_else(|e| panic!("{input}: {e}")).exact
}

fn number(setup: &[&str], input: &str) -> f64 {
    let e = evaluate(setup, input).unwrap_or_else(|e| panic!("{input}: {e}"));
    e.approx.as_ref().unwrap_or(&e.exact).parse().unwrap_or_else(|_| panic!("{input}: {e:?}"))
}

#[test]
fn everyday_answers() {
    for (input, expected) in [
        ("sin(30)", "1/2"),
        ("cos(90)", "0"),
        ("tan(45)", "1"),
        ("asin(1/2)", "30"),
        ("acos(-1)", "180"),
        ("atan(1)", "45"),
        ("arg(i)", "90"),
        ("sin(x)", "sin(x)"),
        ("asin(x)", "asin(x)"),
        ("asin(1/3)", "asin(1/3)"),
        ("2*asin(1/3)", "2*asin(1/3)"),
        ("sin(asin(x))", "x"),
        ("diff(sin(x),x)", "pi/180*cos(x)"),
        ("simplify(sin(x)^2+cos(x)^2)", "1"),
        ("(x+1)^2", "(x+1)^2"),
        ("factor(x^2-1)", "(x-1)*(x+1)"),
        ("solve(sin(x)=1/2,x)", "[30,150]"),
        ("e^(i*pi)", "-1"),
        ("sinh(0)", "0"),
        ("[sin(30),sin(90)]", "[1/2,1]"),
    ] {
        assert_eq!(exact(input), expected, "{input}");
    }
}

#[test]
fn decimals_are_those_of_the_exact_answer() {
    for (input, expected) in [
        ("sin(1)", 0.01745240643728351),
        ("sin(20.0)", 0.3420201433256687),
        ("asin(0.3)", 17.45760312372209),
        ("asin(1/3)", 19.47122063449069),
        ("atan(2)+1", 64.43494882292201),
        ("cos(10)*asin(1/3)", 19.17540994),
        ("1/atan(2)", 0.015764180763739),
        ("evalf(limit(sin(x)/x,x,0))", 0.017453292519943),
        ("integrate(sin(x),x,0,180)", 114.59155902616465),
        ("integrate(1/(1+x^2),x,0,1)", std::f64::consts::FRAC_PI_4),
    ] {
        let found = number(&[], input);
        assert!((found - expected).abs() < 1e-7 * expected.abs(), "{input}: {found}");
        // The exact form means the same when it is typed in again.
        let again = number(&[], &format!("evalf({})", exact(input)));
        assert!((again - expected).abs() < 1e-7 * expected.abs(), "{input}: {} is {again}", exact(input));
    }
}

/// The derivative of each antiderivative is the function again.
#[test]
fn integrals_are_right() {
    for f in [
        "sin(x)", "cos(2x)", "tan(x)", "x*sin(x)", "sin(x)^2", "1/(1+x^2)", "1/sqrt(4-x^2)", "exp(x)*sin(x)",
        "asin(x/3)", "atan(x)", "x*atan(x)", "1/(2+cos(x))", "sqrt(4-x^2)", "1/(x^2+x+1)", "sin(x)*cos(3x)",
        "1/cos(x)", "x^2*cos(x)", "1/(x^3+1)", "sqrt(1+x^2)", "acos(x/3)", "sin(ln(x))", "1/(1+tan(x))",
        "exp(2x)*cos(3x)", "x/(x^4+1)",
    ] {
        let integral = exact(&format!("integrate({f},x)"));
        assert!(!integral.contains("integrate"), "{f}: {integral}");
        let define = format!("F(x):={integral}");
        let slope = number(&[&define], "evalf((F(1.3001)-F(1.2999))/0.0002)");
        let value = number(&[&format!("f(x):={f}")], "evalf(f(1.3))");
        assert!((slope - value).abs() < 1e-5 * (1.0 + value.abs()), "{f}: {integral} grows by {slope}, not {value}");
    }
}

/// Solutions solve their equation, also where Giac's own mode went wrong.
#[test]
fn equations_are_right() {
    let y = exact("desolve(y''+y=0,x,y)");
    assert!(!y.contains("cos(x)") && y.contains("cos(180*x/pi)"), "{y}");
    assert_eq!(number(&[], "evalf(subst(diff(tan(x),x),x=45))").to_string()[..8], *"0.034906");
    let found = exact("solve(sin(x)+cos(x)=1,x)");
    for x in found.trim_matches(&['[', ']'][..]).split(',') {
        assert!((number(&[], &format!("evalf(sin({x})+cos({x}))")) - 1.0).abs() < 1e-9, "{found}");
    }
    assert!(evaluate(&[], "taylor(sin(x),x,0,3)").unwrap().exact.contains("pi"));
}

#[test]
fn definitions_mean_degrees_too() {
    assert_eq!(evaluate(&["f(x):=2*sin(x)", "a:=(30)"], "f(a)").unwrap().exact, "1");
    assert_eq!(evaluate(&["b:=(asin(1/3))"], "sin(b)").unwrap().exact, "1/3");
    let e = evaluate(&[], "polar_coordinates(1+i)").unwrap_err();
    assert!(e.contains("radians only"), "{e}");
    // Without the first line nothing changes.
    let radians = GiacEngine.evaluate(&[], "asin(1/2)", Duration::from_secs(5)).unwrap();
    assert_eq!(radians.exact, "pi/6");
}
