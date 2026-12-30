//! Finds definite integrals across a pole. Giac calls most of them undefined,
//! but where both sides cancel out, as in `integrate(1/x,x,-1,1)`, it answers 0.

use crate::document::format_number;
use crate::eval::{compile_with, constant, Curve, Definition, Definitions, Function};
use crate::parse::{parse, Ast};
use cas_core::DEGREES;

const POINTS: usize = 2000;
/// Places worth a closer look; a curve with more of them is hopeless anyway.
const MAX_PLACES: usize = 300;

/// The variable and the place of a pole that spoils the result `exact` of
/// `input`, which was calculated after `setup`.
pub fn pole(input: &str, setup: &[String], exact: &str) -> Option<(String, String)> {
    // Quick, because nearly nothing in a history is an integral.
    if !input.contains("int") || ["infinity", "undef"].iter().any(|t| exact.contains(t)) {
        return None;
    }
    let text = match input.split_once(":=") {
        Some((name, _)) if name.contains('(') => return None,
        Some((_, value)) => value,
        None => input,
    };
    search(&parse(text).ok()?, &definitions(setup))
}

pub fn definitions(setup: &[String]) -> Definitions {
    let read = |line: &String| {
        let (left, body) = line.split_once(":=")?;
        let (name, params) = match left.split_once('(') {
            Some((name, rest)) => (name, rest.trim_end_matches(')').split(',').map(|p| p.trim().to_string()).collect()),
            None => (left, Vec::new()),
        };
        Some((name.trim().to_string(), Definition { params, body: body.to_string(), approx: None }))
    };
    let mut d: Definitions = setup.iter().filter_map(read).collect();
    d.degrees = setup.iter().any(|s| s == DEGREES);
    d
}

fn search(ast: &Ast, d: &Definitions) -> Option<(String, String)> {
    match ast {
        Ast::Num(_) | Ast::Name(_) => None,
        Ast::Neg(a) | Ast::Not(a) => search(a, d),
        Ast::Bin(_, a, b) => search(a, d).or_else(|| search(b, d)),
        Ast::Call(name, args) => {
            if let ("integrate" | "int", [f, Ast::Name(x), a, b]) = (name.as_str(), &args[..]) {
                let found = || {
                    let (a, b) = (constant(a, d).ok()?, constant(b, d).ok()?);
                    place(&compile_with(f, d, x).ok()?, a.min(b), a.max(b))
                };
                if let Some(at) = found() {
                    return Some((x.clone(), format_number(at, 5)));
                }
            }
            args.iter().find_map(|a| search(a, d))
        }
    }
}

/// Where `f` grows at least like `1/x`, so that the area has no limit.
fn place(f: &Function, from: f64, to: f64) -> Option<f64> {
    let width = to - from;
    if !(width.is_finite() && width > 0.0) {
        return None;
    }
    let size = |x: f64| Some(f.value(x).abs()).filter(|v| !v.is_nan()).unwrap_or(f64::INFINITY);
    // The limits are places of their own, so the points avoid them.
    let xs: Vec<f64> = (0..POINTS).map(|k| from + width * (k as f64 + 0.5) / POINTS as f64).collect();
    let ys: Vec<f64> = xs.iter().map(|x| f.value(*x)).collect();
    let mut places = vec![from, to];
    for k in 1..POINTS {
        let (mut a, mut b) = (xs[k - 1], xs[k]);
        if ys[k - 1].signum() != ys[k].signum() {
            let left = ys[k - 1].signum();
            for _ in 0..70 {
                let middle = (a + b) / 2.0;
                if f.value(middle).signum() == left { a = middle } else { b = middle }
            }
            places.push((a + b) / 2.0);
        } else if k + 1 < POINTS && size(xs[k]) >= size(xs[k - 1]) && size(xs[k]) >= size(xs[k + 1]) {
            // A peak: 1/x² has the same sign on both sides.
            b = xs[k + 1];
            for _ in 0..90 {
                let (l, r) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
                if size(l) >= size(r) { b = r } else { a = l }
            }
            places.push((a + b) / 2.0);
        }
        if places.len() > MAX_PLACES {
            return None;
        }
    }
    let grows = |at: f64, side: f64| {
        // `|f|·distance` stays the same for 1/x, and vanishes for all that has
        // an area.
        let of = |distance: f64| f.value(at + side * distance * width).abs() * distance;
        let [far, near, nearest] = [1e-4, 1e-5, 1e-6].map(of);
        [far, near, nearest].iter().all(|v| v.is_finite() && *v > 1e-9) && near >= 0.9 * far && nearest >= 0.9 * near
    };
    places
        .into_iter()
        .find(|p| *p - from > 1e-3 * width && grows(*p, -1.0) || to - *p > 1e-3 * width && grows(*p, 1.0))
        .map(|p| if p.abs() < 1e-9 * width { 0.0 } else { p })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(input: &str) -> Option<String> {
        pole(input, &[], "0").map(|(_, at)| at)
    }

    #[test]
    fn poles() {
        for (input, expected) in [
            ("integrate(1/x,x,-1,1)", "0"),
            ("integrate(1/x,x,1,-1)", "0"),
            ("2+3*integrate(1/x^3,x,-2,2)", "0"),
            ("a:=integrate(1/x,x,-1,1)", "0"),
            ("integrate(1/(t-0.3),t,-1,1)", "0.3"),
            ("integrate(1/(x-1/3)^2,x,0,1)", "0.33333"),
            ("integrate(tan(x),x,0,pi)", "1.5708"),
            ("integrate(1/x,x,0,1)", "0"),
            ("integrate(x/(x^2-2),x,-2,2)", "-1.4142"),
            ("integrate(1/sin(x),x,-1,1)", "0"),
            ("integrate(1/(1000x-1),x,-1,1)", "0.001"),
        ] {
            assert_eq!(at(input).as_deref(), Some(expected), "{input}");
        }
        let f = ["f(t):=1/(t-a)".to_string(), "a:=(2)".to_string()];
        assert_eq!(pole("integrate(f(x),x,0,4)", &f, "0"), Some(("x".into(), "2".into())));
    }

    #[test]
    fn no_false_alarms() {
        for input in [
            "integrate(x^2,x,0,1)", "integrate(ln(x),x,0,1)", "integrate(1/sqrt(x),x,0,1)", "integrate(1/sqrt(abs(x)),x,-1,1)",
            "integrate(1/cbrt(x),x,-1,1)", "integrate(sin(x)/x,x,-1,1)", "integrate(1/(1+x^2),x,-100,100)",
            "integrate(1/(x^2+0.0001),x,-1,1)", "integrate((1-cos(x))/x^2,x,-1,1)", "integrate((e^x-1-x)/x^2,x,-1,1)",
            "integrate(1/x,x,1,2)", "integrate(1/x,x)", "integrate(sin(50x),x,0,10)", "integrate(abs(x),x,-1,1)",
            "integrate(1/x,x,1,infinity)", "integrate(e^(10x),x,0,10)", "integrate(abs(x)^(-0.8),x,-1,1)", "integrate(sign(x),x,-1,1)",
            "integrate(x/x,x,-1,1)", "integrate(1/x,x,0.001,1)", "interval", "1/x", "integrate(x,x,1,1)", "integrate(0,x,0,1)",
            "integrate(floor(x),x,0,5)", "integrate(sqrt(x),x,-1,1)",
        ] {
            assert_eq!(at(input), None, "{input}");
        }
    }
}
