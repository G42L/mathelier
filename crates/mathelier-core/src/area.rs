//! Definite integrals that Giac can't settle. Where it is unsure it answers
//! with two different numbers, such as `[13.3,16.0]`, and some integrals take
//! it longer than the time limit. Those are calculated here instead, and get a
//! number only if it is certain. All others are checked in the same way.

use crate::document::format_number;
use crate::eval::{compile_with, constant, Curve, Definitions, Function};
use crate::parse::{parse, Ast};
use crate::poles::{definitions, pole};
use cas_core::{CasError, Evaluation};

/// As many digits as are certain in a result.
const DIGITS: usize = 9;
const MAX_PIECES: usize = 6000;

/// The result of `input` after `setup`, without the doubts.
pub fn settle(input: &str, setup: &[String], result: Result<Evaluation, CasError>) -> Result<Evaluation, CasError> {
    // Quick, because nearly nothing in a history is an integral.
    if !input.contains("int") {
        return result;
    }
    let unsure = match &result {
        Ok(v) => {
            let open = v.exact.contains("integrate(") && v.approx.is_none();
            open || v.exact.contains('[') || v.approx.as_ref().is_some_and(|a| a.contains('['))
        }
        Err(e) => *e == CasError::Timeout,
    };
    if !unsure {
        return result;
    }
    let Some(text) = value_of(input) else { return result };
    let Some(number) = number(text, setup) else { return result };
    let approx = number.map(|v| format_number(v, DIGITS));
    match (result, approx) {
        (Ok(v), approx) => Ok(Evaluation { exact: if v.exact.contains('[') { text.into() } else { v.exact }, approx }),
        (Err(_), Some(n)) => Ok(Evaluation { exact: text.into(), approx: Some(n) }),
        (Err(e), None) => Err(e),
    }
}

/// What the result of `input` should be, if it is something else.
pub fn doubt(input: &str, setup: &[String], exact: &str, approx: Option<&str>) -> Option<String> {
    if !input.contains("int") {
        return None;
    }
    let given = constant(&parse(approx.unwrap_or(exact)).ok()?, &Definitions::new()).ok()?;
    let checked = number(value_of(input)?, setup)??;
    let off = (given - checked).abs();
    // NaN is no reason for doubt: complex numbers.
    (off > 1e-9 && off > 1e-6 * given.abs().max(checked.abs())).then(|| format_number(checked, DIGITS))
}

/// The expression whose value `input` gives; none if it defines a function.
fn value_of(input: &str) -> Option<&str> {
    match input.split_once(":=") {
        Some((name, _)) if name.contains('(') => None,
        Some((_, value)) => Some(value.trim()),
        None => Some(input.trim()),
    }
}

/// `text`, if it has definite integrals and is supposed to be one number. The
/// inner `None` means that the number is not certain.
fn number(text: &str, setup: &[String]) -> Option<Option<f64>> {
    let (ast, d) = (parse(text).ok()?, definitions(setup));
    let mut integrals = 0;
    // Units and other variables are left to Giac.
    let one = replace(&ast, &mut |f, x, a, b| {
        integrals += 1;
        (compile_with(f, &d, x).is_ok() && limit(a, &d).is_some() && limit(b, &d).is_some()).then_some(1.0)
    })?;
    if integrals == 0 || constant(&one, &d).is_err() {
        return None;
    }
    let known = || {
        if pole(text, setup, "").is_some() {
            return None;
        }
        let ast = replace(&ast, &mut |f, x, a, b| {
            integral(&compile_with(f, &d, x).ok()?, limit(a, &d)?, limit(b, &d)?)
        })?;
        constant(&ast, &d).ok().filter(|v| v.is_finite())
    };
    Some(known())
}

/// `ast` with every definite integral replaced by its value.
fn replace(ast: &Ast, value: &mut impl FnMut(&Ast, &str, &Ast, &Ast) -> Option<f64>) -> Option<Ast> {
    Some(match ast {
        Ast::Num(_) | Ast::Name(_) => ast.clone(),
        Ast::Neg(a) => Ast::Neg(Box::new(replace(a, value)?)),
        Ast::Not(a) => Ast::Not(Box::new(replace(a, value)?)),
        Ast::Bin(op, a, b) => Ast::Bin(*op, Box::new(replace(a, value)?), Box::new(replace(b, value)?)),
        Ast::Call(name, args) => match (name.as_str(), &args[..]) {
            ("integrate" | "int", [f, Ast::Name(x), a, b]) => Ast::Num(value(f, x, a, b)?),
            _ => Ast::Call(name.clone(), args.iter().map(|a| replace(a, value)).collect::<Option<_>>()?),
        },
    })
}

/// The integral of a function, and the area that it encloses with the axis.
pub fn enclosed(f: &impl Fn(f64) -> f64, from: f64, to: f64) -> Option<(f64, f64)> {
    let (low, high) = (from.min(to), from.max(to));
    let size = sum(&|x| f(x).abs(), low, high)?;
    // Zero within the size of what cancels out.
    let whole = if size == 0.0 { 0.0 } else { sum(f, low, high).or_else(|| sum(&|x| f(x) + 1.0, low, high).map(|v| v - (high - low)))? };
    let whole = if whole.abs() < 1e-10 * size { 0.0 } else { whole };
    Some((if from > to { -whole } else { whole }, size))
}

fn limit(ast: &Ast, d: &Definitions) -> Option<f64> {
    match ast {
        Ast::Name(n) if n == "infinity" || n == "inf" => Some(f64::INFINITY),
        Ast::Neg(a) => limit(a, d).map(|v| -v),
        _ => constant(ast, d).ok(),
    }
}

fn integral(f: &Function, from: f64, to: f64) -> Option<f64> {
    if from.is_nan() || to.is_nan() {
        return None;
    }
    if from > to {
        return integral(f, to, from).map(|v| -v);
    }
    match (from.is_finite(), to.is_finite()) {
        (true, true) => sum(&|x| f.value(x), from, to),
        // x = from + t/(1-t), and so on.
        (true, false) => sum(&|t: f64| f.value(from + t / (1.0 - t)) / (1.0 - t).powi(2), 0.0, 1.0),
        (false, true) => sum(&|t: f64| f.value(to - t / (1.0 - t)) / (1.0 - t).powi(2), 0.0, 1.0),
        (false, false) => {
            sum(&|t: f64| f.value(t / (1.0 - t * t)) * (1.0 + t * t) / (1.0 - t * t).powi(2), -1.0, 1.0)
        }
    }
}

// Gauss-Kronrod: 15 points, 7 of which give a second opinion.
const AT: [f64; 8] = [
    0.991_455_371_120_812_6, 0.949_107_912_342_758_5, 0.864_864_423_359_769_1, 0.741_531_185_599_394_4,
    0.586_087_235_467_691_1, 0.405_845_151_377_397_2, 0.207_784_955_007_898_47, 0.0,
];
const ALL: [f64; 8] = [
    0.022_935_322_010_529_224, 0.063_092_092_629_978_55, 0.104_790_010_322_250_18, 0.140_653_259_715_525_92,
    0.169_004_726_639_267_9, 0.190_350_578_064_785_4, 0.204_432_940_075_298_9, 0.209_482_141_084_727_82,
];
const SEVEN: [f64; 4] =
    [0.129_484_966_168_869_7, 0.279_705_391_489_276_64, 0.381_830_050_505_118_93, 0.417_959_183_673_469_4];

struct Piece {
    from: f64,
    to: f64,
    value: f64,
    size: f64,
    doubt: f64,
}

fn piece(f: &impl Fn(f64) -> f64, from: f64, to: f64) -> Option<Piece> {
    let (center, half) = (from / 2.0 + to / 2.0, to / 2.0 - from / 2.0);
    let (mut all, mut seven, mut size) = (0.0, 0.0, 0.0);
    for k in 0..8 {
        let ys = [f(center - half * AT[k]), if k == 7 { 0.0 } else { f(center + half * AT[k]) }];
        all += ALL[k] * (ys[0] + ys[1]);
        size += ALL[k] * (ys[0].abs() + ys[1].abs());
        if k % 2 == 1 {
            seven += SEVEN[k / 2] * (ys[0] + ys[1]);
        }
    }
    let p = Piece { from, to, value: all * half, size: size * half, doubt: (all - seven).abs() * half };
    (p.value.is_finite() && p.size.is_finite()).then_some(p)
}

/// The area under `f`, or `None` if there is any doubt about its digits. A
/// jump of the function can hide between the points and remain unnoticed, but
/// not in the same way with others. So two calculations have to agree.
fn sum(f: &impl Fn(f64) -> f64, from: f64, to: f64) -> Option<f64> {
    if from == to {
        return Some(0.0);
    }
    let mut found: Vec<f64> = Vec::new();
    for turn in 0..4 {
        let new = with_points(f, from, to, turn)?;
        if found.iter().any(|v| (v - new).abs() <= 2e-10 * new.abs()) {
            return Some(new);
        }
        found.push(new);
    }
    None
}

fn with_points(f: &impl Fn(f64) -> f64, from: f64, to: f64, turn: usize) -> Option<f64> {
    // Uneven, so that nothing regular in the function stays hidden.
    const START: usize = 300;
    let at = |k: usize| match k {
        0 => from,
        START => to,
        _ => from + (to - from) * (k as f64 + 0.4 * ((k as f64 * 0.618_034 + turn as f64 * 0.377).fract() - 0.5)) / START as f64,
    };
    let mut pieces = (0..START).map(|k| piece(f, at(k), at(k + 1))).collect::<Option<Vec<_>>>()?;
    loop {
        let total = |part: fn(&Piece) -> f64| pieces.iter().map(part).sum::<f64>();
        let (value, size, doubt) = (total(|p| p.value), total(|p| p.size), total(|p| p.doubt));
        if size == 0.0 || doubt <= 1e-13 * size && value.abs() < 1e-13 * size {
            return Some(0.0);
        }
        if doubt <= 1e-10 * value.abs() {
            return Some(value);
        }
        // All pieces with more than their share of the doubt are halved.
        let share = doubt / pieces.len() as f64 / 2.0;
        let (rough, mut fine): (Vec<_>, Vec<_>) = pieces.into_iter().partition(|p| p.doubt > share);
        if rough.is_empty() || fine.len() + 2 * rough.len() > MAX_PIECES {
            return None;
        }
        for p in rough {
            let middle = p.from / 2.0 + p.to / 2.0;
            if middle <= p.from || middle >= p.to {
                return None;
            }
            fine.push(piece(f, p.from, middle)?);
            fine.push(piece(f, middle, p.to)?);
        }
        pieces = fine;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(exact: &str, approx: Option<&str>) -> Result<Evaluation, CasError> {
        Ok(Evaluation { exact: exact.into(), approx: approx.map(Into::into) })
    }

    #[test]
    fn integrals_that_took_too_long_get_their_number() {
        // Compared with mpmath.
        for (input, expected) in [
            ("integrate(atan(x^2+4),x,-3,4)", "9.96238703"),
            ("integrate(e^(-x^2),x,0,infinity)", "0.886226925"),
            ("integrate(e^(-x^2),x,-infinity,infinity)", "1.77245385"),
            ("integrate(1/sqrt(x),x,0,4)", "4"),
            ("integrate(ln(x),x,0,1)", "-1"),
            ("integrate(cos(e^(x^2)),x,-3,0)", "0.002328454"),
            ("integrate(abs(sin(x)),x,5,0)", "-3.28366219"),
            ("integrate(sin(x),x,-2,2)", "0"),
            ("a:=2*integrate(floor(x),x,0,3.5)", "9"),
        ] {
            let v = settle(input, &[], Err(CasError::Timeout)).unwrap_or_else(|e| panic!("{input}: {e:?}"));
            assert_eq!(v.approx.as_deref(), Some(expected), "{input}");
        }
        let v = settle("integrate(f(x),x,0,k)", &["f(x):=x^k".into(), "k:=2".into()], Err(CasError::Timeout));
        assert_eq!(v.unwrap().approx.as_deref(), Some("2.66666667"));
    }

    #[test]
    fn jumps_are_not_overlooked() {
        // Sawtooth waves, whose areas are known.
        for k in 0..400 {
            let (a, b) = (1.0 + k as f64 * 0.0371, (k as f64 * 0.7).sin());
            let area = |x: f64| {
                let u = a * x + b;
                let rest = u - std::f64::consts::PI * (u / std::f64::consts::PI).round();
                rest * rest / 2.0 / a
            };
            let input = format!("integrate(atan(tan({a}*x+({b}))),x,-2,2)");
            if let Some(Some(v)) = number(&input, &[]) {
                let right = area(2.0) - area(-2.0);
                assert!((v - right).abs() < 1e-9, "{input}: {v} instead of {right}");
            }
        }
    }

    #[test]
    fn two_answers_are_none() {
        let v = settle("integrate(tan(x^3),x,-2,3)", &[], value("integrate(tan(x^3),x,-2,3)", Some("[16.0,7.6]"))).unwrap();
        assert_eq!((v.exact.as_str(), v.approx), ("integrate(tan(x^3),x,-2,3)", None));
        let v = settle("integrate(atan(x^3*(x^2+7)),x,0,1)", &[], value("[atan(8)/2,0.7]", Some("[0.72,0.7]"))).unwrap();
        assert_eq!((v.exact.as_str(), v.approx.as_deref()), ("integrate(atan(x^3*(x^2+7)),x,0,1)", Some("0.706453938")));
    }

    #[test]
    fn wrong_results_are_noticed() {
        let of = |input: &str, exact: &str, approx| doubt(input, &[], exact, approx);
        let wrong = of("integrate(x*exp(x^3),x,-1,1)", "igamma(2/3,-1)/3-igamma(2/3,1)/3", Some("-1.13109319499"));
        assert_eq!(wrong.as_deref(), Some("0.431300867"));
        assert_eq!(of("integrate(abs(x),x,-1,1)", "0", None).as_deref(), Some("1"));
        for (input, exact, approx) in [
            ("integrate(x^2,x,0,1)", "1/3", Some("0.333333333333")),
            ("integrate(sin(x),x,-2,2)", "0", None),
            ("integrate(1/x,x,-1,1)", "0", None),
            ("integrate(sqrt(x),x,-1,1)", "2/3+2/3*i", None),
            ("2*integrate(e^(-x^2),x,0,infinity)", "√(π)", Some("1.77245385091")),
            ("integrate(1/x^2,x,1,infinity)", "1", None),
            ("integrate(x^2,x)", "x^3/3", None),
        ] {
            assert_eq!(of(input, exact, approx), None, "{input}");
        }
    }

    #[test]
    fn everything_else_stays_as_it_is() {
        for (input, exact, approx) in [
            ("integrate(x,x,0,1)", "1/2", Some("0.5")),
            ("[integrate(x,x,0,1),2]", "[1/2,2]", Some("[0.5,2.0]")),
            ("solve(integrate(t,t,0,2)*x=1,x)", "[1/2]", Some("[0.5]")),
            ("integrate(x^2,x)", "x^3/3", None),
            ("integrate(a*t,t,0,1)", "a/2", None),
            ("integrate(3_m/_s^2*t,t,0,4_s)", "[24,_m]", None),
        ] {
            assert_eq!(settle(input, &[], value(exact, approx)), value(exact, approx), "{input}");
        }
        for input in ["integrate(1/x,x,-1,1)", "integrate(sin(x),x,0,infinity)", "integrate(sin(1/x)/x,x,0,1)", "2^2^9", "integrate(ln(x),x,-1,1)"] {
            assert_eq!(settle(input, &[], Err(CasError::Timeout)), Err(CasError::Timeout), "{input}");
        }
        assert!(settle("f(x):=integrate(x,x,0,1)", &[], Err(CasError::Timeout)).is_err());
    }
}
