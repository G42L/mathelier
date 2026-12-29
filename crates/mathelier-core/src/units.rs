//! Units and constants: `5_km/(20_min) -> _(km/h)`, `_c_^2*1_g`.
//!
//! The CAS never sees a unit. Each one becomes a factor times symbols for the
//! seven base units, so results stay exact. The CAS also returns the result
//! for a few values of those symbols, which gives away their exponents.

use crate::document::{format_number, split_items, CasRequest};
use crate::eval::{constant, CompileError, Definition, Definitions};
use crate::math::{Kind, Node, Row};
use crate::parse::{number_length, parse, Ast, Op};

/// Exponents of m, kg, s, A, K, mol and cd.
type Dimension = [i8; 7];
const BASE: [&str; 7] = ["m", "kg", "s", "A", "K", "mol", "cd"];
const PRIMES: [i32; 7] = [2, 3, 5, 7, 11, 13, 17];
const NONE: Dimension = [0; 7];

const LENGTH: Dimension = [1, 0, 0, 0, 0, 0, 0];
const AREA: Dimension = [2, 0, 0, 0, 0, 0, 0];
const VOLUME: Dimension = [3, 0, 0, 0, 0, 0, 0];
const MASS: Dimension = [0, 1, 0, 0, 0, 0, 0];
const TIME: Dimension = [0, 0, 1, 0, 0, 0, 0];
const SPEED: Dimension = [1, 0, -1, 0, 0, 0, 0];
const FREQUENCY: Dimension = [0, 0, -1, 0, 0, 0, 0];
const FORCE: Dimension = [1, 1, -2, 0, 0, 0, 0];
const ENERGY: Dimension = [2, 1, -2, 0, 0, 0, 0];
const POWER: Dimension = [2, 1, -3, 0, 0, 0, 0];
const PRESSURE: Dimension = [-1, 1, -2, 0, 0, 0, 0];

/// Name, factor as exact text, dimension, and whether prefixes such as k are
/// common.
const UNITS: &[(&str, &str, Dimension, bool)] = &[
    ("m", "1", LENGTH, true),
    ("g", "1/1000", MASS, true),
    ("s", "1", TIME, true),
    ("A", "1", [0, 0, 0, 1, 0, 0, 0], true),
    ("K", "1", [0, 0, 0, 0, 1, 0, 0], true),
    ("mol", "1", [0, 0, 0, 0, 0, 1, 0], true),
    ("cd", "1", [0, 0, 0, 0, 0, 0, 1], false),
    ("Hz", "1", FREQUENCY, true),
    ("N", "1", FORCE, true),
    ("J", "1", ENERGY, true),
    ("W", "1", POWER, true),
    ("Pa", "1", PRESSURE, true),
    ("C", "1", [0, 0, 1, 1, 0, 0, 0], true),
    ("V", "1", [2, 1, -3, -1, 0, 0, 0], true),
    ("ohm", "1", [2, 1, -3, -2, 0, 0, 0], true),
    ("Ω", "1", [2, 1, -3, -2, 0, 0, 0], true),
    ("F", "1", [-2, -1, 4, 2, 0, 0, 0], true),
    ("H", "1", [2, 1, -2, -2, 0, 0, 0], true),
    ("T", "1", [0, 1, -2, -1, 0, 0, 0], true),
    ("Wb", "1", [2, 1, -2, -1, 0, 0, 0], true),
    ("eV", "801088317/5000000000000000000000000000", ENERGY, true),
    ("Wh", "3600", ENERGY, true),
    ("cal", "4184/1000", ENERGY, true),
    ("bar", "100000", PRESSURE, true),
    ("L", "1/1000", VOLUME, true),
    ("l", "1/1000", VOLUME, true),
    ("t", "1000", MASS, false),
    ("min", "60", TIME, false),
    ("h", "3600", TIME, false),
    ("d", "86400", TIME, false),
    ("week", "604800", TIME, false),
    ("yr", "31557600", TIME, false),
    ("ha", "10000", AREA, false),
    ("in", "254/10000", LENGTH, false),
    ("ft", "3048/10000", LENGTH, false),
    ("yd", "9144/10000", LENGTH, false),
    ("mi", "1609344/1000", LENGTH, false),
    ("nmi", "1852", LENGTH, false),
    ("au", "149597870700", LENGTH, false),
    ("ly", "9460730472580800", LENGTH, false),
    ("lb", "45359237/100000000", MASS, false),
    ("oz", "45359237/1600000000", MASS, false),
    ("lbf", "8896443230521/2000000000000", FORCE, false),
    ("gal", "3785411784/1000000000000", VOLUME, false),
    ("mph", "44704/100000", SPEED, false),
    ("kmh", "5/18", SPEED, false),
    ("kn", "1852/3600", SPEED, false),
    ("rpm", "1/60", FREQUENCY, false),
    ("atm", "101325", PRESSURE, false),
    ("mmHg", "133322387415/1000000000", PRESSURE, false),
    ("psi", "8896443230521/1290320000", PRESSURE, false),
    ("hp", "37284993579113511/50000000000000", POWER, false),
    ("u", "1.66053906892e-27", MASS, false),
];

const PREFIXES: &[(&str, &str)] = &[
    ("da", "10"), ("h", "100"), ("k", "1000"), ("M", "1000000"), ("G", "1000000000"), ("T", "1000000000000"),
    ("P", "1000000000000000"), ("d", "1/10"), ("c", "1/100"), ("m", "1/1000"), ("u", "1/1000000"),
    ("µ", "1/1000000"), ("μ", "1/1000000"), ("n", "1/1000000000"), ("p", "1/1000000000000"),
    ("f", "1/1000000000000000"),
];

/// Between underscores: `_c_`. Values are CODATA 2022.
const CONSTANTS: &[(&str, &str, &str, Dimension)] = &[
    ("c", "c", "299792458", SPEED),
    ("g", "g₀", "980665/100000", [1, 0, -2, 0, 0, 0, 0]),
    ("G", "G", "6.6743e-11", [3, -1, -2, 0, 0, 0, 0]),
    ("h", "h", "6.62607015e-34", [2, 1, -1, 0, 0, 0, 0]),
    ("k", "k", "1.380649e-23", [2, 1, -2, 0, -1, 0, 0]),
    ("NA", "Nₐ", "6.02214076e23", [0, 0, 0, 0, 0, -1, 0]),
    ("R", "R", "8.31446261815324", [2, 1, -2, 0, -1, -1, 0]),
    ("qe", "qₑ", "1.602176634e-19", [0, 0, 1, 1, 0, 0, 0]),
    ("me", "mₑ", "9.1093837139e-31", MASS),
    ("mp", "mₚ", "1.67262192595e-27", MASS),
    ("mn", "mₙ", "1.67492750056e-27", MASS),
    ("eps0", "ε₀", "8.8541878188e-12", [-3, -1, 4, 2, 0, 0, 0]),
    ("mu0", "μ₀", "1.25663706127e-6", [1, 1, -2, -2, 0, 0, 0]),
    ("sigma", "σ", "5.670374419e-8", [0, 1, -3, 0, -4, 0, 0]),
    ("F", "F", "96485.33212", [0, 0, 1, 1, 0, -1, 0]),
];

/// Units with a name of their own, for results.
const NAMED: &[&str] = &["N", "J", "W", "Pa", "C", "V", "ohm", "F", "H", "T", "Wb"];

const TEMPERATURES: &[&str] = &["degC", "degF", "°C", "°F"];

#[derive(Debug, Clone, PartialEq)]
struct Unit {
    factor: String,
    dimension: Dimension,
}

fn product(a: &str, b: &str) -> String {
    match (a, b) {
        ("1", x) | (x, "1") => x.into(),
        _ => format!("({a})*({b})"),
    }
}

fn find(name: &str, degrees: bool) -> Result<Unit, String> {
    // A full turn is 360 or 2π, whatever the calculator is set to.
    match name {
        "rad" => return Ok(Unit { factor: if degrees { "180/pi" } else { "1" }.into(), dimension: NONE }),
        "deg" | "°" => return Ok(Unit { factor: if degrees { "1" } else { "pi/180" }.into(), dimension: NONE }),
        "%" => return Ok(Unit { factor: "1/100".into(), dimension: NONE }),
        _ if TEMPERATURES.contains(&name) => {
            return Err(tr!("°C and °F can only be converted, as in 20_degC -> _degF. Calculate with _K"));
        }
        _ => {}
    }
    if let Some((_, factor, dimension, _)) = UNITS.iter().find(|u| u.0 == name) {
        return Ok(Unit { factor: (*factor).into(), dimension: *dimension });
    }
    for (prefix, scale) in PREFIXES {
        let rest = name.strip_prefix(prefix);
        if let Some(u) = rest.and_then(|n| UNITS.iter().find(|u| u.3 && u.0 == n)) {
            return Ok(Unit { factor: times(scale, u.1), dimension: u.2 });
        }
    }
    Err(tr!("There is no unit _{0}", name))
}

/// A unit by its name, or a formula of units such as `km/h`.
fn measure(text: &str, degrees: bool) -> Option<Unit> {
    fn of(ast: &Ast, degrees: bool) -> Option<Unit> {
        let join = |a: Unit, b: Unit, sign: i8| {
            let bottom = |f: &str| fraction(f).filter(|f| f.0 > 0).map(|(a, b)| fraction_text((b, a)));
            let factor = if sign > 0 { b.factor } else { bottom(&b.factor)? };
            let dimension = std::array::from_fn(|i| a.dimension[i] + sign * b.dimension[i]);
            Some(Unit { factor: times(&a.factor, &factor), dimension })
        };
        let nothing = || Unit { factor: "1".into(), dimension: NONE };
        match ast {
            Ast::Name(n) => find(n, degrees).ok(),
            Ast::Num(n) if *n == 1.0 => Some(nothing()),
            Ast::Bin(Op::Mul, a, b) => join(of(a, degrees)?, of(b, degrees)?, 1),
            Ast::Bin(Op::Div, a, b) => join(of(a, degrees)?, of(b, degrees)?, -1),
            Ast::Bin(Op::Pow, a, b) => {
                let (Ast::Num(n), a) = (&**b, of(a, degrees)?) else { return None };
                if n.fract() != 0.0 || !(1.0..=9.0).contains(n) {
                    return None;
                }
                (0..*n as i32).try_fold(nothing(), |all, _| join(all, a.clone(), 1))
            }
            _ => None,
        }
    }
    find(text, degrees).ok().or_else(|| of(&parse(text).ok()?, degrees))
}

fn find_constant(name: &str) -> Result<Unit, String> {
    let c = CONSTANTS.iter().find(|c| c.0 == name).ok_or(tr!("There is no constant _{0}_", name))?;
    Ok(Unit { factor: c.2.into(), dimension: c.3 })
}

impl Unit {
    /// For the CAS.
    fn text(&self) -> String {
        let mut text = if self.factor == "1" { String::new() } else { format!("({})", self.factor) };
        for (base, power) in BASE.iter().zip(self.dimension) {
            if power != 0 {
                let star = if text.is_empty() { "" } else { "*" };
                text += &match power {
                    1 => format!("{star}si_{base}"),
                    _ => format!("{star}si_{base}^({power})"),
                };
            }
        }
        if text.is_empty() { "(1)".into() } else { format!("({text})") }
    }
}

// --- Exact arithmetic for conversions ---

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs().max(1) } else { gcd(b, a % b) }
}

/// `-3`, `25/6` or `1.5` as a fraction, if it is small enough.
fn fraction(text: &str) -> Option<(i128, i128)> {
    let text = text.trim();
    let (top, bottom) = text.split_once('/').unwrap_or((text, "1"));
    let bottom: i128 = bottom.parse().ok().filter(|b| *b > 0)?;
    let (whole, decimals) = top.split_once('.').unwrap_or((top, ""));
    if decimals.len() > 15 || !decimals.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits: i128 = format!("{whole}{decimals}").parse().ok()?;
    let scale = 10i128.checked_pow(decimals.len() as u32)?.checked_mul(bottom)?;
    let g = gcd(digits, scale);
    Some((digits / g, scale / g))
}

fn fraction_text((a, b): (i128, i128)) -> String {
    if b == 1 { a.to_string() } else { format!("{a}/{b}") }
}

fn times(a: &str, b: &str) -> String {
    let exact = || {
        let ((a, b), (c, d)) = (fraction(a)?, fraction(b)?);
        let (g, h) = (gcd(a, d), gcd(c, b));
        Some(fraction_text(((a / g).checked_mul(c / h)?, (b / h).checked_mul(d / g)?)))
    };
    exact().unwrap_or_else(|| product(a, b))
}

/// `value / factor`, exactly for fractions, and rounded for decimals.
fn divided(value: &str, factor: &str) -> Option<String> {
    if let Ok(v) = value.parse::<f64>() {
        if value.contains(['.', 'e']) {
            return Some(format_number(v / number(factor)?, 12));
        }
    }
    let (a, b) = fraction(factor)?;
    fraction(value)?;
    let turned = if a < 0 { return None } else { fraction_text((b, a)) };
    Some(times(value, &turned)).filter(|t| !t.contains('('))
}

fn number(text: &str) -> Option<f64> {
    constant(&parse(text).ok()?, &Definitions::new()).ok().filter(|v| v.is_finite())
}

// --- What goes to the CAS ---

fn name_length(text: &str) -> usize {
    text.find(|c: char| !(c.is_alphanumeric() || matches!(c, '°' | '%'))).unwrap_or(text.len())
}

/// The place after the bracket that closes the one at the start.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(i + 1);
        }
    }
    None
}

#[derive(Default)]
struct Translated {
    text: String,
    /// The units somebody typed, for the result.
    typed: Vec<String>,
}

/// Reads the unit at the start of `text`, which follows an underscore.
fn unit(text: &str, degrees: bool, typed: &mut Vec<String>) -> Result<(String, usize), String> {
    if text.starts_with('(') {
        let end = closing(text).ok_or_else(|| tr!("missing ')' after a unit"))?;
        let mut out = String::new();
        let mut rest = &text[..end];
        while let Some(c) = rest.chars().next() {
            let length = if c.is_alphabetic() || matches!(c, '°' | '%') {
                let length = name_length(rest);
                out += &find(&rest[..length], degrees)?.text();
                length
            } else {
                out.push(c);
                c.len_utf8()
            };
            rest = &rest[length..];
        }
        let name = text[1..end - 1].to_string();
        if !typed.contains(&name) {
            typed.push(name);
        }
        return Ok((out, end));
    }
    let length = name_length(text);
    let name = &text[..length];
    if name.is_empty() {
        return Err(tr!("A unit is missing after _"));
    }
    if text[length..].starts_with('_') {
        return Ok((find_constant(name)?.text(), length + 1));
    }
    let found = find(name, degrees)?;
    if !typed.iter().any(|t| t == name) {
        typed.push(name.into());
    }
    Ok((found.text(), length))
}

/// Replaces units; `None` if there are none.
fn translate(text: &str, degrees: bool) -> Result<Option<Translated>, String> {
    let mut t = Translated::default();
    let mut found = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let length = if c == '"' {
            rest[1..].find('"').map_or(rest.len(), |i| i + 2)
        } else if c.is_ascii_digit() || c == '.' {
            let length = number_length(rest).max(1);
            if let Some(after) = rest[length..].strip_prefix('_') {
                // `1/5_m^2` is 1/(5*m^2).
                let (unit, size) = unit(after, degrees, &mut t.typed)?;
                let power = power_length(&after[size..]);
                t.text += &format!("({}*{unit}{})", &rest[..length], &after[size..size + power]);
                found = true;
                rest = &after[size + power..];
                continue;
            }
            length
        } else if c == '_' {
            let (unit, size) = unit(&rest[1..], degrees, &mut t.typed)?;
            if t.text.trim_end().ends_with(')') {
                t.text.push('*');
            }
            t.text += &unit;
            found = true;
            rest = &rest[1 + size..];
            continue;
        } else if c.is_alphabetic() {
            rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len())
        } else {
            c.len_utf8()
        };
        t.text += &rest[..length];
        rest = &rest[length..];
    }
    Ok(found.then_some(t))
}

fn power_length(text: &str) -> usize {
    let Some(power) = text.strip_prefix('^') else { return 0 };
    if power.starts_with('(') {
        return closing(power).map_or(0, |n| n + 1);
    }
    let sign = usize::from(power.starts_with('-'));
    let digits = power[sign..].find(|c: char| !c.is_ascii_digit()).unwrap_or(power.len() - sign);
    if digits == 0 { 0 } else { 1 + sign + digits }
}

pub fn has_units(text: &str) -> bool {
    !matches!(translate(text, false), Ok(None))
}

/// Splits `5_km -> _mi`, or `convert(5_km,_mi)`.
fn target(text: &str) -> (&str, Option<&str>) {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix("convert(").and_then(|t| t.strip_suffix(')')) {
        if let &[value, unit] = split_items(inner).as_slice() {
            if unit.trim().starts_with('_') {
                return (value.trim(), Some(unit.trim()));
            }
        }
    }
    match text.rfind("->") {
        Some(i) if text[i + 2..].trim_start().trim_start_matches('(').starts_with('_') => {
            (text[..i].trim(), Some(text[i + 2..].trim()))
        }
        _ => (text, None),
    }
}

const MARK: &str = "\"si_units\"";

/// `20_degC` and `_degF`: the formula, which is all that scales with their own
/// zero allow.
fn temperature(value: &str, to: &str, degrees: bool) -> Option<Result<String, String>> {
    let kind = |t: &str| match t {
        "degC" | "°C" => Some("C"),
        "degF" | "°F" => Some("F"),
        "K" => Some("K"),
        _ => None,
    };
    let to = kind(to.strip_prefix('_')?)?;
    let (number, from) = value.rsplit_once('_')?;
    let from = kind(from)?;
    if from == "K" && to == "K" {
        return None;
    }
    let number = number.trim_end().trim_end_matches('*');
    if translate(number, degrees).is_ok_and(|t| t.is_some()) || number.is_empty() {
        return Some(Err(tr!("Convert one temperature at a time, such as 20_degC -> _degF")));
    }
    let kelvin = match from {
        "C" => format!("(({number})+27315/100)"),
        "F" => format!("((({number})+45967/100)*5/9)"),
        _ => format!("({number})"),
    };
    Some(Ok(match to {
        "C" => format!("{kelvin}-27315/100"),
        "F" => format!("{kelvin}*9/5-45967/100"),
        _ => kelvin,
    }))
}

/// Prepares a calculation. Without units, nothing changes.
pub fn request(setup: Vec<String>, text: &str, degrees: bool) -> Result<CasRequest, String> {
    let (value, to) = target(text);
    if let Some(formula) = to.and_then(|to| temperature(value, to, degrees)) {
        return Ok(CasRequest { setup, input: format!("[{MARK},{}]", formula?) });
    }
    let mut found = to.is_some();
    let mut translated = Vec::with_capacity(setup.len());
    for line in setup {
        let new = translate(&line, degrees)?;
        found |= new.is_some();
        translated.push(new.map_or(line, |t| t.text));
    }
    let main = translate(value, degrees)?;
    found |= main.is_some();
    if !found {
        return Ok(CasRequest { setup: translated, input: text.into() });
    }
    let mut formula = main.map_or(value.to_string(), |t| t.text);
    if let Some(to) = to {
        let to = translate(to, degrees)?.map(|t| t.text).unwrap_or_default();
        formula = format!("({formula})/({to})");
    }
    let with = |values: [i32; 7]| {
        let all: Vec<String> = BASE.iter().zip(values).map(|(b, v)| format!("si_{b}={v}")).collect();
        format!("subst(si_r,[{}])", all.join(","))
    };
    let mut parts = vec![MARK.to_string(), "si_r".into(), with([1; 7])];
    for i in 0..7 {
        let mut values = [1; 7];
        values[i] = 2;
        parts.push(with(values));
    }
    parts.push(with(PRIMES));
    translated.push(format!("si_r:=({formula})"));
    Ok(CasRequest { setup: translated, input: format!("[{}]", parts.join(",")) })
}

/// For a function's formula, which has no result yet.
pub fn plain(text: &str, degrees: bool) -> Result<String, String> {
    Ok(translate(text, degrees)?.map_or(text.into(), |t| t.text))
}

// --- What comes back ---

/// The value of a result with any other names set to something.
fn value_of(text: &str) -> Option<f64> {
    let ast = parse(text).ok()?;
    let mut known = Definitions::new();
    if let Err(CompileError::Undefined(names)) = crate::eval::compile(text, &known) {
        for (i, name) in names.into_iter().enumerate() {
            let body = format!("{}", 1.234_567 + 0.345_678 * i as f64);
            known.insert(name, Definition { params: Vec::new(), body, approx: None });
        }
    }
    known.insert("x".into(), Definition { params: Vec::new(), body: "1.876543".into(), approx: None });
    constant(&ast, &known).ok().filter(|v| v.is_finite() && *v != 0.0)
}

const MIXED: &str = crate::words::word("The units don't go together");

/// Exponents of the base units, found by comparing results.
fn dimension(one: &str, twos: &[&str], primes: &str) -> Result<[f64; 7], String> {
    let base = value_of(one).ok_or_else(|| tr!("The unit of the result isn't clear"))?;
    let mut all = [0.0; 7];
    let mut expected = 1.0;
    for i in 0..7 {
        let ratio = value_of(twos[i]).ok_or_else(|| tr!(MIXED))? / base;
        let power = (12.0 * ratio.log2()).round() / 12.0;
        if !((ratio.log2() - power).abs() < 1e-9) {
            return Err(tr!(MIXED));
        }
        all[i] = power;
        expected *= f64::from(PRIMES[i]).powf(power);
    }
    let ratio = value_of(primes).ok_or_else(|| tr!(MIXED))? / base;
    if (ratio / expected - 1.0).abs() < 1e-8 { Ok(all) } else { Err(tr!(MIXED)) }
}

/// `m/s^2`, or `None` for a plain number.
fn base_text(powers: &[f64; 7]) -> Option<String> {
    let part = |sign: f64| {
        let order = [1, 0, 2, 3, 4, 5, 6];
        let all: Vec<String> = order
            .into_iter()
            .filter(|i| powers[*i] * sign > 0.0)
            .map(|i| match powers[i] * sign {
                1.0 => BASE[i].into(),
                p if p.fract() == 0.0 => format!("{}^{p}", BASE[i]),
                p => format!("{}^({}/12)", BASE[i], 12.0 * p),
            })
            .collect();
        all
    };
    let (top, bottom) = (part(1.0), part(-1.0));
    Some(match (top.len(), bottom.len()) {
        (0, 0) => return None,
        (_, 0) => top.join("*"),
        (0, 1) => format!("1/{}", bottom[0]),
        (0, _) => format!("1/({})", bottom.join("*")),
        (_, 1) => format!("{}/{}", top.join("*"), bottom[0]),
        _ => format!("{}/({})", top.join("*"), bottom.join("*")),
    })
}

/// Joins a value and a unit so that both can be typed again.
fn with_unit(value: &str, unit: &str) -> String {
    let single = unit.chars().all(|c| c.is_alphanumeric() || matches!(c, '°' | '%'));
    let unit = if single { format!("_{unit}") } else { format!("_({unit})") };
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return format!("{value}{unit}");
    }
    let mut depth = 0;
    let sum = value.char_indices().any(|(i, c)| {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '+' | '-' if depth == 0 && i > 0 => return !value[..i].ends_with(['e', '*', '/', '^', '(']),
            '=' | '<' | '>' if depth == 0 => return true,
            _ => {}
        }
        false
    });
    if sum { format!("({value})*{unit}") } else { format!("{value}*{unit}") }
}

/// Exact and approximate text of one number with its unit.
fn one(parts: &[&str], typed: &[String], to: Option<&str>, degrees: bool) -> Result<(String, Option<String>), String> {
    let raw = parts[0];
    let value = parts[1].trim();
    let mut unit = to.map(tidy_target);
    let mut value = value.to_string();
    if matches!(value.as_str(), "true" | "false") {
        return Ok((value, None));
    }
    if !(raw.contains("si_") || to.is_some()) {
        return Ok((raw.into(), approximation(raw)));
    }
    let zero = parse(&value).ok().and_then(|a| constant(&a, &Definitions::new()).ok()) == Some(0.0);
    if !zero {
        let powers = dimension(&value, &parts[2..9], parts[9])?;
        match (base_text(&powers), &unit) {
            (Some(left), Some(unit)) => return Err(tr!("{0} doesn't fit here: {1} is left over", unit, left)),
            (None, _) => {}
            (Some(base), None) => {
                let exact: Dimension = std::array::from_fn(|i| powers[i] as i8);
                let whole = powers.iter().all(|p| p.fract() == 0.0);
                let fits = |n: &str| measure(n, degrees).filter(|u| whole && u.dimension == exact);
                let same: Vec<&String> = typed.iter().filter(|n| fits(n).is_some()).collect();
                // The only unit of this kind that somebody used is a good one.
                let own = match same[..] {
                    [name] => divided(&value, &fits(name).expect("filtered").factor).map(|v| (v, name.clone())),
                    _ => None,
                };
                let (v, name) = own.unwrap_or_else(|| {
                    let named = NAMED.iter().find(|n| fits(n).is_some());
                    (value.clone(), named.map_or(base, |n| n.to_string()))
                });
                value = v;
                unit = Some(name);
            }
        }
    }
    // Definitions such as that of the pound give endless fractions.
    if value.len() > 15 && fraction(&value).is_some() {
        value = approximation(&value).unwrap_or(value);
    }
    let Some(unit) = unit else { return Ok((value.clone(), approximation(&value))) };
    let approx = approximation(&value).map(|a| with_unit(&a, &unit));
    Ok((with_unit(&value, &unit), approx))
}

fn approximation(value: &str) -> Option<String> {
    if value.parse::<f64>().is_ok() {
        return None;
    }
    number(value).map(|v| format_number(v, 12))
}

/// `_km/_h` or `_(km/h)` as `km/h`.
fn tidy_target(to: &str) -> String {
    let text = to.replace(['_', ' '], "");
    match closing(&text) {
        Some(end) if text.starts_with('(') && end == text.len() => text[1..end - 1].into(),
        _ => text,
    }
}

/// Reads the answer to [`request`]; `None` if it had no units.
pub fn read(text: &str, exact: &str, degrees: bool) -> Option<Result<(String, Option<String>), String>> {
    let items = exact.trim().strip_prefix('[')?.strip_suffix(']')?;
    let parts = split_items(items);
    if parts[0].trim() != MARK {
        return None;
    }
    let (value, to) = target(text);
    if parts.len() == 2 {
        let unit = tidy_target(to.unwrap_or_default());
        let approx = approximation(parts[1]).map(|a| with_unit(&a, &unit));
        return Some(Ok((with_unit(parts[1], &unit), approx)));
    }
    if parts.len() != 11 {
        return Some(Err(tr!("The unit of the result isn't clear")));
    }
    let typed = translate(value, degrees).ok().flatten().map(|t| t.typed).unwrap_or_default();
    let parts = &parts[1..];
    let lists: Option<Vec<Vec<&str>>> = parts
        .iter()
        .map(|p| p.trim().trim_start_matches("list").strip_prefix('[')?.strip_suffix(']').map(split_items))
        .collect();
    let Some(lists) = lists else { return Some(one(parts, &typed, to, degrees)) };
    let count = lists[0].len();
    if lists.iter().any(|l| l.len() != count) {
        return Some(Err(tr!("The unit of the result isn't clear")));
    }
    if count == 1 && lists[0][0].is_empty() {
        return Some(Ok(("[]".into(), None)));
    }
    let all: Result<Vec<_>, String> = (0..count)
        .map(|i| one(&lists.iter().map(|l| l[i]).collect::<Vec<_>>(), &typed, to, degrees))
        .collect();
    Some(all.map(|all| {
        let list = |items: Vec<String>| format!("[{}]", items.join(","));
        let approx = all.iter().any(|a| a.1.is_some());
        let rough = all.iter().map(|a| a.1.clone().unwrap_or(a.0.clone())).collect();
        (list(all.iter().map(|a| a.0.clone()).collect()), approx.then(|| list(rough)))
    }))
}

// --- How it looks ---

/// Removes the underscores for reading: `20 km/h` instead of `20_(km/h)`.
/// What people edit keeps them.
pub fn tidy(row: Row) -> Row {
    let mut out: Row = Vec::new();
    let mut i = 0;
    let char_at = |row: &Row, i: usize| match row.get(i) {
        Some(Node::Char(c)) => Some(*c),
        _ => None,
    };
    let is_name = |c: char| c.is_alphanumeric() || matches!(c, '°' | '%');
    while i < row.len() {
        let after_word = matches!(out.last(), Some(Node::Char(c)) if c.is_alphabetic() || *c == '_');
        if char_at(&row, i) != Some('_') || after_word {
            out.push(match &row[i] {
                Node::Box(kind, slots) => Node::Box(*kind, slots.iter().cloned().map(tidy).collect()),
                c => c.clone(),
            });
            i += 1;
            continue;
        }
        let mut name = String::new();
        let mut j = i + 1;
        while let Some(c) = char_at(&row, j).filter(|c| is_name(*c)) {
            name.push(c);
            j += 1;
        }
        let constant = CONSTANTS.iter().find(|c| c.0 == name).filter(|_| char_at(&row, j) == Some('_'));
        if let Some(c) = constant {
            out.extend(c.1.chars().map(Node::Char));
            i = j + 1;
            continue;
        }
        let unit = match (&name[..], row.get(j)) {
            ("", Some(Node::Box(Kind::Paren, slots))) => {
                j += 1;
                flat(&slots[0])
            }
            ("", _) => {
                out.push(Node::Char('_'));
                i += 1;
                continue;
            }
            _ => upright(&name),
        };
        if matches!(out.last(), Some(Node::Char('·'))) {
            out.pop();
        }
        let first = matches!(out.last(), None | Some(Node::Char('→' | '/' | '=' | '(' | ',')));
        if !first {
            out.push(Node::Char(' '));
        }
        out.extend(unit);
        i = j;
    }
    out
}

/// In front of a unit's name: the app draws the word upright, not as a variable.
const UPRIGHT: char = '\u{2060}';

fn upright(name: &str) -> Row {
    std::iter::once(UPRIGHT).chain(shown(name).chars()).map(Node::Char).collect()
}

fn shown(name: &str) -> String {
    match name {
        "degC" => "°C".into(),
        "degF" => "°F".into(),
        "deg" => "°".into(),
        "ohm" => "Ω".into(),
        "kmh" => "km/h".into(),
        _ => match name.strip_prefix('u') {
            Some(rest) if UNITS.iter().any(|u| u.3 && u.0 == rest) => format!("µ{rest}"),
            _ => name.replace("ohm", "Ω"),
        },
    }
}

/// `m/s` on one line.
fn flat(row: &Row) -> Row {
    let mut out: Row = Vec::new();
    let mut name = String::new();
    let flush = |name: &mut String, out: &mut Row| {
        if !name.is_empty() {
            out.extend(upright(&std::mem::take(name)));
        }
    };
    for node in row {
        match node {
            Node::Char(c) if c.is_alphanumeric() => name.push(*c),
            node => {
                flush(&mut name, &mut out);
                match node {
                    Node::Box(Kind::Frac, slots) => {
                        out.extend(flat(&slots[0]));
                        out.push(Node::Char('/'));
                        let bottom = flat(&slots[1]);
                        if bottom.contains(&Node::Char('·')) {
                            out.push(Node::Box(Kind::Paren, vec![bottom]));
                        } else {
                            out.extend(bottom);
                        }
                    }
                    node => out.push(node.clone()),
                }
            }
        }
    }
    flush(&mut name, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_known_once() {
        for (i, u) in UNITS.iter().enumerate() {
            assert!(UNITS[i + 1..].iter().all(|v| v.0 != u.0), "{}", u.0);
            assert!(number(u.1).is_some_and(|v| v > 0.0), "{}", u.0);
        }
        let factor = |n: &str| number(&find(n, false).unwrap().factor).unwrap();
        for (name, value) in [
            ("km", 1e3), ("kg", 1.0), ("mm", 1e-3), ("min", 60.0), ("MW", 1e6), ("nm", 1e-9), ("µm", 1e-6), ("dam", 10.0),
            ("eV", 1.602176634e-19), ("hp", 745.6998715822702), ("psi", 6894.757293168361), ("kWh", 3.6e6),
            ("mol", 1.0), ("cd", 1.0), ("Pa", 1.0), ("hPa", 100.0), ("mL", 1e-6), ("lbf", 4.4482216152605), ("deg", 0.017453292519943295),
        ] {
            assert!((factor(name) / value - 1.0).abs() < 1e-14, "{name}: {}", factor(name));
        }
        assert!(find("xyz", false).is_err());
        assert!(find("kmin", false).is_err());
    }

    #[test]
    fn text_becomes_factors() {
        let t = |s: &str| translate(s, false).unwrap().map(|t| t.text);
        assert_eq!(t("a_b+x"), None);
        assert_eq!(t("5*x"), None);
        assert_eq!(t("5_m").unwrap(), "(5*(si_m))");
        assert_eq!(t("1/5_m^2").unwrap(), "1/(5*(si_m)^2)");
        assert_eq!(t("(a+1)_km").unwrap(), "(a+1)*((1000)*si_m)");
        assert_eq!(t("20_(km/h)").unwrap(), "(20*(((1000)*si_m)/((3600)*si_s)))");
        assert_eq!(t("_c_").unwrap(), "((299792458)*si_m*si_s^(-1))");
        assert!(translate("5_foo", false).is_err());
        assert_eq!(target("5_km -> _mi"), ("5_km", Some("_mi")));
        assert_eq!(target("x->x^2"), ("x->x^2", None));
        assert_eq!(target("convert(5_km,_mi)"), ("5_km", Some("_mi")));
    }

    #[test]
    fn results_look_like_in_books() {
        let look = |text: &str| -> String {
            tidy(crate::pretty::pretty(text))
                .iter()
                .map(|n| match n {
                    Node::Char(UPRIGHT) => '|',
                    Node::Char(c) => *c,
                    Node::Box(..) => '#',
                })
                .collect()
        };
        assert_eq!(look("20_(km/h)"), "20 |km/|h");
        assert_eq!(look("25/6*_m"), "# |m");
        assert_eq!(look("5_ohm"), "5 |Ω");
        assert_eq!(look("70_kg*_g_"), "70 |kg·g₀");
        assert_eq!(look("x_1+a"), "x_1+a");
    }

    #[test]
    fn exact_arithmetic() {
        assert_eq!(times("1/1000", "1000"), "1");
        assert_eq!(divided("25/6", "5/18").unwrap(), "15");
        assert_eq!(divided("0.5", "1/1000").unwrap(), "500");
        assert_eq!(divided("√2", "1000"), None);
        assert_eq!(with_unit("-5", "m"), "-5_m");
        assert_eq!(with_unit("1+√2", "m/s"), "(1+√2)*_(m/s)");
        assert_eq!(with_unit("1.6e-19", "J"), "1.6e-19*_J");
    }
}
