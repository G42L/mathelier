//! Derivatives step by step: which rule applies, and what it leads to. As with
//! equations, the CAS checks every line, see [`crate::steps`].

use crate::document::split_items;
use crate::eval::{about_angles, is_reserved};
use crate::parse::{names, parse, Ast, Op};
use crate::steps::{known, without_values_of, Answer, Known, Rat, Step, Worked, ONE, ZERO};
use cas_core::DEGREES;
use std::collections::BTreeMap;

const MAX_STEPS: usize = 24;
const MAX_ORDER: usize = 3;
const MAX_DEPTH: usize = 60;
const MAX_LINE: usize = 500;
/// For functions that call each other over and over.
const MAX_WORK: usize = 2_000;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum E {
    Num(Rat),
    Name(String),
    Neg(Box<E>),
    Sum(Vec<E>),
    Prod(Vec<E>),
    Frac(Box<E>, Box<E>),
    Pow(Box<E>, Box<E>),
    Fun(&'static str, Box<E>),
    /// A derivative that is still to be worked out.
    Diff(Box<E>),
    /// The same for an integral.
    Int(Box<E>),
}

use E::{Diff, Frac, Fun, Int, Name, Neg, Num, Pow, Prod, Sum};

/// Giac's names, the rule for `x` itself (written `#`) and that for `u`.
const RULES: &[(&[&str], &str, &str)] = &[
    (&["sin"], "(sin #)′ = cos #", "(sin u)′ = cos u · u′"),
    (&["cos"], "(cos #)′ = −sin #", "(cos u)′ = −sin u · u′"),
    (&["tan"], "(tan #)′ = 1 + tan² #", "(tan u)′ = (1 + tan² u) · u′"),
    (&["cot"], "(cot #)′ = −(1 + cot² #)", "(cot u)′ = −(1 + cot² u) · u′"),
    (&["asin", "arcsin"], "(arcsin #)′ = 1 / √(1 − #²)", "(arcsin u)′ = u′ / √(1 − u²)"),
    (&["acos", "arccos"], "(arccos #)′ = −1 / √(1 − #²)", "(arccos u)′ = −u′ / √(1 − u²)"),
    (&["atan", "arctan"], "(arctan #)′ = 1 / (1 + #²)", "(arctan u)′ = u′ / (1 + u²)"),
    (&["sinh"], "(sinh #)′ = cosh #", "(sinh u)′ = cosh u · u′"),
    (&["cosh"], "(cosh #)′ = sinh #", "(cosh u)′ = sinh u · u′"),
    (&["tanh"], "(tanh #)′ = 1 − tanh² #", "(tanh u)′ = (1 − tanh² u) · u′"),
    (&["ln", "log"], "(ln #)′ = 1 / #", "(ln u)′ = u′ / u"),
    (&["log10"], "(log₁₀ #)′ = 1 / (# · ln 10)", "(log₁₀ u)′ = u′ / (u · ln 10)"),
    (&["sqrt"], "(√#)′ = 1 / (2√#)", "(√u)′ = u′ / (2√u)"),
];

pub(crate) fn num(n: i128) -> E {
    Num(Rat::whole(n))
}

pub(crate) fn pow(base: E, exponent: Rat) -> E {
    if exponent == ONE { base } else { Pow(Box::new(base), Box::new(Num(exponent))) }
}

pub(crate) fn frac(a: E, b: E) -> E {
    Frac(Box::new(a), Box::new(b))
}

pub(crate) fn diff(e: &E) -> E {
    Diff(Box::new(e.clone()))
}

pub(crate) fn is_e(e: &E) -> bool {
    matches!(e, Name(n) if n == "e")
}

/// The factors of a product, sorted out: a number, and powers.
#[derive(Debug)]
pub(crate) struct Factors {
    pub number: Rat,
    pub powers: Vec<(E, Rat)>,
}

impl Factors {
    pub fn of(e: &E) -> Option<Factors> {
        let mut f = Factors { number: ONE, powers: Vec::new() };
        f.push(e, ONE)?;
        f.powers.retain(|(_, n)| *n != ZERO);
        Some(f)
    }

    /// Multiplies with `e` to the power of `n`, which is a whole number for
    /// anything that is taken apart.
    pub fn push(&mut self, e: &E, n: Rat) -> Option<()> {
        let whole = n.d == 1;
        match e {
            Num(r) if whole && n.n.abs() <= 12 => {
                for _ in 0..n.n.abs() {
                    self.number = if n.n > 0 { self.number.mul(*r)? } else { self.number.div(*r)? };
                }
            }
            Neg(a) if whole => {
                if n.n % 2 != 0 {
                    self.number = self.number.neg();
                }
                self.push(a, n)?;
            }
            Prod(all) if whole => {
                for a in all {
                    self.push(a, n)?;
                }
            }
            Frac(a, b) if whole => {
                self.push(a, n)?;
                self.push(b, n.neg())?;
            }
            Pow(a, b) if whole && matches!(**b, Num(_)) => {
                let Num(b) = **b else { return None };
                self.push(a, b.mul(n)?)?;
            }
            _ => match self.powers.iter_mut().find(|(base, _)| base == e) {
                Some((_, m)) => *m = m.add(n)?,
                None => self.powers.push((e.clone(), n)),
            },
        }
        Some(())
    }

    /// Written down as people do: numbers, letters, sums, functions.
    pub fn build(mut self, x: &str) -> Option<E> {
        // √u · √u
        for i in 0..self.powers.len() {
            if let (Fun("sqrt", u), n) = self.powers[i].clone() {
                if n.d == 1 && n.n != 0 && n.n % 2 == 0 {
                    self.powers[i].1 = ZERO;
                    self.push(&u, Rat::new(n.n / 2, 1)?)?;
                }
            }
        }
        self.powers.retain(|(_, n)| *n != ZERO);
        if self.number == ZERO {
            return Some(num(0));
        }
        self.powers.sort_by_key(|(e, _)| match e {
            Diff(_) | Int(_) => 5,
            e if !e.has(x) => 0,
            Name(_) => 1,
            Sum(_) => 2,
            _ => 3,
        });
        let side = |up: bool, n: i128| -> Option<E> {
            let mut all: Vec<E> = Vec::new();
            for (e, p) in self.powers.iter().filter(|(_, p)| (p.n > 0) == up) {
                all.push(pow(e.clone(), p.abs()));
            }
            if n != 1 {
                all.insert(0, num(n));
            }
            Some(match all.len() {
                0 => num(1),
                1 => all.remove(0),
                _ => Prod(all),
            })
        };
        let (top, bottom) = (side(true, self.number.n.abs())?, side(false, self.number.d)?);
        let e = match (&top, &bottom) {
            (_, b) if *b == num(1) => top,
            (Num(a), Num(b)) => Num(a.div(*b)?),
            _ => frac(top, bottom),
        };
        Some(if self.number.n < 0 { Neg(Box::new(e)) } else { e })
    }
}

impl E {
    pub fn has(&self, x: &str) -> bool {
        match self {
            Num(_) => false,
            Name(n) => n == x,
            Neg(a) | Fun(_, a) | Diff(a) | Int(a) => a.has(x),
            Sum(all) | Prod(all) => all.iter().any(|a| a.has(x)),
            Frac(a, b) | Pow(a, b) => a.has(x) || b.has(x),
        }
    }

    /// 1 for sums, 2 for products, 3 for powers, 4 for the rest.
    fn level(&self) -> u8 {
        match self {
            Sum(_) | Neg(_) => 1,
            Num(r) if r.n < 0 => 1,
            Num(r) if r.d != 1 => 2,
            Prod(_) | Frac(..) => 2,
            Pow(..) => 3,
            _ => 4,
        }
    }

    pub fn text(&self, x: &str, decimals: bool) -> String {
        let of = |e: &E| e.text(x, decimals);
        let at_least = |e: &E, level: u8| if e.level() < level { format!("({})", of(e)) } else { of(e) };
        match self {
            Num(r) if r.n < 0 && r.d != 1 && !decimals => format!("-({})", r.neg().text(false)),
            Num(r) => r.text(decimals),
            Name(n) => n.clone(),
            // The minus in front of the fraction, not in it.
            Neg(a) if matches!(**a, Frac(..)) => format!("-({})", of(a)),
            Neg(a) => format!("-{}", at_least(a, 2)),
            Sum(all) => {
                let mut out = String::new();
                for a in all {
                    match a {
                        Neg(_) => out.push_str(&of(a)),
                        a => {
                            let text = of(a);
                            if !out.is_empty() && !text.starts_with('-') {
                                out.push('+');
                            }
                            out.push_str(&text);
                        }
                    }
                }
                out
            }
            Prod(all) => {
                let part = |(i, a): (usize, &E)| match a {
                    Frac(..) if i > 0 => format!("({})", of(a)),
                    a => at_least(a, 2),
                };
                all.iter().enumerate().map(part).collect::<Vec<_>>().join("*")
            }
            Frac(a, b) => format!("{}/{}", at_least(a, 2), at_least(b, 3)),
            Pow(a, b) => format!("{}^{}", at_least(a, 4), at_least(b, 4)),
            Fun(name, a) => format!("{name}({})", of(a)),
            Diff(a) => format!("diff({},{x})", of(a)),
            Int(a) => format!("integrate({},{x})", of(a)),
        }
    }

    /// Coefficients, if this is a polynomial with fractions.
    pub fn poly(&self, x: &str) -> Option<Vec<Rat>> {
        let add = |mut a: Vec<Rat>, b: Vec<Rat>| {
            a.resize(a.len().max(b.len()), ZERO);
            for (a, b) in a.iter_mut().zip(b) {
                *a = a.add(b)?;
            }
            Some(a)
        };
        let mul = |a: &[Rat], b: &[Rat]| {
            let mut out = vec![ZERO; (a.len() + b.len()).saturating_sub(1)];
            for (i, a) in a.iter().enumerate() {
                for (k, b) in b.iter().enumerate() {
                    out[i + k] = out[i + k].add(a.mul(*b)?)?;
                }
            }
            (out.len() <= 9).then_some(out)
        };
        match self {
            Num(r) => Some(vec![*r]),
            Name(n) if n == x => Some(vec![ZERO, ONE]),
            Neg(a) => mul(&a.poly(x)?, &[Rat::whole(-1)]),
            Sum(all) => all.iter().try_fold(Vec::new(), |sum, a| add(sum, a.poly(x)?)),
            Prod(all) => all.iter().try_fold(vec![ONE], |p, a| mul(&p, &a.poly(x)?)),
            Frac(a, b) => match **b {
                Num(b) => mul(&a.poly(x)?, &[ONE.div(b)?]),
                _ => None,
            },
            Pow(a, n) => match **n {
                Num(n) if n.d == 1 && (1..9).contains(&n.n) => {
                    let a = a.poly(x)?;
                    (0..n.n).try_fold(vec![ONE], |p, _| mul(&p, &a))
                }
                _ => None,
            },
            _ => None,
        }
    }
}

/// Puts formulas together, tidily.
#[derive(Clone, Copy)]
pub(crate) struct Algebra<'a> {
    pub x: &'a str,
    pub decimals: bool,
}

impl Algebra<'_> {
    pub fn text(&self, e: &E) -> String {
        e.text(self.x, self.decimals)
    }

    pub fn mul(&self, all: Vec<E>) -> Option<E> {
        Factors::of(&Prod(all))?.build(self.x)
    }

    pub fn add(&self, all: Vec<E>) -> Option<E> {
        let mut terms = Vec::new();
        let mut number = ZERO;
        let mut queue: Vec<E> = all.into_iter().rev().collect();
        while let Some(e) = queue.pop() {
            match e {
                Num(r) => number = number.add(r)?,
                Sum(all) => queue.extend(all.into_iter().rev()),
                Neg(a) => match *a {
                    Num(r) => number = number.add(r.neg())?,
                    Neg(a) => queue.push(*a),
                    Sum(all) => queue.extend(all.into_iter().rev().map(|a| Neg(Box::new(a)))),
                    a => terms.push(Neg(Box::new(a))),
                },
                e => terms.push(e),
            }
        }
        if number != ZERO || terms.is_empty() {
            terms.push(if number.n < 0 && !terms.is_empty() { Neg(Box::new(Num(number.neg()))) } else { Num(number) });
        }
        let sum = if terms.len() == 1 { terms.remove(0) } else { Sum(terms) };
        // `2x·(x+1) + x²` is `3x² + 2x`.
        if let (Sum(_), Some(p)) = (&sum, sum.poly(self.x)) {
            let mut terms = Vec::new();
            for (n, c) in p.iter().enumerate().rev().filter(|(_, c)| **c != ZERO) {
                terms.push(self.mul(vec![Num(*c), pow(Name(self.x.into()), Rat::whole(n as i128))])?);
            }
            let fewer = matches!(&sum, Sum(all) if terms.len() < all.len());
            let short = match terms.len() {
                0 => num(0),
                1 => terms.remove(0),
                _ => Sum(terms),
            };
            if fewer || self.text(&short).len() < self.text(&sum).len() {
                return Some(short);
            }
        }
        Some(sum)
    }

    /// `c·x^n` as `c` and `n`; also constants, with `n = 0`.
    pub fn single(&self, e: &E) -> Option<(E, Rat)> {
        if !e.has(self.x) {
            return Some((e.clone(), ZERO));
        }
        let f = Factors::of(e)?;
        let at = f.powers.iter().position(|(b, _)| *b == Name(self.x.into()))?;
        if f.powers.iter().enumerate().any(|(i, (b, _))| i != at && b.has(self.x)) {
            return None;
        }
        let n = f.powers[at].1;
        let rest = Factors { number: f.number, powers: f.powers.into_iter().filter(|(b, _)| !b.has(self.x)).collect() };
        Some((rest.build(self.x)?, n))
    }
}

struct Deriver<'a> {
    x: &'a str,
    algebra: Algebra<'a>,
    steps: Vec<Step>,
    checks: Vec<String>,
    /// What has been shown already.
    done: Vec<(E, E)>,
}

impl<'a> std::ops::Deref for Deriver<'a> {
    type Target = Algebra<'a>;

    fn deref(&self) -> &Algebra<'a> {
        &self.algebra
    }
}

impl Deriver<'_> {
    /// The derivative of a sum of such terms, and whether it is a straight line.
    fn basic(&self, e: &E) -> Option<(E, bool)> {
        let terms = match e {
            Sum(all) => all.clone(),
            e => vec![e.clone()],
        };
        let mut straight = true;
        let mut out = Vec::new();
        for t in &terms {
            let (c, n) = self.single(t)?;
            straight &= n == ZERO || n == ONE;
            let less = n.add(Rat::whole(-1))?;
            let x = Name(self.x.into());
            let power = if less == ZERO { num(1) } else { pow(x, less) };
            out.push(self.mul(vec![Num(n), c, power])?);
        }
        Some((self.add(out)?, straight))
    }

    fn step(&mut self, text: String, lines: Vec<String>) -> Option<()> {
        if self.steps.len() >= MAX_STEPS || lines.iter().any(|l| l.len() > MAX_LINE) {
            return None;
        }
        self.steps.push(Step { text, lines });
        Some(())
    }

    /// Only the right side of that: with both, long rules leave the screen.
    fn is(&mut self, e: &E, is: &E) -> String {
        self.equal(e, is);
        self.text(is)
    }

    /// `(a + b/c) / d` as `(a·c + b) / (c·d)`.
    fn single_fraction(&self, above: E, below: E) -> Option<E> {
        let Sum(terms) = &above else { return self.mul(vec![frac(above, below)]) };
        let mut common: Vec<(E, Rat)> = Vec::new();
        let mut number = 1i128;
        for t in terms {
            let f = Factors::of(t)?;
            number = Rat::new(1, number)?.common(f.number)?;
            for (e, n) in f.powers.into_iter().filter(|(_, n)| n.n < 0) {
                match common.iter_mut().find(|(c, _)| *c == e) {
                    Some((_, m)) if m.value() < -n.value() => *m = n.neg(),
                    Some(_) => {}
                    None => common.push((e, n.neg())),
                }
            }
        }
        if common.is_empty() {
            return self.mul(vec![frac(above, below)]);
        }
        let common = Factors { number: Rat::whole(number), powers: common }.build(self.x)?;
        let terms = terms.iter().map(|t| self.mul(vec![t.clone(), common.clone()])).collect::<Option<Vec<_>>>()?;
        self.mul(vec![frac(self.add(terms)?, Prod(vec![below, common]))])
    }

    /// `(…)′ = …`
    fn equal(&mut self, e: &E, is: &E) -> String {
        let (left, right) = (self.text(&diff(e)), self.text(is));
        self.checks.push(format!("(({left})-({right}))"));
        format!("{left}={right}")
    }

    fn where_u(&self, u: &E, v: Option<&E>) -> String {
        match v {
            Some(v) => format!("u={},v={}", self.text(u), self.text(v)),
            None => format!("u={}", self.text(u)),
        }
    }

    /// The derivatives of several parts, the simple ones in one step.
    fn parts(&mut self, all: &[E]) -> Option<Vec<E>> {
        let mut lines = Vec::new();
        let mut all_straight = true;
        for e in all {
            if !e.has(self.x) || self.done.iter().any(|(d, _)| d == e) {
                continue;
            }
            if let Some((is, straight)) = self.basic(e) {
                all_straight &= straight;
                lines.push(self.equal(e, &is));
                self.done.push((e.clone(), is));
            }
        }
        if !lines.is_empty() {
            let text = if all_straight {
                tr!("The derivative of c·{0} is c, and that of a constant is 0", self.x)
            } else {
                tr!("Power rule: {0}", format!("({0}^n)′ = n·{0}^(n−1)", self.x))
            };
            self.step(text, lines)?;
        }
        all.iter().map(|e| self.derive(e)).collect()
    }

    fn derive(&mut self, e: &E) -> Option<E> {
        if !e.has(self.x) {
            return Some(num(0));
        }
        if let Some((_, is)) = self.done.iter().find(|(d, _)| d == e) {
            return Some(is.clone());
        }
        let is = match e {
            Neg(a) => {
                let is = self.derive(a)?;
                self.mul(vec![num(-1), is])?
            }
            // Sums of simple terms are only taken apart at the top.
            Sum(all) if self.steps.is_empty() || self.basic(e).is_none() => self.sum(e, all)?,
            e if self.basic(e).is_some() => return self.parts(std::slice::from_ref(e))?.pop(),
            e => self.product(e)?,
        };
        self.done.push((e.clone(), is.clone()));
        Some(is)
    }

    fn sum(&mut self, e: &E, all: &[E]) -> Option<E> {
        // Constants vanish without a word of their own.
        let inner = |t: &E| match t {
            Neg(a) => (**a).clone(),
            t => t.clone(),
        };
        let kept: Vec<&E> = all.iter().filter(|t| t.has(self.x)).collect();
        let line = kept
            .iter()
            .map(|t| if matches!(t, Neg(_)) { Neg(Box::new(diff(&inner(t)))) } else { diff(t) })
            .collect::<Vec<_>>();
        let line = if line.len() == 1 { line[0].clone() } else { Sum(line) };
        let line = self.equal(e, &line);
        let text = if kept.len() == all.len() {
            tr!("Differentiate each term on its own")
        } else {
            tr!("Differentiate each term on its own; a constant has the derivative 0")
        };
        self.step(text, vec![line])?;
        let terms: Vec<E> = kept.iter().map(|t| inner(t)).collect();
        let done = self.parts(&terms)?;
        let signed = kept.iter().zip(done).map(|(t, d)| {
            if matches!(t, Neg(_)) { self.mul(vec![num(-1), d]) } else { Some(d) }
        });
        let signed = signed.collect::<Option<Vec<_>>>()?;
        self.add(signed)
    }

    /// Products, quotients, powers and functions.
    fn product(&mut self, e: &E) -> Option<E> {
        let f = Factors::of(e)?;
        let (inside, outside): (Vec<_>, Vec<_>) = f.powers.into_iter().partition(|(b, _)| b.has(self.x));
        let constant = Factors { number: f.number, powers: outside }.build(self.x)?;
        let build = |powers: Vec<(E, Rat)>| Factors { number: ONE, powers }.build(self.x);
        if constant != num(1) {
            let rest = build(inside)?;
            if constant != num(-1) {
                let line = match &constant {
                    Neg(c) => Neg(Box::new(Prod(vec![(**c).clone(), diff(&rest)]))),
                    c => Prod(vec![c.clone(), diff(&rest)]),
                };
                let line = self.equal(e, &line);
                self.step(tr!("A constant factor stays: {0}", "(c·u)′ = c·u′"), vec![line])?;
            }
            let is = self.derive(&rest)?;
            return self.mul(vec![constant, is]);
        }
        if inside.is_empty() {
            // Such as x/x.
            return None;
        }
        if inside.len() == 1 {
            let (base, n) = inside.into_iter().next()?;
            return self.power(e, base, n);
        }
        let (top, bottom): (Vec<_>, Vec<_>) = inside.into_iter().partition(|(_, n)| n.n > 0);
        if bottom.is_empty() {
            let mut top = top;
            let rest = top.split_off(1);
            let (u, v) = (build(top)?, build(rest)?);
            let line = Sum(vec![Prod(vec![diff(&u), v.clone()]), Prod(vec![u.clone(), diff(&v)])]);
            let line = self.is(e, &line);
            self.step(tr!("Product rule: {0}", "(u·v)′ = u′·v + u·v′"), vec![self.where_u(&u, Some(&v)), line])?;
            let d = self.parts(&[u.clone(), v.clone()])?;
            let (a, b) = (self.mul(vec![d[0].clone(), v])?, self.mul(vec![u, d[1].clone()])?);
            return self.add(vec![a, b]);
        }
        let v = build(bottom.into_iter().map(|(b, n)| (b, n.neg())).collect())?;
        let square = self.mul(vec![v.clone(), v.clone()])?;
        if top.is_empty() {
            return self.reciprocal(e, v, square);
        }
        let u = build(top)?;
        let above = Sum(vec![Prod(vec![diff(&u), v.clone()]), Neg(Box::new(Prod(vec![u.clone(), diff(&v)])))]);
        let line = self.is(e, &frac(above, square.clone()));
        self.step(tr!("Quotient rule: {0}", "(u / v)′ = (u′·v − u·v′) / v²"), vec![self.where_u(&u, Some(&v)), line])?;
        let d = self.parts(&[u.clone(), v.clone()])?;
        let (a, b) = (self.mul(vec![d[0].clone(), v])?, self.mul(vec![num(-1), u, d[1].clone()])?);
        let above = self.add(vec![a, b])?;
        self.single_fraction(above, square)
    }

    fn reciprocal(&mut self, e: &E, v: E, square: E) -> Option<E> {
        let line = self.is(e, &Neg(Box::new(frac(diff(&v), square.clone()))));
        self.step(tr!("Reciprocal rule: {0}", "(1 / v)′ = −v′ / v²"), vec![format!("v={}", self.text(&v)), line])?;
        let d = self.parts(&[v])?.pop()?;
        self.mul(vec![num(-1), frac(d, square)])
    }

    /// `base^n`, where a sum, a function or a power is the base.
    fn power(&mut self, e: &E, base: E, n: Rat) -> Option<E> {
        if n == Rat::whole(-1) {
            let square = pow(base.clone(), Rat::whole(2));
            return self.reciprocal(e, base, square);
        }
        if n != ONE {
            let outer = self.mul(vec![Num(n), pow(base.clone(), n.add(Rat::whole(-1))?)])?;
            return self.chain(e, base, outer, "", "(u^n)′ = n·u^(n−1)·u′");
        }
        match &base {
            Sum(_) => self.derive(&base),
            Fun(name, u) => {
                let (_, direct, chained) = RULES.iter().find(|(names, ..)| names[0] == *name)?;
                let outer = self.outer(name, u)?;
                self.chain(e, (**u).clone(), outer, direct, chained)
            }
            Pow(a, u) if !a.has(self.x) => {
                let (outer, direct, chained) = if is_e(a) {
                    (base.clone(), "(e^#)′ = e^#", "(e^u)′ = e^u · u′")
                } else {
                    let ln = Fun("ln", a.clone());
                    (self.mul(vec![ln, base.clone()])?, "(a^#)′ = ln a · a^#", "(a^u)′ = ln a · a^u · u′")
                };
                self.chain(e, (**u).clone(), outer, direct, chained)
            }
            Pow(u, n) if !n.has(self.x) => {
                let less = self.add(vec![(**n).clone(), num(-1)])?;
                let outer = self.mul(vec![(**n).clone(), Pow(u.clone(), Box::new(less))])?;
                self.chain(e, (**u).clone(), outer, "(#^n)′ = n·#^(n−1)", "(u^n)′ = n·u^(n−1)·u′")
            }
            Pow(a, n) => {
                let inside = self.mul(vec![(**n).clone(), Fun("ln", a.clone())])?;
                let written = Pow(Box::new(Name("e".into())), Box::new(inside.clone()));
                let (l, r) = (self.text(&base), self.text(&written));
                self.checks.push(format!("(ln({l})-({}))", self.text(&inside)));
                self.step(tr!("Write the power with e: {0}", "u^v = e^(v · ln u)"), vec![format!("{l}={r}")])?;
                self.derive(&written)?;
                let d = self.derive(&inside)?;
                self.mul(vec![base.clone(), d])
            }
            _ => None,
        }
    }

    /// `outer` is the derivative of `e` if `u` were the variable.
    fn chain(&mut self, e: &E, u: E, outer: E, direct: &str, chained: &str) -> Option<E> {
        if u == Name(self.x.into()) {
            let line = self.equal(e, &outer);
            self.step(tr!("Use {0}", direct.replace('#', self.x)), vec![line])?;
            return Some(outer);
        }
        let line = self.mul(vec![outer.clone(), diff(&u)])?;
        let line = self.equal(e, &line);
        self.step(tr!("Chain rule: {0}", chained), vec![self.where_u(&u, None), line])?;
        let d = self.parts(&[u])?.pop()?;
        self.mul(vec![outer, d])
    }

    fn outer(&self, name: &str, u: &E) -> Option<E> {
        let f = |name: &'static str| Fun(name, Box::new(u.clone()));
        let square = |e: E| self.mul(vec![e.clone(), e]);
        let sum = |a: E, b: E| Sum(vec![a, b]);
        let minus = |e: E| Neg(Box::new(e));
        let root = |e: E| Fun("sqrt", Box::new(e));
        Some(match name {
            "sin" => f("cos"),
            "cos" => minus(f("sin")),
            "tan" => sum(num(1), square(f("tan"))?),
            "cot" => minus(sum(num(1), square(f("cot"))?)),
            "asin" => frac(num(1), root(sum(num(1), minus(square(u.clone())?)))),
            "acos" => minus(frac(num(1), root(sum(num(1), minus(square(u.clone())?))))),
            "atan" => frac(num(1), sum(num(1), square(u.clone())?)),
            "sinh" => f("cosh"),
            "cosh" => f("sinh"),
            "tanh" => sum(num(1), minus(square(f("tanh"))?)),
            "ln" => self.mul(vec![frac(num(1), u.clone())])?,
            "log10" => self.mul(vec![frac(num(1), Prod(vec![Fun("ln", Box::new(num(10))), u.clone()]))])?,
            "sqrt" => frac(num(1), Prod(vec![num(2), root(u.clone())])),
            _ => return None,
        })
    }
}

/// Reads an expression and fills in what is defined.
pub(crate) struct Reader<'a> {
    pub x: &'a str,
    pub known: &'a Known,
    pub filled_in: bool,
    /// Whether it matters if angles are in degrees.
    pub angles: bool,
    pub work: usize,
}

impl Reader<'_> {
    pub fn read(&mut self, ast: &Ast, given: &BTreeMap<&str, E>, depth: usize) -> Option<E> {
        self.work += 1;
        if depth > MAX_DEPTH || self.work > MAX_WORK {
            return None;
        }
        Some(match ast {
            Ast::Num(v) => Num(Rat::typed(*v)?),
            Ast::Neg(a) => Neg(Box::new(self.read(a, given, depth + 1)?)),
            Ast::Name(name) => {
                if let Some(e) = given.get(name.as_str()) {
                    return Some(e.clone());
                }
                if let Some((params, body)) = self.known.get(name) {
                    self.filled_in = true;
                    return params.is_empty().then(|| self.read(body, &BTreeMap::new(), depth + 6))?;
                }
                if name != self.x && !["pi", "e"].contains(&name.as_str()) && (is_reserved(name) || name.contains('_')) {
                    return None;
                }
                Name(name.clone())
            }
            Ast::Bin(op, a, b) => {
                let (a, b) = (self.read(a, given, depth + 1)?, self.read(b, given, depth + 1)?);
                match op {
                    Op::Add | Op::Sub => {
                        let mut all = match a {
                            Sum(all) => all,
                            a => vec![a],
                        };
                        match (op, b) {
                            (Op::Add, Sum(more)) => all.extend(more),
                            (Op::Add, b) => all.push(b),
                            (_, b) => all.push(Neg(Box::new(b))),
                        }
                        Sum(all)
                    }
                    Op::Mul => match a {
                        Prod(mut all) => {
                            all.push(b);
                            Prod(all)
                        }
                        a => Prod(vec![a, b]),
                    },
                    Op::Div if b != num(0) => frac(a, b),
                    Op::Pow => match b {
                        Neg(b) if matches!(*b, Num(_)) => {
                            let Num(b) = *b else { return None };
                            Pow(Box::new(a), Box::new(Num(b.neg())))
                        }
                        Frac(p, q) => match (*p, *q) {
                            (Num(p), Num(q)) => Pow(Box::new(a), Box::new(Num(p.div(q)?))),
                            (p, q) => Pow(Box::new(a), Box::new(frac(p, q))),
                        },
                        b => Pow(Box::new(a), Box::new(b)),
                    },
                    _ => return None,
                }
            }
            Ast::Call(name, args) => {
                let args = args.iter().map(|a| self.read(a, given, depth + 1)).collect::<Option<Vec<_>>>()?;
                if let Some((params, body)) = self.known.get(name) {
                    if params.len() != args.len() || params.is_empty() {
                        return None;
                    }
                    self.filled_in = true;
                    let given = params.iter().map(String::as_str).zip(args).collect();
                    return self.read(body, &given, depth + 6);
                }
                let [arg] = <[E; 1]>::try_from(args).ok()?;
                self.angles |= about_angles(name);
                if name == "exp" {
                    return Some(Pow(Box::new(Name("e".into())), Box::new(arg)));
                }
                if name == self.x {
                    return Some(Prod(vec![Name(name.clone()), arg]));
                }
                let (names, ..) = RULES.iter().find(|(names, ..)| names.contains(&name.as_str()))?;
                Fun(names[0], Box::new(arg))
            }
            _ => return None,
        })
    }
}

/// The derivative without steps, for the integrator.
pub(crate) fn derivative(algebra: Algebra, e: &E) -> Option<E> {
    Deriver { x: algebra.x, algebra, steps: Vec::new(), checks: Vec::new(), done: Vec::new() }.derive(e)
}

/// `diff(f,x,2)`, `diff(f,x,x)`, `diff(f,x$2)` or `diff(diff(f,x),x)`: the
/// function, the variable and how often.
fn orders(input: &str) -> Option<(&str, &str, usize)> {
    let inner = input.trim().strip_prefix("diff(")?.strip_suffix(')')?;
    let (body, x, times) = match split_items(inner)[..] {
        [body] => (body, "x", 1),
        [body, x] => match x.split_once('$') {
            Some((x, n)) => (body, x, n.trim().parse().ok()?),
            None => (body, x, 1),
        },
        [body, x, n] if n.trim() == x.trim() => (body, x, 2),
        [body, x, n] => (body, x, n.trim().parse().ok()?),
        [body, x, ref more @ ..] if more.iter().all(|m| m.trim() == x.trim()) => (body, x, 1 + more.len()),
        _ => return None,
    };
    let (body, x) = (body.trim(), x.trim());
    match orders(body) {
        Some((inside, y, more)) if y == x => Some((inside, x, times + more)),
        Some(_) => None,
        None => Some((body, x, times)),
    }
}

/// Steps for `diff(x^2*sin(x),x)`, calculated after `setup` with the result
/// `exact`.
pub fn derive(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let (body, x, times) = orders(input)?;
    if !(1..=MAX_ORDER).contains(&times) {
        return None;
    }
    let known = known(setup);
    if is_reserved(x) || names(x) != [x] || !without_values_of(x, &known) {
        return None;
    }
    let mut reader = Reader { x, known: &known, filled_in: false, angles: false, work: 0 };
    let mut e = reader.read(&parse(body).ok()?, &BTreeMap::new(), 0)?;
    if reader.angles && setup.iter().any(|s| s == DEGREES) {
        return None;
    }
    let algebra = Algebra { x, decimals: body.contains('.') };
    let equation = match times {
        1 => format!("diff({body},{x})"),
        // `x$2` is only Giac's way of writing.
        n if input.contains('$') => format!("diff({body},{x},{n})"),
        _ => input.trim().to_string(),
    };
    // `u` in a rule must not be mistaken for a letter of the formula.
    let taken = names(&algebra.text(&e)).iter().any(|n| n == "u" || n == "v");
    let (mut steps, mut checks) = (Vec::new(), Vec::new());
    if reader.filled_in {
        let line = algebra.text(&diff(&e));
        checks.push(format!("((diff({body},{x}))-({line}))"));
        steps.push(Step { text: tr!("Put in the definitions"), lines: vec![line] });
    }
    for time in 1..=times {
        if time > 1 {
            steps.push(Step { text: tr!("Now find the derivative of this result"), lines: vec![algebra.text(&diff(&e))] });
        }
        let mut d = Deriver { x, algebra, steps: Vec::new(), checks: Vec::new(), done: Vec::new() };
        let mut result = if e.has(x) { d.derive(&e)? } else { num(0) };
        if d.steps.is_empty() {
            if time == 1 {
                return None;
            }
            d.step(tr!("The derivative of a constant is 0"), vec!["0".into()])?;
        }
        let shows_u = d.steps.iter().any(|s| s.text.contains('′') && s.lines.iter().any(|l| l.starts_with("u=") || l.starts_with("v=")));
        if shows_u && taken {
            return None;
        }
        if let (Sum(_), Some(p)) = (&result, result.poly(x)) {
            if p.is_empty() {
                result = num(0);
            }
        }
        let text = algebra.text(&result);
        checks.append(&mut d.checks);
        checks.push(format!("(({})-({text}))", algebra.text(&diff(&e))));
        if d.steps.len() > 1 || times > 1 && d.steps.last().and_then(|s| s.lines.last()).is_some_and(|l| *l != text && !l.ends_with(&format!("={text}"))) {
            d.step(tr!("Put everything together and simplify"), vec![text])?;
        }
        steps.append(&mut d.steps);
        e = result;
    }
    let text = algebra.text(&e);
    checks.push(format!("(({equation})-({text}))"));
    checks.push(format!("(({exact})-({text}))"));
    let conclusion = match times {
        1 => tr!("Derivative"),
        2 => tr!("Second derivative"),
        _ => tr!("Third derivative"),
    };
    Some(Worked::formula(equation, conclusion, steps, vec![Answer { exact: text, approx: None }], checks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(input: &str) -> Vec<String> {
        let w = derive(input, &[], "0").unwrap_or_else(|| panic!("no steps for {input}"));
        w.steps.iter().map(|s| format!("{} | {}", s.text, s.lines.join(" ; "))).collect()
    }

    fn result(input: &str) -> String {
        derive(input, &[], "0").unwrap_or_else(|| panic!("no steps for {input}")).answers[0].exact.clone()
    }

    #[test]
    fn rules() {
        assert_eq!(
            lines("diff(x^2*sin(3x),x)"),
            [
                "Product rule: (u·v)′ = u′·v + u·v′ | u=x^2,v=sin(3*x) ; diff(x^2,x)*sin(3*x)+x^2*diff(sin(3*x),x)",
                "Power rule: (x^n)′ = n·x^(n−1) | diff(x^2,x)=2*x",
                "Chain rule: (sin u)′ = cos u · u′ | u=3*x ; diff(sin(3*x),x)=cos(3*x)*diff(3*x,x)",
                "The derivative of c·x is c, and that of a constant is 0 | diff(3*x,x)=3",
                "Put everything together and simplify | 2*x*sin(3*x)+3*x^2*cos(3*x)",
            ]
        );
        assert_eq!(
            lines("diff(x^3-5x+2)"),
            [
                "Differentiate each term on its own; a constant has the derivative 0 | diff(x^3-5*x+2,x)=diff(x^3,x)-diff(5*x,x)",
                "Power rule: (x^n)′ = n·x^(n−1) | diff(x^3,x)=3*x^2 ; diff(5*x,x)=5",
                "Put everything together and simplify | 3*x^2-5",
            ]
        );
        assert_eq!(lines("diff(sin(t),t)"), ["Use (sin t)′ = cos t | diff(sin(t),t)=cos(t)"]);
    }

    #[test]
    fn results_are_tidy() {
        for (input, expected) in [
            ("diff(sqrt(1+x^2),x)", "x/sqrt(1+x^2)"),
            ("diff((x+1)/(x-1),x)", "-(2/(x-1)^2)"),
            ("diff(x*(x+1)*(x+2),x)", "3*x^2+6*x+2"),
            ("diff(x/sqrt(1+x^2),x)", "1/((1+x^2)*sqrt(1+x^2))"),
            ("diff(ln(x)/(x+1),x)", "(x-x*ln(x)+1)/(x*(x+1)^2)"),
            ("diff(1/x^2,x)", "-(2/x^3)"),
            ("diff(e^(-x^2),x)", "-2*x*e^(-x^2)"),
            ("diff(ln(x)^2,x)", "2*ln(x)/x"),
            ("diff(a*x^2+b,x)", "2*a*x"),
            ("diff(x^x,x)", "(ln(x)+1)*x^x"),
            ("diff(x^(1/2),x)", "1/(2*x^(1/2))"),
            ("diff(5*(2x+1)^4,x)", "40*(2*x+1)^3"),
        ] {
            assert_eq!(result(input), expected, "{input}");
        }
    }

    #[test]
    fn no_steps() {
        for input in [
            "diff(5,x)", "diff(abs(x),x)", "diff(x^2,x,4)", "diff(x*y,x,y)", "diff(,x)", "diff(sin(u^2),u)", "diff(x^2,2)", "diff(x^2,sin)",
            "diff([x,x^2],x)", "diff(x!,x)", "2+diff(x^2,x)", "diff(x^2=1,x)", "diff(x/0,x)", "diff(_m*x,x)", "diff(gg(x,1),x)",
        ] {
            assert_eq!(derive(input, &[], "0"), None, "{input}");
        }
        let deep = (0..60).fold("x".to_string(), |t, _| format!("sin({t})"));
        assert_eq!(derive(&format!("diff({deep},x)"), &[], "0"), None);
        assert_eq!(derive("diff(sin(x),x)", &[DEGREES.into()], "0"), None);
    }
}
