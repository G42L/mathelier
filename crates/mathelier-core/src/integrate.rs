//! Integrals step by step. There is no recipe for all of them; these are the
//! methods taught at school, tried one after the other. Every line is checked
//! by differentiating it, see [`crate::steps`].

use crate::derive::{derivative, frac, is_e, num, pow, Algebra, Factors, Reader, E};
use crate::document::{format_number, split_items};
use crate::eval::{compile, is_reserved, Curve, Definitions};
use crate::parse::{names, parse};
use crate::steps::{known, square_root, without_values_of, Answer, Rat, Step, Worked, ONE, ZERO};
use cas_core::DEGREES;
use std::collections::BTreeMap;
use E::{Frac, Fun, Int, Name, Neg, Num, Pow, Prod, Sum};

const MAX_STEPS: usize = 24;
const MAX_LINE: usize = 500;
const MAX_DEPTH: usize = 7;
/// Every method tried counts, also those that lead nowhere.
const MAX_TRIES: usize = 300;

/// The rules for `x` (written `#`) and for `ax + b`.
const SIN: Rule = ("∫ sin # d# = −cos #", "∫ sin(a# + b) d# = −cos(a# + b) / a");
const COS: Rule = ("∫ cos # d# = sin #", "∫ cos(a# + b) d# = sin(a# + b) / a");
const SINH: Rule = ("∫ sinh # d# = cosh #", "∫ sinh(a# + b) d# = cosh(a# + b) / a");
const COSH: Rule = ("∫ cosh # d# = sinh #", "∫ cosh(a# + b) d# = sinh(a# + b) / a");
const EXP: Rule = ("∫ e^# d# = e^#", "∫ e^(a# + b) d# = e^(a# + b) / a");
const POWERS: Rule = ("∫ c^# d# = c^# / ln c", "∫ c^(a# + b) d# = c^(a# + b) / (a · ln c)");
const LOG: Rule = ("∫ 1/# d# = ln |#|", "∫ 1/(a# + b) d# = ln |a# + b| / a");
const POWER: Rule = ("∫ #^n d# = #^(n+1) / (n+1)", "∫ (a# + b)^n d# = (a# + b)^(n+1) / (a · (n+1))");
const TAN: Rule = ("∫ 1/cos² # d# = tan #", "∫ 1/cos²(a# + b) d# = tan(a# + b) / a");
const COT: Rule = ("∫ 1/sin² # d# = −1 / tan #", "∫ 1/sin²(a# + b) d# = −1 / (a · tan(a# + b))");
const ATAN: Rule = ("∫ 1/(1 + #²) d# = arctan #", "∫ 1/(a² + #²) d# = arctan(# / a) / a");
const ASIN: Rule = ("∫ 1/√(1 − #²) d# = arcsin #", "∫ 1/√(a² − #²) d# = arcsin(# / a)");

type Rule = (&'static str, &'static str);

fn neg(e: E) -> E {
    Neg(Box::new(e))
}

fn int(e: &E) -> E {
    Int(Box::new(e.clone()))
}

fn fun(name: &'static str, e: E) -> E {
    Fun(name, Box::new(e))
}

/// The logarithm, without the bars around what can't be negative.
fn logarithm(e: E) -> E {
    match e {
        Fun("abs", a) if positive(&a) => fun("ln", *a),
        e => fun("ln", e),
    }
}

fn positive(e: &E) -> bool {
    match e {
        Num(r) => r.n > 0,
        Name(n) => n == "e" || n == "pi",
        Sum(all) => all.iter().all(|a| positive(a) || never_negative(a)) && all.iter().any(positive),
        Prod(all) => all.iter().all(positive),
        Frac(a, b) => positive(a) && positive(b),
        Pow(a, _) => positive(a),
        _ => false,
    }
}

fn never_negative(e: &E) -> bool {
    match e {
        Pow(a, n) => positive(a) || matches!(**n, Num(Rat { n, d: 1 }) if n > 0 && n % 2 == 0),
        Prod(all) => all.iter().all(never_negative),
        e => positive(e),
    }
}

fn sqrt(r: Rat) -> Option<E> {
    let (q, n) = square_root(r)?;
    let root = fun("sqrt", num(n));
    Some(if n == 1 { Num(q) } else if q == ONE { root } else { Prod(vec![Num(q), root]) })
}

impl E {
    /// Applies `f` from the inside out.
    fn map(&self, f: &dyn Fn(E) -> E) -> E {
        let of = |e: &E| Box::new(e.map(f));
        f(match self {
            Num(_) | Name(_) => self.clone(),
            Neg(a) => Neg(of(a)),
            Sum(all) => Sum(all.iter().map(|e| e.map(f)).collect()),
            Prod(all) => Prod(all.iter().map(|e| e.map(f)).collect()),
            Frac(a, b) => Frac(of(a), of(b)),
            Pow(a, b) => Pow(of(a), of(b)),
            Fun(name, a) => Fun(name, of(a)),
            E::Diff(a) => E::Diff(of(a)),
            Int(a) => Int(of(a)),
        })
    }

    pub(crate) fn put(&self, name: &str, value: &E) -> E {
        self.map(&|e| if matches!(&e, Name(n) if n == name) { value.clone() } else { e })
    }

    /// Everything inside that contains `x` and may be worth a letter of its own.
    fn parts<'e>(&'e self, x: &str, out: &mut Vec<&'e E>) {
        if !self.has(x) || matches!(self, Name(_)) {
            return;
        }
        match self {
            Neg(a) => a.parts(x, out),
            Sum(all) => {
                out.push(self);
                all.iter().for_each(|a| a.parts(x, out));
            }
            Prod(all) => all.iter().for_each(|a| a.parts(x, out)),
            Frac(a, b) => {
                a.parts(x, out);
                b.parts(x, out);
            }
            Pow(a, b) => {
                if matches!(**b, Num(_)) && matches!(**a, Name(_)) {
                    out.push(self);
                }
                if is_e(a) {
                    out.push(self);
                }
                a.parts(x, out);
                b.parts(x, out);
            }
            Fun(_, a) => {
                out.push(self);
                a.parts(x, out);
            }
            _ => {}
        }
    }
}

#[derive(PartialEq)]
enum Expand {
    Polynomials,
    /// Only if every term is a basic integral.
    IfKnown,
    Always,
}

struct Shared {
    steps: Vec<Step>,
    checks: Vec<String>,
    tries: usize,
    /// Letters that are not free for a substitution.
    taken: Vec<String>,
}

struct Integrator<'a> {
    algebra: Algebra<'a>,
    s: &'a mut Shared,
}

impl<'a> std::ops::Deref for Integrator<'a> {
    type Target = Algebra<'a>;

    fn deref(&self) -> &Algebra<'a> {
        &self.algebra
    }
}

/// `None` unless this is a sum of terms without `x` and terms with a plain `x`.
fn linear(a: &Algebra, u: &E) -> Option<(E, E)> {
    let terms = match u {
        Sum(all) => all.clone(),
        u => vec![u.clone()],
    };
    let (mut slope, mut rest) = (Vec::new(), Vec::new());
    for t in &terms {
        let (c, n) = a.single(t)?;
        match n {
            ZERO => rest.push(c),
            ONE => slope.push(c),
            _ => return None,
        }
    }
    let slope = a.add(slope)?;
    (slope != num(0)).then_some((slope, a.add(rest)?))
}

impl Integrator<'_> {
    fn var(&self) -> E {
        Name(self.x.into())
    }

    fn step(&mut self, text: String, lines: Vec<String>) -> Option<()> {
        if self.s.steps.len() >= MAX_STEPS || lines.iter().any(|l| l.len() > MAX_LINE) {
            return None;
        }
        self.s.steps.push(Step { text, lines });
        Some(())
    }

    /// For the CAS: `ln|u|` has the same derivative as `ln(u)`.
    fn plain(&self, e: &E) -> String {
        self.text(&e.map(&|e| match e {
            Fun("ln", a) => match *a {
                Fun("abs", a) => Fun("ln", a),
                a => Fun("ln", Box::new(a)),
            },
            e => e,
        }))
    }

    /// Notes that `∫e = done + ∫rest`.
    fn check(&mut self, e: &E, done: &E, rest: &E) {
        let line = format!("(diff({},{})+({})-({}))", self.plain(done), self.x, self.text(rest), self.text(e));
        self.s.checks.push(line);
    }

    /// `∫e dx = done`
    fn line(&mut self, e: &E, done: &E) -> String {
        self.check(e, done, &num(0));
        format!("{}={}", self.text(&int(e)), self.text(done))
    }

    /// `c·e`, term by term.
    fn spread(&self, c: &E, e: &E) -> Option<E> {
        match e {
            Sum(all) => self.add(all.iter().map(|t| self.spread(c, t)).collect::<Option<_>>()?),
            Neg(a) if matches!(**a, Sum(_)) => self.spread(&neg(c.clone()), a),
            Frac(a, b) if matches!(**a, Sum(_)) => self.spread(&self.mul(vec![frac(c.clone(), (**b).clone())])?, a),
            Prod(_) => {
                let f = Factors::of(e)?;
                let sums = f.powers.iter().filter(|(b, n)| matches!(b, Sum(_)) && *n == ONE).count();
                let others = f.powers.iter().any(|(b, _)| b.has(self.x) && !matches!(b, Sum(_)));
                match f.powers.iter().find(|(b, n)| matches!(b, Sum(_)) && *n == ONE) {
                    Some((sum, _)) if sums == 1 && !others => {
                        let sum = sum.clone();
                        let rest = Factors { number: f.number, powers: f.powers.into_iter().filter(|(b, _)| *b != sum).collect() };
                        self.spread(&self.mul(vec![c.clone(), rest.build(self.x)?])?, &sum)
                    }
                    _ => self.mul(vec![c.clone(), e.clone()]),
                }
            }
            e => self.mul(vec![c.clone(), e.clone()]),
        }
    }

    /// Puts every part into its tidy form again, after something was replaced.
    fn tidy(&self, e: &E) -> Option<E> {
        let of = |e: &E| self.tidy(e).map(Box::new);
        Some(match e {
            Sum(all) => self.add(all.iter().map(|e| self.tidy(e)).collect::<Option<_>>()?)?,
            Neg(a) => self.mul(vec![num(-1), *of(a)?])?,
            Prod(all) => self.mul(all.iter().map(|e| self.tidy(e)).collect::<Option<_>>()?)?,
            Frac(a, b) => self.mul(vec![Frac(of(a)?, of(b)?)])?,
            Pow(a, b) => self.mul(vec![Pow(of(a)?, of(b)?)])?,
            Fun("ln", a) => logarithm(*of(a)?),
            Fun(name, a) => Fun(name, of(a)?),
            e => e.clone(),
        })
    }

    /// Integrals known by heart, with the rule.
    fn known(&self, e: &E) -> Option<(E, String, bool)> {
        let rule = |r: Rule, direct: bool| if direct { r.0 } else { r.1 }.replace('#', self.x);
        if !e.has(self.x) {
            return Some((self.mul(vec![e.clone(), self.var()])?, rule(POWER, true), true));
        }
        if let Some((c, n)) = self.single(e) {
            let is_log = n == Rat::whole(-1);
            let done = if is_log {
                self.mul(vec![c, fun("ln", fun("abs", self.var()))])?
            } else {
                let more = n.add(ONE)?;
                self.mul(vec![frac(c, Num(more)), pow(self.var(), more)])?
            };
            return Some((done, rule(if is_log { LOG } else { POWER }, true), !is_log));
        }
        let f = Factors::of(e)?;
        let [(base, n)] = &f.powers[..] else { return None };
        if f.number != ONE {
            return None;
        }
        let (n, var) = (*n, self.var());
        let over = |e: E, a: &E| self.mul(vec![frac(e, a.clone())]);
        let of = |u: &E| linear(self, u).map(|(a, _)| (a, *u == var));
        let (done, r, direct) = match base {
            Sum(_) | Prod(_) if linear(self, base).is_some() => {
                let (a, _) = linear(self, base)?;
                if n == ONE {
                    return None;
                }
                if n == Rat::whole(-1) {
                    (over(fun("ln", fun("abs", base.clone())), &a)?, LOG, false)
                } else {
                    let more = n.add(ONE)?;
                    (self.mul(vec![frac(pow(base.clone(), more), Prod(vec![a, Num(more)]))])?, POWER, false)
                }
            }
            Sum(_) if n == Rat::whole(-1) => {
                // 1/(m·x² + c)
                let p = base.poly(self.x).filter(|p| p.len() == 3 && p[1] == ZERO)?;
                let (c, m) = (p[0], p[2]);
                if c.n <= 0 || m.n <= 0 {
                    return None;
                }
                let inside = self.mul(vec![sqrt(m.div(c)?)?, var.clone()])?;
                (over(fun("atan", inside), &sqrt(m.mul(c)?)?)?, ATAN, c == ONE && m == ONE)
            }
            Fun("sqrt", u) if n == Rat::whole(-1) && linear(self, u).is_none() => {
                // 1/√(c − m·x²)
                let p = u.poly(self.x).filter(|p| p.len() == 3 && p[1] == ZERO)?;
                let (c, m) = (p[0], p[2].neg());
                if c.n <= 0 || m.n <= 0 {
                    return None;
                }
                let inside = self.mul(vec![sqrt(m.div(c)?)?, var.clone()])?;
                (over(fun("asin", inside), &sqrt(m)?)?, ASIN, c == ONE && m == ONE)
            }
            Fun(name, u) => {
                let (a, direct) = of(u)?;
                let f = |name| fun(name, (**u).clone());
                let (done, r) = match (*name, n) {
                    ("sin", ONE) => (neg(f("cos")), SIN),
                    ("cos", ONE) => (f("sin"), COS),
                    ("sinh", ONE) => (f("cosh"), SINH),
                    ("cosh", ONE) => (f("sinh"), COSH),
                    ("cos", Rat { n: -2, d: 1 }) => (f("tan"), TAN),
                    ("sin", Rat { n: -2, d: 1 }) => (neg(frac(num(1), f("tan"))), COT),
                    _ => return None,
                };
                (over(done, &a)?, r, direct)
            }
            Pow(b, k) if **b == var && !k.has(self.x) && n == ONE => {
                let more = self.add(vec![(**k).clone(), num(1)])?;
                return Some((frac(Pow(b.clone(), Box::new(more.clone())), more), rule(POWER, true), true));
            }
            Pow(b, u) if !b.has(self.x) && n == ONE => {
                let (a, direct) = of(u)?;
                if is_e(b) {
                    (over(base.clone(), &a)?, EXP, direct)
                } else {
                    (self.mul(vec![frac(base.clone(), Prod(vec![a, fun("ln", (**b).clone())]))])?, POWERS, direct)
                }
            }
            _ => return None,
        };
        Some((done, rule(r, direct), false))
    }

    fn show_known(&mut self, all: &[(E, E)], rule: String, is_power: bool) -> Option<()> {
        let lines = all.iter().map(|(e, done)| self.line(e, done)).collect();
        let text = if is_power {
            tr!("Power rule for integrals: {0}", rule)
        } else {
            tr!("Basic integral: {0}", rule)
        };
        self.step(text, lines)
    }

    /// Takes everything back if a method fails half-way.
    fn attempt(&mut self, method: impl FnOnce(&mut Self) -> Option<E>) -> Option<E> {
        let (steps, checks) = (self.s.steps.len(), self.s.checks.len());
        self.s.tries += 1;
        if self.s.tries > MAX_TRIES {
            return None;
        }
        let done = method(self);
        if done.is_none() {
            self.s.steps.truncate(steps);
            self.s.checks.truncate(checks);
        }
        done
    }

    fn integrate(&mut self, e: &E, depth: usize) -> Option<E> {
        if depth > MAX_DEPTH {
            return None;
        }
        if let Some((done, rule, is_power)) = self.known(e) {
            self.show_known(&[(e.clone(), done.clone())], rule, is_power)?;
            return Some(done);
        }
        if let Sum(all) = e {
            return self.attempt(|s| s.sum(e, all, depth));
        }
        let f = Factors::of(e)?;
        let (inside, outside): (Vec<_>, Vec<_>) = f.powers.into_iter().partition(|(b, _)| b.has(self.x));
        let constant = Factors { number: f.number, powers: outside }.build(self.x)?;
        let rest = Factors { number: ONE, powers: inside.clone() }.build(self.x)?;
        if constant != num(1) {
            return self.attempt(|s| s.constant(e, constant, rest, depth));
        }
        let e = &rest;
        self.attempt(|s| s.rewrite(e, &inside, depth))
            .or_else(|| self.attempt(|s| s.expand(e, Expand::Polynomials, depth)))
            .or_else(|| self.attempt(|s| s.expand(e, Expand::IfKnown, depth)))
            .or_else(|| self.attempt(|s| s.substitute(e, false, depth)))
            .or_else(|| self.attempt(|s| s.fraction(e, &inside, depth)))
            .or_else(|| self.attempt(|s| s.expand(e, Expand::Always, depth)))
            .or_else(|| self.attempt(|s| s.by_parts(e, &inside, depth)))
            .or_else(|| self.attempt(|s| s.substitute(e, true, depth)))
    }

    fn constant(&mut self, e: &E, c: E, rest: E, depth: usize) -> Option<E> {
        if c != neg(num(1)) {
            let line = match &c {
                Neg(c) => neg(Prod(vec![(**c).clone(), int(&rest)])),
                c => Prod(vec![c.clone(), int(&rest)]),
            };
            let same = self.mul(vec![c.clone(), rest.clone()])?;
            self.check(e, &num(0), &same);
            let line = format!("{}={}", self.text(&int(e)), self.text(&line));
            self.step(tr!("A constant factor stays: {0}", format!("∫ c·u d{0} = c · ∫ u d{0}", self.x)), vec![line])?;
        }
        let done = self.integrate(&rest, depth + 1)?;
        self.spread(&c, &done)
    }

    fn sum(&mut self, e: &E, all: &[E], depth: usize) -> Option<E> {
        let line: Vec<E> = all
            .iter()
            .map(|t| match t {
                Neg(a) => neg(int(a)),
                t => int(t),
            })
            .collect();
        self.check(e, &num(0), &Sum(all.to_vec()));
        let line = self.text(&Sum(line));
        self.step(tr!("Integrate each term on its own"), vec![line])?;
        // Powers of `x` share a step.
        let inner = |t: &E| match t {
            Neg(a) => (**a).clone(),
            t => t.clone(),
        };
        let mut done: Vec<Option<E>> = vec![None; all.len()];
        let mut powers = Vec::new();
        let mut rule = String::new();
        for (i, t) in all.iter().enumerate() {
            if let Some((is, r, true)) = self.known(&inner(t)) {
                powers.push((inner(t), is.clone()));
                done[i] = Some(is);
                rule = r;
            }
        }
        if !powers.is_empty() {
            self.show_known(&powers, rule, true)?;
        }
        for (i, t) in all.iter().enumerate() {
            if done[i].is_none() {
                done[i] = Some(self.integrate(&inner(t), depth + 1)?);
            }
        }
        let signed = all.iter().zip(done).map(|(t, d)| {
            let d = d?;
            if matches!(t, Neg(_)) { self.spread(&num(-1), &d) } else { Some(d) }
        });
        let signed = signed.collect::<Option<_>>()?;
        self.add(signed)
    }

    /// Goes on with another way to write the same.
    fn same(&mut self, e: &E, new: E, text: String, depth: usize) -> Option<E> {
        if new == *e {
            return None;
        }
        self.check(e, &num(0), &new);
        let line = format!("{}={}", self.text(e), self.text(&new));
        self.step(text, vec![line])?;
        self.integrate(&new, depth + 1)
    }

    /// Roots as powers, and what is known about sine and cosine.
    fn rewrite(&mut self, e: &E, factors: &[(E, Rat)], depth: usize) -> Option<E> {
        let x = self.var();
        let is_root = |b: &E| matches!(b, Fun("sqrt", u) if linear(self, u).is_some());
        // √x next to other powers of it, or √(ax + b) on its own.
        if factors.iter().any(|(b, _)| is_root(b)) {
            let others = factors.iter().all(|(b, _)| is_root(b) || *b == x || b.poly(self.x).is_some());
            if others {
                let powers = factors.iter().map(|(b, n)| match b {
                    Fun("sqrt", u) if is_root(b) => {
                        Some(pow((**u).clone(), n.div(Rat::whole(2))?))
                    }
                    b => Some(pow(b.clone(), *n)),
                });
                let new = Factors::of(&Prod(powers.collect::<Option<_>>()?))?;
                let new = if new.powers.len() == 1 {
                    let (b, n) = new.powers[0].clone();
                    // Kept as x^(-1/2), because that is what the rule is for.
                    pow(b, n)
                } else {
                    new.build(self.x)?
                };
                return self.same(e, new, tr!("Write the roots as powers"), depth);
            }
        }
        // e^x below a fraction bar
        let below = |b: &E, n: &Rat| matches!(b, Pow(b, _) if !b.has(self.x)) && n.n < 0 && n.d == 1;
        if let (true, Some(at)) = (
            factors.iter().filter(|(_, n)| n.n < 0).count() == 1,
            factors.iter().position(|(b, n)| below(b, n)),
        ) {
            let Pow(b, u) = &factors[at].0 else { return None };
            let mut all: Vec<E> = factors.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, (b, n))| pow(b.clone(), *n)).collect();
            all.push(Pow(b.clone(), Box::new(self.spread(&Num(factors[at].1), u)?)));
            let new = if all.len() == 1 { all.remove(0) } else { Prod(all) };
            return self.same(e, new, tr!("Use {0}", "1 / e^u = e^(−u)"), depth);
        }
        let [(Fun(name, u), n)] = factors else { return None };
        let u = (**u).clone();
        let two = Rat::whole(2);
        match (*name, *n) {
            ("tan", ONE) => {
                let new = frac(fun("sin", u.clone()), fun("cos", u));
                self.same(e, new, tr!("Use {0}", "tan u = sin u / cos u"), depth)
            }
            ("tan", n) if n == two => {
                let new = Sum(vec![frac(num(1), pow(fun("cos", u), two)), neg(num(1))]);
                self.same(e, new, tr!("Use {0}", "tan² u = 1/cos² u − 1"), depth)
            }
            ("sin" | "cos", n) if n == two => {
                let double = fun("cos", self.mul(vec![num(2), u])?);
                let half = frac(double, num(2));
                let (half, rule) = if *name == "sin" {
                    (neg(half), "sin² u = (1 − cos 2u) / 2")
                } else {
                    (half, "cos² u = (1 + cos 2u) / 2")
                };
                self.same(e, Sum(vec![Num(Rat::new(1, 2)?), half]), tr!("Use {0}", rule), depth)
            }
            ("sin" | "cos", Rat { n: 3, d: 1 }) => {
                let other = if *name == "sin" { "cos" } else { "sin" };
                let first = Sum(vec![num(1), neg(pow(fun(other, u.clone()), two))]);
                let new = Prod(vec![first, fun(name, u)]);
                self.same(e, new, tr!("Use {0}", "sin² u + cos² u = 1"), depth)
            }
            _ => None,
        }
    }

    /// Multiplies brackets out: polynomials, and sums next to powers of `x`.
    fn expand(&mut self, e: &E, when: Expand, depth: usize) -> Option<E> {
        if let Some(p) = e.poly(self.x) {
            let terms = (0..p.len()).rev().filter(|k| p[*k] != ZERO);
            let terms = terms.map(|k| self.mul(vec![Num(p[k]), pow(self.var(), Rat::whole(k as i128))]));
            let new = Sum(terms.collect::<Option<_>>()?);
            return self.same(e, new, tr!("Expand"), depth);
        }
        if when == Expand::Polynomials {
            return None;
        }
        let f = Factors::of(e)?;
        let at = f.powers.iter().position(|(b, n)| matches!(b, Sum(_)) && *n == ONE)?;
        let (Sum(terms), _) = f.powers[at].clone() else { return None };
        let rest = f.powers.into_iter().enumerate().filter(|(i, _)| *i != at).map(|(_, p)| p).collect();
        let rest = Factors { number: f.number, powers: rest }.build(self.x)?;
        let is_fraction = matches!(rest, Frac(..));
        let terms: Vec<E> = terms.iter().map(|t| self.mul(vec![t.clone(), rest.clone()])).collect::<Option<_>>()?;
        if when == Expand::IfKnown && !terms.iter().all(|t| self.known(match t { Neg(t) => t, t => t }).is_some()) {
            return None;
        }
        let text = if is_fraction { tr!("Split the fraction") } else { tr!("Expand") };
        self.same(e, Sum(terms), text, depth)
    }

    /// A letter for a part whose derivative is there as well. With `leftover`,
    /// `x` that remains is written with a linear part.
    fn substitute(&mut self, e: &E, leftover: bool, depth: usize) -> Option<E> {
        let letter = ["t", "w", "s", "z"].into_iter().find(|l| !self.s.taken.iter().any(|t| t == l))?;
        let mut parts = Vec::new();
        e.parts(self.x, &mut parts);
        // The longest first: it leaves the simplest integral.
        parts.sort_by_key(|p| std::cmp::Reverse(self.text(p).len()));
        parts.dedup();
        for part in parts {
            if part == e || leftover != linear(self, part).is_some() {
                continue;
            }
            if let Some(done) = self.attempt(|s| s.substitute_part(e, part, letter, depth)) {
                return Some(done);
            }
        }
        None
    }

    fn substitute_part(&mut self, e: &E, part: &E, letter: &'static str, depth: usize) -> Option<E> {
        let u = Name(letter.into());
        let slope = derivative(self.algebra, part)?;
        let left = self.mul(vec![frac(e.clone(), slope.clone())])?;
        let x = self.var();
        let power = match part {
            Pow(a, n) if **a == x => match **n {
                Num(n) if n.d == 1 && n.n > 1 => Some(n.n),
                _ => None,
            },
            _ => None,
        };
        let mut new = left.map(&|e| match e {
            e if e == *part => u.clone(),
            Pow(a, n) if *a == x => match (&*n, power) {
                (Num(m), Some(k)) if m.d == 1 && m.n % k == 0 => pow(u.clone(), Rat::whole(m.n / k)),
                _ => Pow(a, n),
            },
            e => e,
        });
        if new.has(self.x) {
            let (a, b) = linear(self, part)?;
            new = new.put(self.x, &frac(Sum(vec![u.clone(), neg(b)]), a));
        }
        if !new.has(letter) {
            return None;
        }
        let inner = Algebra { x: letter, decimals: self.decimals };
        let taken = self.s.taken.len();
        self.s.taken.push(letter.into());
        let within = Integrator { algebra: inner, s: &mut *self.s };
        let new = within.tidy(&new)?;
        let old = new.put(letter, part);
        let done = (|| {
            let lines = vec![
                format!("{letter}={}", self.text(part)),
                format!("diff({letter},{})={}", self.x, self.text(&slope)),
                inner.text(&int(&new)),
            ];
            self.s.checks.push(format!("(diff({},{})-({}))", self.text(part), self.x, self.text(&slope)));
            self.check(e, &num(0), &Prod(vec![old, slope.clone()]));
            self.step(tr!("Substitution: {0}", format!("d{letter} = {letter}′ d{}", self.x)), lines)?;
            Integrator { algebra: inner, s: &mut *self.s }.integrate(&new, depth + 1)
        })();
        self.s.taken.truncate(taken);
        let done = self.tidy(&done?.put(letter, part))?;
        let line = self.line(e, &done);
        self.step(tr!("Put {0} back in", format!("{letter} = {}", self.text(part).replace('*', "·"))), vec![line])?;
        Some(done)
    }

    /// Quotients of polynomials.
    fn fraction(&mut self, e: &E, factors: &[(E, Rat)], depth: usize) -> Option<E> {
        let side = |up: bool| {
            let powers = factors.iter().filter(|(_, n)| (n.n > 0) == up).map(|(b, n)| (b.clone(), n.abs())).collect();
            Factors { number: ONE, powers }.build(self.x)
        };
        let (top, bottom) = (side(true)?, side(false)?);
        let (mut a, b) = (top.poly(self.x)?, bottom.poly(self.x)?);
        if b.len() < 2 {
            return None;
        }
        let write = |p: &[Rat]| {
            let all = (0..p.len()).rev().filter(|k| p[*k] != ZERO);
            self.add(all.map(|k| self.mul(vec![Num(p[k]), pow(self.var(), Rat::whole(k as i128))])).collect::<Option<_>>()?)
        };
        if a.len() >= b.len() {
            let mut whole = vec![ZERO; a.len() - b.len() + 1];
            for k in (0..whole.len()).rev() {
                let q = a[k + b.len() - 1].div(b[b.len() - 1])?;
                whole[k] = q;
                for (i, c) in b.iter().enumerate() {
                    a[k + i] = a[k + i].add(c.mul(q)?.neg())?;
                }
            }
            a.truncate(b.len() - 1);
            let mut terms = match write(&whole)? {
                Sum(all) => all,
                one => vec![one],
            };
            if a.iter().any(|c| *c != ZERO) {
                terms.push(self.mul(vec![frac(write(&a)?, bottom)])?);
            }
            return self.same(e, Sum(terms), tr!("Divide the polynomials"), depth);
        }
        // Two different rational zeros below.
        if b.len() != 3 {
            return None;
        }
        let d = b[1].mul(b[1])?.add(b[0].mul(b[2])?.mul(Rat::whole(-4))?)?;
        let (root, 1) = square_root(d).filter(|_| d.n > 0)? else { return None };
        let under = b[2].mul(Rat::whole(2))?;
        let zeros = [b[1].neg().add(root)?.div(under)?, b[1].neg().add(root.neg())?.div(under)?];
        let at = |x: Rat| a.iter().rev().try_fold(ZERO, |sum, c| sum.mul(x)?.add(*c));
        let mut terms = Vec::new();
        for (r, other) in [(zeros[0], zeros[1]), (zeros[1], zeros[0])] {
            let c = at(r)?.div(b[2].mul(r.add(other.neg())?)?)?;
            terms.push(self.mul(vec![frac(Num(c), self.add(vec![self.var(), Num(r.neg())])?)])?);
        }
        terms.retain(|t| *t != num(0));
        self.same(e, Sum(terms), tr!("Split into partial fractions"), depth)
    }

    fn by_parts(&mut self, e: &E, factors: &[(E, Rat)], depth: usize) -> Option<E> {
        let (simple, other): (Vec<_>, Vec<_>) = factors.iter().cloned().partition(|(b, n)| {
            *b == self.var() || matches!(b, Sum(_)) && n.d == 1 && n.n > 0 && b.poly(self.x).is_some()
        });
        let [(base, n)] = &other[..] else { return None };
        let simple = Factors { number: ONE, powers: simple }.build(self.x)?;
        let other = pow(base.clone(), *n);
        let grows = match base {
            Fun("ln", _) => n.d == 1 && n.n > 0,
            Fun("atan" | "asin" | "acos", _) => *n == ONE,
            _ => false,
        };
        // `u` gets simpler by differentiating it.
        let (u, dv) = if grows {
            (other, simple)
        } else {
            let p = simple.poly(self.x).filter(|p| p.len() > 1)?;
            if p.len() > 5 {
                return None;
            }
            (simple, other)
        };
        // Sums are fine for v, if every term is known.
        let v = match self.expanded(&dv)? {
            Sum(all) => {
                let each = all.iter().map(|t| match t {
                    Neg(t) => self.known(t).and_then(|k| self.mul(vec![num(-1), k.0])),
                    t => self.known(t).map(|k| k.0),
                });
                self.add(each.collect::<Option<_>>()?)?
            }
            one => self.known(&one)?.0,
        };
        let du = derivative(self.algebra, &u)?;
        let rest = self.mul(vec![du.clone(), v.clone()])?;
        let first = self.mul(vec![u.clone(), v.clone()])?;
        let prime = |e: &E| self.text(e);
        let lines = vec![
            format!("u={},v'={}", prime(&u), prime(&dv)),
            format!("u'={},v={}", prime(&du), prime(&v)),
            match &rest {
                Neg(r) => self.text(&Sum(vec![first.clone(), int(r)])),
                r => self.text(&Sum(vec![first.clone(), neg(int(r))])),
            },
        ];
        self.check(e, &first, &neg(rest.clone()));
        self.step(tr!("Integration by parts: {0}", format!("∫ u·v′ d{0} = u·v − ∫ u′·v d{0}", self.x)), lines)?;
        let (sign, rest) = match rest {
            Neg(r) => (1, *r),
            r => (-1, r),
        };
        let done = self.integrate(&rest, depth + 1)?;
        let last = self.spread(&num(sign), &done)?;
        self.add(vec![first, last])
    }

    fn expanded(&self, e: &E) -> Option<E> {
        match e.poly(self.x) {
            Some(p) if !matches!(e, Pow(..)) => {
                let all = (0..p.len()).rev().filter(|k| p[*k] != ZERO);
                self.add(all.map(|k| self.mul(vec![Num(p[k]), pow(self.var(), Rat::whole(k as i128))])).collect::<Option<_>>()?)
            }
            _ => Some(e.clone()),
        }
    }
}

fn value(e: &E, algebra: Algebra) -> Option<f64> {
    let f = compile(&algebra.text(e), &Definitions::new()).ok()?;
    Some(f.value(0.0)).filter(|v| v.is_finite())
}

/// The integral as a number, or `None` where the function has gaps.
fn numeric(e: &E, algebra: Algebra, from: f64, to: f64) -> Option<f64> {
    // The compiler's variable is always `x`.
    let e = e.put(algebra.x, &Name("x".into()));
    let f = compile(&Algebra { x: "x", ..algebra }.text(&e), &Definitions::new()).ok()?;
    // Open at both ends, for functions such as 1/√x.
    let point = |t: f64| {
        // Bunches the points at the ends, where such functions grow.
        let s = t * t * t * (t * (6.0 * t - 15.0) + 10.0);
        let weight = 30.0 * t * t * (1.0 - t) * (1.0 - t);
        f.value(from + (to - from) * s) * weight
    };
    let sums = |n: usize| {
        let values = (0..n).map(|k| point((k as f64 + 0.5) / n as f64));
        let (sum, size) = values.fold((0.0, 0.0), |(s, a), v| (s + v, a + v.abs()));
        (sum / n as f64, size / n as f64)
    };
    // At a pole both sides may cancel out, but the area grows with every
    // additional point.
    let ((_, rough), (sum, fine)) = (sums(1001), sums(4000));
    let steady = (rough - fine).abs() <= 1e-3 * (1.0 + fine);
    Some(sum * (to - from)).filter(|v| v.is_finite() && steady)
}

/// Steps for `integrate(x*e^x,x)` or `integrate(x^2,x,0,1)`, calculated after
/// `setup` with the result `exact`.
pub fn integrate(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let input = input.trim();
    let inner = input.strip_prefix("integrate(").or_else(|| input.strip_prefix("int("))?.strip_suffix(')')?;
    let (body, x, limits) = match split_items(inner)[..] {
        [body] => (body.trim(), "x", None),
        [body, x] => (body.trim(), x.trim(), None),
        [body, x, a, b] => (body.trim(), x.trim(), Some((a.trim(), b.trim()))),
        _ => return None,
    };
    let known = known(setup);
    if is_reserved(x) || names(x) != [x] || !without_values_of(x, &known) {
        return None;
    }
    let mut reader = Reader { x, known: &known, filled_in: false, angles: false, work: 0 };
    let e = reader.read(&parse(body).ok()?, &BTreeMap::new(), 0)?;
    let filled_in = reader.filled_in;
    let limits = match limits {
        None => None,
        Some((a, b)) => {
            let mut read = |t: &str| reader.read(&parse(t).ok()?, &BTreeMap::new(), 0).filter(|e| !e.has(x));
            Some((read(a)?, read(b)?))
        }
    };
    if reader.angles && setup.iter().any(|s| s == DEGREES) {
        return None;
    }
    let algebra = Algebra { x, decimals: body.contains('.') };
    let equation = match input.starts_with("int(") {
        true => format!("integrate({inner})"),
        false => input.to_string(),
    };
    let equation = if limits.is_none() { format!("integrate({body},{x})") } else { equation };
    let text = algebra.text(&e);
    let mut taken = names(&text);
    // These would be mistaken for the letters of the rules.
    if ["u", "v", "C"].iter().any(|l| taken.iter().any(|t| t == l)) {
        return None;
    }
    taken.push(x.into());
    let mut shared = Shared { steps: Vec::new(), checks: Vec::new(), tries: 0, taken };
    shared.checks.push(format!("(({body})-({text}))"));
    if filled_in {
        shared.steps.push(Step { text: tr!("Put in the definitions"), lines: vec![algebra.text(&int(&e))] });
    }
    let before = shared.steps.len();
    let mut s = Integrator { algebra, s: &mut shared };
    let mut done = s.integrate(&e, 0)?;
    if text.contains("sqrt") {
        done = done.map(&|e| match e {
            Pow(a, n) if matches!(*n, Num(Rat { n: 1, d: 2 })) => Fun("sqrt", a),
            e => e,
        });
    }
    s.check(&e, &done, &num(0));
    let found = algebra.text(&done);
    let steps = shared.steps.len() - before;
    let Some((a, b)) = limits else {
        let found = format!("{found}+C");
        let last = shared.steps.last().and_then(|s| s.lines.last());
        let complete = last.is_some_and(|l| l.ends_with(&format!("={}", algebra.text(&done))));
        let text = if steps > 1 && !complete {
            tr!("Put everything together. Any constant C can be added, because its derivative is 0")
        } else {
            tr!("Any constant C can be added, because its derivative is 0")
        };
        shared.steps.push(Step { text, lines: vec![found.clone()] });
        let answer = Answer { exact: found, approx: None };
        return Some(Worked::formula(equation, tr!("Integral"), shared.steps, vec![answer], shared.checks));
    };
    // A pole between the limits makes `F(b) − F(a)` wrong.
    let (from, to) = (value(&a, algebra)?, value(&b, algebra)?);
    let (at_a, at_b) = (done.put(x, &a), done.put(x, &b));
    let difference = value(&at_b, algebra)? - value(&at_a, algebra)?;
    let area = numeric(&e, algebra, from, to)?;
    if (area - difference).abs() > 1e-5 * (1.0 + difference.abs()) {
        return None;
    }
    if steps > 1 {
        shared.steps.push(Step { text: tr!("Put everything together and simplify"), lines: vec![format!("F({x})={found}")] });
    }
    let line = format!("{}-({})", algebra.text(&at_b), algebra.text(&at_a));
    shared.checks.push(format!("({line}-({exact}))"));
    shared.steps.push(Step { text: tr!("Put in the limits: {0}", "F(b) − F(a)"), lines: vec![line] });
    let approx = format_number(difference, 7);
    let answer = Answer { approx: (approx != exact).then_some(approx), exact: exact.into() };
    Some(Worked::formula(equation, tr!("Integral"), shared.steps, vec![answer], shared.checks))
}
