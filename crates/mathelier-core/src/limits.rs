//! Limits step by step: put the number in, cancel a factor, divide by the
//! highest power, or L'Hôpital's rule. The CAS checks every line, see
//! [`crate::steps`].

use crate::derive::{derivative, diff, frac, is_e, num, pow, Algebra, Reader, E};
use crate::document::{format_number, split_items};
use crate::eval::{compile, is_reserved, Curve, Definitions};
use crate::parse::{names, parse};
use crate::steps::{known, without_values_of, Answer, Rat, Step, Worked, ONE, ZERO};
use cas_core::DEGREES;
use std::collections::BTreeMap;
use E::{Frac, Fun, Name, Neg, Num, Pow, Prod, Sum};

const MAX_RULES: usize = 4;

/// What an expression does near the point.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tends {
    To(f64),
    /// +∞ or −∞
    Off(f64),
    Unknown,
}

use Tends::{Off, To, Unknown};

/// Where `x` goes: a number, or ±∞.
#[derive(Debug, Clone)]
struct Place {
    at: Option<E>,
    x: Tends,
    /// How Giac writes it, with the side.
    text: String,
}

fn times(a: Tends, b: Tends) -> Tends {
    match (a, b) {
        (To(a), To(b)) => To(a * b),
        (Off(s), To(v)) | (To(v), Off(s)) if v != 0.0 => Off(s * v.signum()),
        (Off(a), Off(b)) => Off(a * b),
        _ => Unknown,
    }
}

/// Only what follows from the parts alone. Anything like 0/0 is unknown.
fn tends(e: &E, x: &str, to: Tends) -> Tends {
    let of = |e: &E| tends(e, x, to);
    match e {
        Num(r) => To(r.value()),
        Name(n) if n == x => to,
        Name(n) if n == "pi" => To(std::f64::consts::PI),
        Name(n) if n == "e" => To(std::f64::consts::E),
        Name(_) | E::Diff(_) | E::Int(_) => Unknown,
        Neg(a) => times(To(-1.0), of(a)),
        Sum(all) => all.iter().map(of).fold(To(0.0), |a, b| match (a, b) {
            (To(a), To(b)) => To(a + b),
            (Off(s), To(_)) | (To(_), Off(s)) => Off(s),
            (Off(a), Off(b)) if a == b => Off(a),
            _ => Unknown,
        }),
        Prod(all) => all.iter().map(of).fold(To(1.0), times),
        Frac(a, b) => match (of(a), of(b)) {
            (a, To(b)) if b.abs() > 1e-12 => times(a, To(1.0 / b)),
            (To(_), Off(_)) => To(0.0),
            _ => Unknown,
        },
        Pow(a, b) => match (of(a), of(b)) {
            (To(a), To(b)) if a > 0.0 || (b.fract() == 0.0 && (a != 0.0 || b > 0.0)) || (a == 0.0 && b > 0.0 && b.fract() == 0.0) => {
                To(a.powf(b))
            }
            (Off(s), To(b)) if b > 0.0 && (s > 0.0 || b.fract() == 0.0) => Off(if s < 0.0 && b % 2.0 != 0.0 { -1.0 } else { 1.0 }),
            (Off(s), To(b)) if b < 0.0 && (s > 0.0 || b.fract() == 0.0) => To(0.0),
            (To(a), Off(s)) if a > 1.0 => if s > 0.0 { Off(1.0) } else { To(0.0) },
            (To(a), Off(s)) if a > 0.0 && a < 1.0 => if s > 0.0 { To(0.0) } else { Off(1.0) },
            _ => Unknown,
        },
        Fun(name, a) => match (*name, of(a)) {
            ("sqrt" | "ln" | "log10", Off(s)) if s > 0.0 => Off(1.0),
            ("sinh", Off(s)) => Off(s),
            ("cosh", Off(_)) => Off(1.0),
            ("tanh", Off(s)) => To(s),
            ("atan", Off(s)) => To(s * std::f64::consts::FRAC_PI_2),
            // Continuous wherever they have a value on both sides.
            (name, To(v)) => {
                let Ok(f) = compile(&format!("{name}(x)"), &Definitions::new()) else { return Unknown };
                let around = [v, v - 1e-9, v + 1e-9].map(|v| f.value(v));
                let steady = around.iter().all(|y| y.is_finite() && (y - around[0]).abs() < 1e-3);
                if steady { To(around[0]) } else { Unknown }
            }
            _ => Unknown,
        },
    }
}

fn is_zero(t: Tends) -> bool {
    matches!(t, To(v) if v.abs() < 1e-12)
}

/// Divides by `x − a`, if nothing is left over.
fn without_root(p: &[Rat], a: Rat) -> Option<Vec<Rat>> {
    let mut out = Vec::new();
    let mut carry = ZERO;
    for c in p.iter().rev() {
        carry = carry.mul(a)?.add(*c)?;
        out.push(carry);
    }
    (out.pop()? == ZERO).then(|| {
        out.reverse();
        out
    })
}

fn at(p: &[Rat], a: Rat) -> Option<Rat> {
    p.iter().rev().try_fold(ZERO, |sum, c| sum.mul(a)?.add(*c))
}

/// For a sentence.
fn inline(text: &str) -> String {
    text.replace('-', " − ").replace('+', " + ").replace("^2", "²").replace("^3", "³").replace('*', "·")
}

struct Finder<'a> {
    a: Algebra<'a>,
    place: Place,
    exact: &'a str,
    steps: Vec<Step>,
    checks: Vec<String>,
}

impl Finder<'_> {
    fn step(&mut self, text: String, lines: Vec<String>) {
        self.steps.push(Step { text, lines });
    }

    /// `lim` in front of a formula, as Giac reads it.
    fn lim(&self, e: &E) -> String {
        format!("limit({},{},{})", self.a.text(e), self.a.x, self.place.text)
    }

    fn agrees(&mut self, line: &str) {
        self.checks.push(match self.exact.contains("infinity") {
            true => format!("when(({line})==({}),0,1)", self.exact),
            false => format!("({line})-({})", self.exact),
        });
    }

    /// The new formula has the same limit; the CAS has to agree.
    fn becomes(&mut self, text: String, e: &E) {
        let line = self.lim(e);
        self.agrees(&line);
        self.step(text, vec![line]);
    }

    fn build(&self, p: &[Rat]) -> Option<E> {
        let terms = p.iter().enumerate().rev().filter(|(_, c)| **c != ZERO).map(|(n, c)| {
            self.a.mul(vec![Num(*c), pow(Name(self.a.x.into()), Rat::whole(n as i128))])
        });
        let mut terms = terms.collect::<Option<Vec<_>>>()?;
        Some(if terms.len() == 1 { terms.remove(0) } else { Sum(terms) })
    }

    /// Ends here if the limit can be read off.
    fn finish(&mut self, e: &E) -> Option<Tends> {
        let to = tends(e, self.a.x, self.place.x);
        let x = self.a.x;
        match (to, self.place.at.clone()) {
            (To(_), Some(a)) => {
                let filled = e.put(x, &a);
                let line = self.a.text(&filled);
                self.checks.push(format!("({line})-({})", self.exact));
                let mut lines = vec![line];
                if lines[0] != self.exact {
                    lines.push(self.exact.into());
                }
                self.step(tr!("The function is continuous there, so put in {0}", format!("{x} = {}", self.a.text(&a).replace("pi", "π").replace('*', ""))), lines);
            }
            (To(_), None) => self.step(tr!("Now every part has a limit, and the whole tends to this"), vec![self.exact.into()]),
            (Off(s), _) => {
                let text = if s > 0.0 { tr!("This grows without end") } else { tr!("This falls without end") };
                self.step(text, vec![if s > 0.0 { "+inf".into() } else { "-inf".into() }]);
            }
            _ => return None,
        }
        Some(to)
    }

    /// A polynomial over another.
    fn rational(&mut self, p: Vec<Rat>, q: Vec<Rat>) -> Option<Tends> {
        let x = self.a.x.to_string();
        let var = || Name(x.clone());
        let Some(place) = self.place.at.clone() else {
            // At infinity: divide by the highest power below.
            let n = q.len() - 1;
            if n == 0 {
                let p = p.iter().map(|c| c.div(q[0])).collect::<Option<Vec<_>>>()?;
                let top = p.len() - 1;
                let rest: Vec<E> = p.iter().enumerate().rev().filter(|(_, c)| **c != ZERO)
                    .map(|(k, c)| if k == top { Some(Num(*c)) } else { self.a.mul(vec![Num(*c), pow(var(), Rat::whole((top - k) as i128 * -1))]) })
                    .collect::<Option<_>>()?;
                let e = Prod(vec![pow(var(), Rat::whole(top as i128)), Sum(rest)]);
                self.becomes(tr!("The highest power decides, so factor it out"), &e);
                return self.finish(&e);
            }
            let part = |f: &Self, p: &[Rat]| -> Option<E> {
                let terms = p.iter().enumerate().rev().filter(|(_, c)| **c != ZERO)
                    .map(|(k, c)| f.a.mul(vec![Num(*c), pow(var(), Rat::whole(k as i128 - n as i128))]))
                    .collect::<Option<Vec<_>>>()?;
                Some(if terms.len() == 1 { terms.into_iter().next()? } else { Sum(terms) })
            };
            let e = frac(part(self, &p)?, part(self, &q)?);
            let power = inline(&if n == 1 { x.clone() } else { format!("{x}^{n}") });
            self.becomes(tr!("Divide above and below by {0}, the highest power below", power), &e);
            return self.finish(&e);
        };
        let a = match place {
            Num(a) => a,
            Neg(a) => match *a {
                Num(a) => a.neg(),
                _ => return None,
            },
            _ => return None,
        };
        let (mut p, mut q) = (p, q);
        let mut times = 0i128;
        while q.len() > 1 && p.len() > 1 && at(&p, a)? == ZERO && at(&q, a)? == ZERO {
            p = without_root(&p, a)?;
            q = without_root(&q, a)?;
            times += 1;
        }
        if times == 0 || at(&q, a)? == ZERO {
            return None;
        }
        let factor = pow(self.build(&[a.neg(), ONE])?, Rat::whole(times));
        let (top, below) = (self.build(&p)?, self.build(&q)?);
        let with = |e: &E| if *e == num(1) { factor.clone() } else { Prod(vec![factor.clone(), e.clone()]) };
        let long = frac(with(&top), with(&below));
        let line = inline(&self.a.text(&factor));
        self.step(tr!("Putting the number in gives 0/0, so {0} is a factor above and below", line), Vec::new());
        let shown = self.lim(&long);
        self.agrees(&shown);
        self.steps.last_mut()?.lines.push(shown);
        let short = if q == [ONE] { top } else { frac(top, below) };
        self.becomes(tr!("Cancel {0}", line), &short);
        self.finish(&short)
    }

    fn as_fraction(&self, e: &E) -> Option<E> {
        let Prod(all) = e else { return None };
        let at = all.iter().position(|f| matches!(f, Pow(b, _) if is_e(b)) && is_zero(tends(f, self.a.x, self.place.x)))?;
        let Pow(base, power) = &all[at] else { return None };
        let up = self.a.mul(vec![num(-1), (**power).clone()])?;
        let mut rest = all.clone();
        rest.remove(at);
        Some(frac(self.a.mul(rest)?, Pow(base.clone(), Box::new(up))))
    }

    fn find(&mut self, e: E) -> Option<Tends> {
        let x = self.a.x;
        if self.place.at.is_some() || !matches!(&e, Sum(_)) {
            if let Some(found) = self.finish(&e) {
                return Some(found);
            }
        }
        let one = || vec![ONE];
        let rational = match &e {
            Frac(a, b) => a.poly(x).zip(b.poly(x)),
            e => e.poly(x).map(|p| (p, one())),
        };
        if let Some((mut p, mut q)) = rational {
            for p in [&mut p, &mut q] {
                while p.last() == Some(&ZERO) {
                    p.pop();
                }
            }
            if p.is_empty() || q.is_empty() {
                return None;
            }
            return self.rational(p, q);
        }
        if let Some(found) = self.finish(&e) {
            return Some(found);
        }
        let mut e = e;
        // x·e^(−x) is x/e^x.
        if let Some(fraction) = self.as_fraction(&e) {
            self.becomes(tr!("Write this as a fraction"), &fraction);
            e = fraction;
        }
        for _ in 0..MAX_RULES {
            let Frac(f, g) = e.clone() else { return None };
            let (f, g) = (*f, *g);
            let (to_f, to_g) = (tends(&f, x, self.place.x), tends(&g, x, self.place.x));
            let kind = match (to_f, to_g) {
                _ if is_zero(to_f) && is_zero(to_g) => "0/0",
                (Off(_), Off(_)) => "∞/∞",
                _ => return None,
            };
            let (df, dg) = (derivative(self.a, &f)?, derivative(self.a, &g)?);
            if dg == num(0) {
                return None;
            }
            for (e, d) in [(&f, &df), (&g, &dg)] {
                self.checks.push(format!("(({})-({}))", self.a.text(&diff(e)), self.a.text(d)));
            }
            let next = frac(df.clone(), dg.clone());
            let lines = vec![
                format!("{}={}", self.a.text(&diff(&f)), self.a.text(&df)),
                format!("{}={}", self.a.text(&diff(&g)), self.a.text(&dg)),
            ];
            self.step(tr!("This has the form {0}. By L'Hôpital's rule, the derivatives above and below have the same limit", kind), lines);
            let mut tidy = self.a.mul(vec![next.clone()])?;
            // Keep `cos(x)/1` short, but nothing that can't be read off later.
            if tends(&tidy, x, self.place.x) == Unknown && !matches!(tidy, Frac(..)) {
                tidy = next.clone();
            }
            self.becomes(tr!("So look at this instead"), &tidy);
            if let Some(found) = self.finish(&tidy) {
                return Some(found);
            }
            e = tidy;
        }
        None
    }
}

/// Steps for `limit((x^2-1)/(x-1),x,1)`, calculated after `setup` with the
/// result `exact`.
pub fn limit(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let inner = input.trim().strip_prefix("limit(")?.strip_suffix(')')?;
    let (body, x, to, side) = match split_items(inner)[..] {
        [body, x, to] => (body.trim(), x.trim(), to.trim(), None),
        [body, x, to, side] => (body.trim(), x.trim(), to.trim(), Some(side.trim())),
        _ => return None,
    };
    let known = known(setup);
    if is_reserved(x) || names(x) != [x] || !without_values_of(x, &known) {
        return None;
    }
    let mut reader = Reader { x, known: &known, filled_in: false, angles: false, work: 0 };
    let e = reader.read(&parse(body).ok()?, &BTreeMap::new(), 0)?;
    let filled_in = reader.filled_in;
    let algebra = Algebra { x, decimals: body.contains('.') };
    let endless = |t: &str| ["inf", "infinity", "∞"].contains(&t);
    let place = match to.strip_prefix('-').map(str::trim) {
        Some(t) if endless(t) => Place { at: None, x: Off(-1.0), text: "-inf".into() },
        _ if endless(to.trim_start_matches('+')) => Place { at: None, x: Off(1.0), text: "inf".into() },
        _ => {
            let a = reader.read(&parse(to).ok()?, &BTreeMap::new(), 0).filter(|a| !a.has(x))?;
            let a = algebra.add(vec![a])?;
            let To(v) = tends(&a, x, Unknown) else { return None };
            let text = algebra.text(&a) + &side.map(|s| format!(",{s}")).unwrap_or_default();
            Place { at: Some(a), x: To(v), text }
        }
    };
    if reader.angles && setup.iter().any(|s| s == DEGREES) || side.is_some_and(|s| !["1", "-1"].contains(&s)) {
        return None;
    }
    let mut f = Finder { a: algebra, place, exact, steps: Vec::new(), checks: Vec::new() };
    let text = algebra.text(&e);
    f.checks.push(format!("(({body})-({text}))"));
    if filled_in {
        f.becomes(tr!("Put in the definitions"), &e);
    }
    let found = f.find(e)?;
    // The same as what is on the screen already.
    let approx = match found {
        To(v) => {
            let theirs = compile(exact, &Definitions::new()).ok()?.value(0.0);
            if (theirs - v).abs() > 1e-7 * (1.0 + v.abs()) {
                return None;
            }
            Some(format_number(v, 7)).filter(|a| a != exact)
        }
        Off(s) => {
            let same = if s > 0.0 { ["+infinity", "infinity", "+inf"] } else { ["-infinity", "-(infinity)", "-inf"] };
            if !same.contains(&exact) {
                return None;
            }
            None
        }
        Unknown => return None,
    };
    let answer = Answer { exact: if matches!(found, Off(_)) { if found == Off(1.0) { "+inf".into() } else { "-inf".into() } } else { exact.into() }, approx };
    Some(Worked::formula(input.trim().into(), tr!("Limit"), f.steps, vec![answer], f.checks))
}
