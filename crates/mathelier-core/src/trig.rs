//! Equations such as `2sin(3x)+1=0`, step by step, with all solutions. The CAS
//! checks that they are solutions, and here it is checked that its own are
//! among them. See [`crate::steps`].

use crate::document::{format_number, split_items};
use crate::eval::{constant, is_reserved, Definitions};
use crate::parse::{names, parse, Ast, Op};
use crate::steps::{known, sides, without_values_of, Answer, Rat, Step, Worked, ONE, ZERO};
use crate::systems::Linear;
use cas_core::DEGREES;
use std::f64::consts::PI;

/// Names that nobody types.
const RATIO: &str = "trig_u";
const SURD: &str = "trig_s";

/// `value` or `value·√root`.
#[derive(Clone, Copy, PartialEq)]
struct Ratio {
    value: Rat,
    root: i128,
}

impl Ratio {
    fn number(self) -> f64 {
        self.value.value() * (self.root as f64).sqrt()
    }

    fn text(self) -> String {
        if self.root == 1 {
            return self.value.text(false);
        }
        let Rat { n, d } = self.value;
        let sign = if n < 0 { "-" } else { "" };
        let size = if n.abs() == 1 { String::new() } else { format!("{}*", n.abs()) };
        let under = if d == 1 { String::new() } else { format!("/{d}") };
        format!("{sign}{size}sqrt({}){under}", self.root)
    }
}

/// `sign·base + turns·π`, where `base` is something like `asin(1/3)`.
#[derive(Clone, Copy)]
struct Angle {
    base: i128,
    half_turns: Rat,
}

struct Writer<'a> {
    base: &'a str,
    degrees: bool,
}

impl Writer<'_> {
    fn half_turns(&self, t: Rat) -> Option<String> {
        if self.degrees {
            return Some(t.mul(Rat::whole(180))?.text(false));
        }
        Some(match (t.n, t.d) {
            (0, _) => "0".into(),
            (1, 1) => "pi".into(),
            (-1, 1) => "-pi".into(),
            (1, d) => format!("pi/{d}"),
            (-1, d) => format!("-pi/{d}"),
            (n, 1) => format!("{n}*pi"),
            (n, d) => format!("{n}*pi/{d}"),
        })
    }

    /// `asin(1/3)/2+pi/4+pi*k`
    fn text(&self, a: Angle, over: Rat, period: Option<(Rat, &str)>) -> Option<String> {
        let mut out = String::new();
        let mut add = |t: String| {
            if !out.is_empty() && !t.starts_with('-') {
                out.push('+');
            }
            out.push_str(&t);
        };
        if a.base != 0 {
            let factor = Rat::whole(a.base).div(over)?;
            let sign = if factor.n < 0 { "-" } else { "" };
            let size = if factor.n.abs() == 1 { String::new() } else { format!("{}*", factor.n.abs()) };
            let under = if factor.d == 1 { String::new() } else { format!("/{}", factor.d) };
            add(format!("{sign}{size}{}{under}", self.base));
        }
        let turns = a.half_turns.div(over)?;
        if turns != ZERO || a.base == 0 && period.is_none() {
            add(self.half_turns(turns)?);
        }
        if let Some((period, k)) = period {
            // k takes any sign, so the period doesn't need one.
            let p = self.half_turns(period.div(over)?.abs())?;
            add(if p == "1" { k.into() } else { format!("{p}*{k}") });
        }
        Some(out)
    }
}

/// Puts `RATIO` in the place of the sine and `SURD` in the place of a root.
struct Taken {
    found: Option<(String, Ast)>,
    root: Option<i128>,
}

impl Taken {
    fn replace(&mut self, ast: &Ast, x: &str) -> Option<Ast> {
        Some(match ast {
            Ast::Call(name, args) if ["sin", "cos", "tan"].contains(&name.as_str()) && args.len() == 1 => {
                let new = (name.clone(), args[0].clone());
                if self.found.get_or_insert(new.clone()) != &new {
                    return None;
                }
                Ast::Name(RATIO.into())
            }
            Ast::Call(name, args) if name == "sqrt" => match args[..] {
                [Ast::Num(v)] if v.fract() == 0.0 && (2.0..=1000.0).contains(&v) => {
                    let n = v as i128;
                    // Tidy ones only; √4 and √8 are something else.
                    if (2..40).any(|p| n % (p * p) == 0) || *self.root.get_or_insert(n) != n {
                        return None;
                    }
                    Ast::Name(SURD.into())
                }
                _ => return None,
            },
            Ast::Name(n) if n == x || n == RATIO || n == SURD => return None,
            Ast::Num(_) | Ast::Name(_) => ast.clone(),
            Ast::Neg(a) => Ast::Neg(Box::new(self.replace(a, x)?)),
            Ast::Bin(op @ (Op::Add | Op::Sub | Op::Mul | Op::Div), a, b) => {
                Ast::Bin(*op, Box::new(self.replace(a, x)?), Box::new(self.replace(b, x)?))
            }
            _ => return None,
        })
    }
}

/// `√3/3` as `sqrt(3)/3`
fn with_roots(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('√') {
        out += before;
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        out += "sqrt";
        rest = &after[digits..];
        if digits > 0 {
            out += &format!("({})", &after[..digits]);
        }
    }
    out + rest
}

/// The angle in half turns for the sizes that everybody learns.
fn learnt(tangent: bool, size: Ratio) -> Option<Rat> {
    let table: &[(i128, i128, i128, i128, i128)] = if tangent {
        &[(0, 1, 1, 0, 1), (1, 3, 3, 1, 6), (1, 1, 1, 1, 4), (1, 1, 3, 1, 3)]
    } else {
        &[(0, 1, 1, 0, 1), (1, 2, 1, 1, 6), (1, 2, 2, 1, 4), (1, 2, 3, 1, 3), (1, 1, 1, 1, 2)]
    };
    table.iter().find(|(n, d, root, ..)| size.value == Rat { n: *n, d: *d } && size.root == *root).and_then(|(.., n, d)| Rat::new(*n, *d))
}

pub fn trigonometric(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let inner = input.trim().strip_prefix("solve(")?.strip_suffix(')')?;
    let (equation, x) = match split_items(inner)[..] {
        [e] => (e.trim(), "x"),
        [e, x] => (e.trim(), x.trim()),
        _ => return None,
    };
    if equation.contains('.') || is_reserved(x) || names(x) != [x] {
        return None;
    }
    let known = known(setup);
    if !without_values_of(x, &known) {
        return None;
    }
    let degrees = setup.iter().any(|s| s == DEGREES);
    let (l, r) = sides(equation)?;
    let mut taken = Taken { found: None, root: None };
    let (left, right) = (taken.replace(&parse(l).ok()?, x)?, taken.replace(&parse(r).ok()?, x)?);
    let (name, inside) = taken.found?;

    let alone_already = Linear::read(&right, &[], &known).is_some_and(|(_, v)| v.text(false) == r);
    let ready = left == Ast::Name(RATIO.into()) && alone_already;
    // a·sin(…) + b·√n = c
    let whole = Ast::Bin(Op::Sub, Box::new(left), Box::new(right));
    let (a, c) = Linear::read(&whole, &[RATIO, SURD], &known)?;
    if a[0] == ZERO {
        return None;
    }
    let ratio = match (a[1], c) {
        (ZERO, c) => Ratio { value: c.neg().div(a[0])?, root: 1 },
        (b, ZERO) => Ratio { value: b.neg().div(a[0])?, root: taken.root? },
        _ => return None,
    };
    // k·x + m·π, or k·x + m in degrees
    let (inner_k, rest) = Linear::read(&inside, &[x, "pi"], &known)?;
    let (k, shift) = match (degrees, inner_k[1], rest) {
        (false, m, ZERO) => (inner_k[0], m),
        (true, ZERO, m) => (inner_k[0], m.div(Rat::whole(180))?),
        _ => return None,
    };
    if k == ZERO {
        return None;
    }

    let mut steps: Vec<Step> = Vec::new();
    let mut checks: Vec<String> = Vec::new();
    let tangent = name == "tan";
    let argument = {
        let text = Writer { base: "", degrees }.text(Angle { base: 0, half_turns: shift }, ONE, None)?;
        let front = match k {
            ONE => x.to_string(),
            k if k == Rat::whole(-1) => format!("-{x}"),
            k if k.d == 1 => format!("{}*{x}", k.n),
            k => format!("({})*{x}", k.text(false)),
        };
        match shift.n {
            0 => front,
            n if n < 0 => format!("{front}{text}"),
            _ => format!("{front}+{text}"),
        }
    };
    let call = format!("{name}({argument})");
    let alone = format!("{call}={}", ratio.text());
    checks.push(format!("({l})-({r})-({})*({call}-({}))", a[0].text(false), ratio.text()));
    if !ready {
        steps.push(Step { text: tr!("Get {0} alone on one side", format!("{name}(…)")), lines: vec![alone] });
    }
    let shown = input.trim().to_string();
    if !tangent && ratio.number().abs() > 1.0 {
        let text = if name == "sin" { tr!("A sine is never larger than 1 or smaller than −1") } else { tr!("A cosine is never larger than 1 or smaller than −1") };
        steps.push(Step { text, lines: Vec::new() });
        return (exact == "[]").then(|| Worked::formula(shown, tr!("There is no real solution"), steps, Vec::new(), checks));
    }

    // One or two angles, in half turns or from the inverse function.
    let base = format!("a{name}({})", ratio.text());
    let size = Ratio { value: ratio.value.abs(), ..ratio };
    let first = match learnt(tangent, size) {
        Some(t) => {
            let t = if ratio.value.n < 0 { t.neg() } else { t };
            // The cosine is the sine of the complement.
            Angle { base: 0, half_turns: if name == "cos" { Rat::new(1, 2)?.add(t.neg())? } else { t } }
        }
        None => Angle { base: 1, half_turns: ZERO },
    };
    let write = Writer { base: &base, degrees };
    let turn = if tangent { ONE } else { Rat::whole(2) };
    let mirror = match name.as_str() {
        "sin" => Some(Angle { base: -first.base, half_turns: ONE.add(first.half_turns.neg())? }),
        "cos" => Some(Angle { base: -first.base, half_turns: first.half_turns.neg() }),
        _ => None,
    };
    let once = first.base == 0 && ratio.root == 1 && size.value == ONE;
    let angles: Vec<Angle> = [Some(first), mirror.filter(|_| !once)].into_iter().flatten().collect();
    let number = if first.base == 0 { None } else { Some(()) };
    let text = match (name.as_str(), once) {
        ("tan", _) => tr!("One angle with this tangent"),
        (_, true) => tr!("In one turn, there is one angle"),
        ("sin", _) => tr!("In one turn, there are two angles: α and {0} − α have the same sine", if degrees { "180°" } else { "π" }),
        _ => tr!("In one turn, there are two angles: α and −α have the same cosine"),
    };
    let line = |a: &Angle, period: Option<(Rat, &str)>| Some(format!("{argument}={}", write.text(*a, ONE, period)?));
    steps.push(Step { text, lines: angles.iter().map(|a| line(a, None)).collect::<Option<_>>()? });

    let letter = ["k", "n", "m"].into_iter().find(|n| *n != x && !names(equation).iter().any(|u| u == n))?;
    let again = if tangent {
        tr!("The tangent repeats after half a turn, so add {0} as often as you like; {1} is any whole number", if degrees { "180°" } else { "π" }, letter)
    } else {
        tr!("After a full turn everything repeats, so add {0} as often as you like; {1} is any whole number", if degrees { "360°" } else { "2π" }, letter)
    };
    steps.push(Step { text: again, lines: angles.iter().map(|a| line(a, Some((turn, letter)))).collect::<Option<_>>()? });

    let shifted: Vec<Angle> =
        angles.iter().map(|a| Some(Angle { half_turns: a.half_turns.add(shift.neg())?, ..*a })).collect::<Option<_>>()?;
    let solved: Vec<String> = shifted.iter().map(|a| write.text(*a, k, Some((turn, letter)))).collect::<Option<_>>()?;
    if argument != x {
        steps.push(Step { text: tr!("Solve for {0}", x), lines: solved.iter().map(|s| format!("{x}={s}")).collect() });
    }
    // They solve what was typed, for a few of the whole numbers.
    for s in &solved {
        for value in ["0", "1", "(-2)"] {
            checks.push(format!("subst(({l})-({r}),{x}=subst({s},{letter}={value}))"));
        }
    }

    // And the solutions that the CAS found are among them.
    let mut definitions = Definitions::new();
    definitions.degrees = degrees;
    let value = |t: &str| constant(&parse(t).ok()?, &definitions).ok().filter(|v| v.is_finite());
    let half = if degrees { 180.0 } else { PI };
    let period = turn.value() * half / k.value().abs();
    let starts: Vec<f64> = shifted.iter().map(|a| value(&write.text(*a, k, None)?)).collect::<Option<_>>()?;
    let items = exact.trim().strip_prefix('[')?.strip_suffix(']')?;
    let theirs: Vec<f64> = split_items(items).into_iter().map(|t| value(&with_roots(t))).collect::<Option<_>>()?;
    let ours = |v: &f64| starts.iter().any(|s| { let turns = (v - s) / period; (turns - turns.round()).abs() < 1e-7 });
    if theirs.is_empty() || !theirs.iter().all(ours) {
        return None;
    }
    let answers = solved
        .iter()
        .zip(&starts)
        .map(|(s, at)| Answer {
            exact: format!("{x}={s}"),
            approx: number.map(|()| format!("{}+{}*{letter}", format_number(*at, 7), format_number(period, 7))),
        })
        .collect();
    Some(Worked::formula(shown, tr!("All solutions, for every whole number {0}", letter), steps, answers, checks))
}
