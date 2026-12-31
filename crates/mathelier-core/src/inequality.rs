//! Linear and quadratic inequalities, step by step. The CAS checks every line,
//! see [`crate::steps`].

use crate::document::split_items;
use crate::eval::is_reserved;
use crate::parse::{names, parse};
use crate::steps::{known, names_of, without_values_of, Answer, Found, Poly, Rat, Reader, Root, Solver, Step, Worked, ONE, ZERO};
use std::cell::Cell;
use std::collections::BTreeMap;

/// Splits `2x+3>7`.
fn sides(text: &str) -> Option<(&str, &'static str, &str)> {
    if text.contains(['!', '"', ':', '[', '?', '{', '≤', '≥']) {
        return None;
    }
    let (sign, at) = ["<=", ">=", "<", ">"].into_iter().find_map(|s| text.find(s).map(|at| (s, at)))?;
    let (l, r) = (text[..at].trim(), text[at + sign.len()..].trim());
    (!l.is_empty() && !r.contains(['<', '>', '=']) && !l.contains(['<', '>', '='])).then_some((l, sign, r))
}

fn holds(relation: &str, a: f64) -> bool {
    match relation {
        "<" => a < 0.0,
        ">" => a > 0.0,
        "<=" => a <= 0.0,
        _ => a >= 0.0,
    }
}

/// Steps for `solve(2x+3>7,x)`.
pub fn inequality(input: &str, setup: &[String]) -> Option<Worked> {
    let inner = input.trim().strip_prefix("solve(")?.strip_suffix(')')?;
    let (text, x) = match split_items(inner)[..] {
        [text] => (text.trim(), "x"),
        [text, x] => (text.trim(), x.trim()),
        _ => return None,
    };
    let (l, relation, r) = sides(text)?;
    let known = known(setup);
    if is_reserved(x) || names(x) != [x] || !without_values_of(x, &known) {
        return None;
    }
    let (left, right) = (parse(l).ok()?, parse(r).ok()?);
    let mut used = Vec::new();
    names_of(&left, &mut used);
    names_of(&right, &mut used);
    let filled_in = used.iter().any(|n| known.contains_key(*n));
    let reader = Reader { x, known: &known, work: Cell::new(0) };
    let polys = (reader.poly(&left, &BTreeMap::new(), 0)?, reader.poly(&right, &BTreeMap::new(), 0)?);
    let whole = polys.0.sub(&polys.1)?;
    if whole.degree() > 2 {
        return None;
    }
    let mut s = Solver {
        x,
        decimals: text.contains('.'),
        typed: (l.into(), r.into()),
        left: polys.0,
        right: polys.1,
        relation,
        complex: false,
        scale: ONE,
        steps: Vec::new(),
        checks: Vec::new(),
    };
    let line = format!("({})-({})", s.text(&s.left), s.text(&s.right));
    s.same(&format!("({l})-({r})"), &line);
    if filled_in {
        s.say(tr!("Put in the definitions and collect like terms"));
    } else if !reader.is_tidy(&left) || !reader.is_tidy(&right) {
        s.say(tr!("Expand and collect like terms"));
    }

    let answer = |s: Solver, all: Option<bool>, ends: Vec<f64>, text: String| {
        // Between, beside and exactly at the ends.
        let mut points: Vec<f64> = ends.clone();
        points.extend(ends.windows(2).map(|w| (w[0] + w[1]) / 2.0));
        points.push(ends.first().map_or(0.3, |v| v - 1.0));
        points.push(ends.last().map_or(-2.7, |v| v + 1.0));
        let truth = |p: f64| holds(relation, whole.0.iter().rev().fold(0.0, |sum, c| sum * p + c.value()));
        // Irrational ends can't be hit exactly.
        let exact = |p: &f64| !ends.contains(p) || whole.0.iter().rev().fold(0.0, |sum, c| sum * p + c.value()) == 0.0;
        let points: Vec<(f64, bool)> = points.into_iter().filter(exact).map(|p| (p, truth(p))).collect();
        let (conclusion, answers) = match all {
            Some(true) => (tr!("Every number is a solution"), Vec::new()),
            Some(false) => (tr!("There is no real solution"), Vec::new()),
            None => (tr!("Solutions"), vec![Answer { exact: text, approx: None }]),
        };
        (!s.steps.is_empty()).then_some(Worked {
            equation: format!("{l}{relation}{r}"),
            steps: s.steps,
            conclusion,
            answers,
            checks: s.checks,
            found: Found::Where(x.into(), points),
        })
    };

    if whole.degree() < 2 {
        let short = s.right.degree() == 0 && s.left.degree() > 0 && s.left.at(0) == ZERO && s.left.leading().d == 1;
        if !s.decimals && !short {
            s.clear_fractions()?;
        }
        return match s.isolate(1)? {
            Some(k) => {
                let text = format!("{x}{}{}", s.relation, k.text(s.decimals));
                answer(s, None, vec![k.value()], text)
            }
            None => {
                let difference = s.left.sub(&s.right)?.at(0).value();
                let always = holds(s.relation, difference);
                if s.steps.is_empty() {
                    return None;
                }
                answer(s, Some(always), Vec::new(), String::new())
            }
        };
    }

    // Everything to the left, in front of a positive square.
    if !s.right.is_zero() {
        s.left = s.left.sub(&s.right)?;
        s.right = Poly(Vec::new());
        s.say(tr!("Subtract the right side from both sides, so that zero is left there"));
    }
    s.clear_fractions()?;
    let common = s.left.0.iter().fold(0, |g, c| crate::steps::gcd(g, c.n)) * s.left.leading().n.signum();
    if common != 1 {
        s.divide(Rat::whole(common))?;
    }
    let relation = s.relation;
    let line = format!("{}=0", s.text(&s.left));
    s.steps.push(Step { text: tr!("First find out where the left side is zero"), lines: vec![line] });
    let (a, c) = (s.left.leading(), s.left.at(0));
    let roots = if s.left.at(1) == ZERO {
        let k = c.neg().div(a)?;
        if c != ZERO {
            let (power, value) = (format!("{x}^2"), k.text(s.decimals));
            s.same(&format!("({})-({})*{power}", s.text(&s.left), a.text(false)), &c.text(false));
            s.steps.push(Step { text: tr!("Solve for {0}", format!("{x}²")), lines: vec![format!("{power}={value}")] });
        }
        s.square(k)?
    } else if c == ZERO {
        let rest = Poly(s.left.0[1..].to_vec());
        let line = format!("{x}*({})", s.text(&rest));
        let before = s.text(&s.left);
        s.same(&line, &before);
        s.steps.push(Step { text: tr!("Factor out {0}", x), lines: vec![format!("{line}=0")] });
        Some(s.product(&[(Poly(vec![ZERO, ONE]), 1), (rest, 1)])?)
    } else {
        s.formula()?
    };
    let mut roots: Vec<Root> = roots.unwrap_or_default().into_iter().map(|(r, _)| r).collect();
    roots.sort_by(|a, b| a.value().total_cmp(&b.value()));
    let ends: Vec<f64> = roots.iter().map(|r| r.value()).collect();
    let texts: Vec<String> = roots.iter().map(|r| r.text(s.decimals)).collect();
    let strict = !relation.ends_with('=');
    let below = relation.starts_with('<');
    let (why, all, text) = match (&texts[..], below) {
        ([], _) => (
            tr!("The left side is never zero, and its square has a positive number in front: it is always positive"),
            Some(!below), String::new(),
        ),
        ([at], _) => {
            let why = tr!("The left side is zero only at {0}, and positive everywhere else", format!("{x} = {at}"));
            match (below, strict) {
                (true, true) => (why, Some(false), String::new()),
                (true, false) => (why, None, format!("{x}={at}")),
                (false, true) => (why, None, format!("{x}<{at} or {x}>{at}")),
                (false, false) => (why, Some(true), String::new()),
            }
        }
        ([from, to], below) => {
            let why = tr!("The square has a positive number in front, so the left side is negative between these two numbers and positive outside");
            let (less, more) = if strict { ("<", ">") } else { ("<=", ">=") };
            let text = if below { format!("{x}{more}{from} and {x}{less}{to}") } else { format!("{x}{less}{from} or {x}{more}{to}") };
            (why, None, text)
        }
        _ => return None,
    };
    s.steps.push(Step { text: why, lines: Vec::new() });
    answer(s, all, ends, text)
}
