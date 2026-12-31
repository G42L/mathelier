//! How to solve an equation, step by step as on paper. For derivatives, see
//! [`crate::derive`].
//!
//! The steps are worked out here with exact fractions. They come with
//! `checks`: expressions about every line shown, which the CAS has to find
//! equal to zero, starting from the equation as it was typed. What isn't
//! understood or doesn't pass gets no steps at all.

use crate::derive::derive;
use cas_core::{COMPLEX, POLAR};
use crate::document::{format_number, split_items};
use crate::eval::{compile_with, is_reserved, Curve, Definitions};
use crate::inequality::inequality;
use crate::limits::limit;
use crate::systems::system;
use crate::factoring::factoring;
use crate::matrices::matrix;
use crate::trig::trigonometric;
use crate::integrate::integrate;
use crate::parse::{names, number_length, parse, Ast, Op};
use serde::Serialize;
use std::cell::Cell;
use std::collections::BTreeMap;

/// Beyond this, the numbers are no fun on paper either.
const MAX_NUMBER: i128 = 1_000_000_000;
const MAX_DEGREE: usize = 8;
const MAX_DEPTH: usize = 100;
const MAX_BYTES: usize = 400;
/// For functions that call each other over and over.
const MAX_WORK: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    /// What is done.
    pub text: String,
    /// What it leads to, as text for formulas.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answer {
    pub exact: String,
    pub approx: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Worked {
    pub equation: String,
    pub steps: Vec<Step>,
    /// `Solutions`, or that there are none.
    pub conclusion: String,
    pub answers: Vec<Answer>,
    #[serde(skip)]
    pub checks: Vec<String>,
    #[serde(skip)]
    pub(crate) found: Found,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Found {
    Everything,
    Numbers(Vec<f64>),
    /// Something else, compared by one of the checks.
    Checked,
    /// The solutions of an inequality in `x`: numbers, and whether they are.
    Where(String, Vec<(f64, bool)>),
}

// Fractions

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rat {
    pub n: i128,
    /// Positive, without common factors.
    pub d: i128,
}

pub(crate) fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

pub(crate) const ZERO: Rat = Rat { n: 0, d: 1 };
pub(crate) const ONE: Rat = Rat { n: 1, d: 1 };

/// All of these are `None` if the numbers get too large.
impl Rat {
    pub fn new(n: i128, d: i128) -> Option<Rat> {
        if d == 0 {
            return None;
        }
        let g = gcd(n, d) * d.signum();
        let r = Rat { n: n / g, d: d / g };
        (r.n.abs() <= MAX_NUMBER * MAX_NUMBER && r.d <= MAX_NUMBER * MAX_NUMBER).then_some(r)
    }

    pub fn whole(n: i128) -> Rat {
        Rat { n, d: 1 }
    }

    /// The number that was typed, such as 1/10 for `0.1`.
    pub fn typed(v: f64) -> Option<Rat> {
        let text = format!("{v}");
        let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
        if whole.len() + part.len() > 15 {
            return None;
        }
        Rat::new(format!("{whole}{part}").parse().ok()?, 10i128.pow(part.len() as u32))
    }

    pub fn add(self, o: Rat) -> Option<Rat> {
        let n = self.n.checked_mul(o.d)?.checked_add(o.n.checked_mul(self.d)?)?;
        Rat::new(n, self.d.checked_mul(o.d)?)
    }

    pub fn mul(self, o: Rat) -> Option<Rat> {
        Rat::new(self.n.checked_mul(o.n)?, self.d.checked_mul(o.d)?)
    }

    pub fn div(self, o: Rat) -> Option<Rat> {
        Rat::new(self.n.checked_mul(o.d)?, self.d.checked_mul(o.n)?)
    }

    pub fn neg(self) -> Rat {
        Rat { n: -self.n, ..self }
    }

    pub fn abs(self) -> Rat {
        Rat { n: self.n.abs(), ..self }
    }

    /// The least common multiple of the denominators.
    pub fn common(self, o: Rat) -> Option<i128> {
        (self.d / gcd(self.d, o.d)).checked_mul(o.d)
    }

    pub fn value(self) -> f64 {
        self.n as f64 / self.d as f64
    }

    /// `1.25`, if it ends after a few decimals.
    pub fn decimal(self) -> Option<String> {
        (0..=8).find(|k| 10i128.pow(*k) % self.d == 0).map(|k| {
            let all = self.n.abs() * (10i128.pow(k) / self.d);
            let sign = if self.n < 0 { "-" } else { "" };
            if k == 0 {
                return format!("{sign}{all}");
            }
            let one = 10i128.pow(k);
            format!("{sign}{}.{:0width$}", all / one, all % one, width = k as usize)
        })
    }

    pub fn text(self, decimals: bool) -> String {
        match self.decimal().filter(|_| decimals) {
            Some(text) => text,
            None if self.d == 1 => self.n.to_string(),
            None => format!("{}/{}", self.n, self.d),
        }
    }
}

// Polynomials

/// Coefficients from the constant on, without zeros at the end.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Poly(pub Vec<Rat>);

impl Poly {
    fn new(mut c: Vec<Rat>) -> Poly {
        while c.last() == Some(&ZERO) {
            c.pop();
        }
        Poly(c)
    }

    fn number(v: Rat) -> Poly {
        Poly::new(vec![v])
    }

    pub(crate) fn at(&self, power: usize) -> Rat {
        self.0.get(power).copied().unwrap_or(ZERO)
    }

    pub(crate) fn degree(&self) -> usize {
        self.0.len().saturating_sub(1)
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn is_single(&self) -> bool {
        self.0.iter().filter(|c| **c != ZERO).count() == 1
    }

    pub(crate) fn leading(&self) -> Rat {
        self.at(self.degree())
    }

    fn add(&self, o: &Poly) -> Option<Poly> {
        let n = self.0.len().max(o.0.len());
        Some(Poly::new((0..n).map(|k| self.at(k).add(o.at(k))).collect::<Option<_>>()?))
    }

    pub(crate) fn times(&self, r: Rat) -> Option<Poly> {
        Some(Poly::new(self.0.iter().map(|c| c.mul(r)).collect::<Option<_>>()?))
    }

    pub(crate) fn sub(&self, o: &Poly) -> Option<Poly> {
        self.add(&o.times(Rat::whole(-1))?)
    }

    fn mul(&self, o: &Poly) -> Option<Poly> {
        if self.is_zero() || o.is_zero() {
            return Some(Poly(Vec::new()));
        }
        if self.degree() + o.degree() > MAX_DEGREE {
            return None;
        }
        let mut out = vec![ZERO; self.degree() + o.degree() + 1];
        for (i, a) in self.0.iter().enumerate() {
            for (k, b) in o.0.iter().enumerate() {
                out[i + k] = out[i + k].add(a.mul(*b)?)?;
            }
        }
        Some(Poly::new(out))
    }

    pub(crate) fn value(&self, x: Rat) -> Option<Rat> {
        self.0.iter().rev().try_fold(ZERO, |sum, c| sum.mul(x)?.add(*c))
    }

    /// Without its constant.
    fn variable_part(&self) -> Poly {
        let mut c = self.0.clone();
        if let Some(first) = c.first_mut() {
            *first = ZERO;
        }
        Poly::new(c)
    }

    /// Divided by another one, if nothing is left over.
    pub(crate) fn over(&self, o: &Poly) -> Option<Poly> {
        let mut left = self.clone();
        let mut out = vec![ZERO; (self.degree() + 1).checked_sub(o.degree())?];
        while !left.is_zero() && left.degree() >= o.degree() {
            let power = left.degree() - o.degree();
            let factor = left.leading().div(o.leading())?;
            let mut term = vec![ZERO; power];
            term.push(factor);
            left = left.sub(&o.mul(&Poly(term))?)?;
            out[power] = factor;
        }
        left.is_zero().then(|| Poly::new(out))
    }

    /// For a formula, and for a sentence.
    pub(crate) fn text(&self, x: &str) -> String {
        self.reads(x, false, false)
    }

    pub(crate) fn inline(&self, x: &str) -> String {
        self.reads(x, false, true)
    }

    fn constant(&self) -> Poly {
        Poly::number(self.at(0))
    }

    /// The least number that makes all coefficients whole.
    pub(crate) fn denominator(&self) -> Option<i128> {
        self.0.iter().try_fold(1i128, |m, c| (m / gcd(m, c.d)).checked_mul(c.d))
    }

    fn reads(&self, x: &str, decimals: bool, inline: bool) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut out = String::new();
        for (power, c) in self.0.iter().enumerate().rev().filter(|(_, c)| **c != ZERO) {
            let sign = match (out.is_empty(), c.n < 0) {
                (true, true) if inline => "−",
                (true, true) => "-",
                (true, false) => "",
                (false, true) if inline => " − ",
                (false, true) => "-",
                (false, false) if inline => " + ",
                (false, false) => "+",
            };
            out.push_str(sign);
            let size = c.abs().text(decimals);
            let factor = match power {
                0 => String::new(),
                1 => x.to_string(),
                _ if inline => {
                    let raised = |c: char| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(c as usize - '0' as usize).unwrap_or(c);
                    format!("{x}{}", power.to_string().chars().map(raised).collect::<String>())
                }
                _ => format!("{x}^{power}"),
            };
            out.push_str(&match (factor.is_empty(), c.abs() == ONE) {
                (true, _) => size,
                (false, true) => factor,
                (false, false) if !inline => format!("{size}*{factor}"),
                (false, false) if size.contains('/') || x.len() > 1 => format!("({size})·{factor}"),
                (false, false) => format!("{size}{factor}"),
            });
        }
        out
    }
}

// Roots such as `(1 + 2√3)/5`

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Root {
    pub p: Rat,
    q: Rat,
    /// Without square factors; 1 if there is no root.
    pub n: i128,
    /// `p+q√n·i`.
    imaginary: bool,
}

/// `√r` as `q√n`.
pub(crate) fn square_root(r: Rat) -> Option<(Rat, i128)> {
    let mut left = r.n.checked_mul(r.d)?;
    let (mut outside, mut inside) = (1i128, 1i128);
    if left == 0 {
        return Some((ZERO, 1));
    }
    let mut p = 2;
    while p * p * p <= left {
        if p > 200_000 {
            return None;
        }
        while left % (p * p) == 0 {
            left /= p * p;
            outside *= p;
        }
        if left % p == 0 {
            left /= p;
            inside *= p;
        }
        p += 1;
    }
    // At most two prime factors are left.
    let s = (left as f64).sqrt().round() as i128;
    if s * s == left {
        outside *= s;
    } else {
        inside *= left;
    }
    Some((Rat::new(outside, r.d)?, inside))
}

impl Root {
    fn rational(p: Rat) -> Root {
        Root { p, q: ZERO, n: 1, imaginary: false }
    }

    fn new(p: Rat, q: Rat, n: i128) -> Option<Root> {
        Some(if n == 1 || q == ZERO { Root::rational(p.add(q)?) } else { Root { p, q, n, imaginary: false } })
    }

    fn imaginary(p: Rat, q: Rat, n: i128) -> Root {
        Root { p, q, n, imaginary: true }
    }

    pub(crate) fn value(self) -> f64 {
        self.p.value() + self.q.value() * (self.n as f64).sqrt()
    }

    pub(crate) fn text(self, decimals: bool) -> String {
        if self.imaginary {
            let size = Root { p: ZERO, q: self.q.abs(), n: self.n, imaginary: false };
            let size = if self.n == 1 { self.q.abs().text(decimals) } else { size.text(decimals) };
            let first = if self.p == ZERO { String::new() } else { self.p.text(decimals) };
            let sign = if self.q.n < 0 { "-" } else if first.is_empty() { "" } else { "+" };
            return if size == "1" { format!("{first}{sign}i") } else { format!("{first}{sign}{size}*i") };
        }
        if self.n == 1 {
            return self.p.text(decimals);
        }
        let under = self.p.d / gcd(self.p.d, self.q.d) * self.q.d;
        let (p, q) = (self.p.n * (under / self.p.d), self.q.n * (under / self.q.d));
        let size = if q.abs() == 1 { String::new() } else { format!("{}*", q.abs()) };
        let sign = if q < 0 { "-" } else if p != 0 { "+" } else { "" };
        let first = if p == 0 { String::new() } else { p.to_string() };
        let top = format!("{first}{sign}{size}sqrt({})", self.n);
        match (under, p) {
            (1, _) => top,
            (_, 0) => format!("{top}/{under}"),
            _ => format!("({top})/{under}"),
        }
    }

    pub(crate) fn answer(self, x: &str, decimals: bool) -> Answer {
        let exact = self.text(decimals);
        let approx = if self.imaginary {
            let size = self.q.value() * (self.n as f64).sqrt();
            let first = if self.p == ZERO { String::new() } else { format_number(self.p.value(), 7) };
            let sign = if size < 0.0 { "-" } else if first.is_empty() { "" } else { "+" };
            let size = format_number(size.abs(), 7);
            if size == "1" { format!("{first}{sign}i") } else { format!("{first}{sign}{size}*i") }
        } else {
            format_number(self.value(), 7)
        };
        Answer { approx: (approx != exact).then_some(approx), exact: format!("{x}={exact}") }
    }
}

// Reading the equation

/// What the names in the equation stand for.
pub(crate) type Known = BTreeMap<String, (Vec<String>, Ast)>;

pub(crate) fn known(setup: &[String]) -> Known {
    let read = |line: &String| {
        let (left, body) = line.split_once(":=")?;
        let (name, params) = match left.split_once('(') {
            Some((name, rest)) => (name, rest.trim_end_matches(')').split(',').map(|p| p.trim().to_string()).collect()),
            None => (left, Vec::new()),
        };
        Some((name.trim().to_string(), (params, parse(body).ok()?)))
    };
    setup.iter().filter_map(read).collect()
}

pub(crate) struct Reader<'a> {
    pub x: &'a str,
    pub known: &'a Known,
    pub work: Cell<usize>,
}

impl Reader<'_> {
    /// `None` for whatever isn't a polynomial in `x` with fractions.
    pub(crate) fn poly(&self, ast: &Ast, given: &BTreeMap<&str, Poly>, depth: usize) -> Option<Poly> {
        self.work.set(self.work.get() + 1);
        if depth > MAX_DEPTH || self.work.get() > MAX_WORK {
            return None;
        }
        let of = |a: &Ast| self.poly(a, given, depth + 1);
        match ast {
            Ast::Num(v) => Some(Poly::number(Rat::typed(*v)?)),
            Ast::Neg(a) => of(a)?.times(Rat::whole(-1)),
            Ast::Name(name) => {
                if let Some(value) = given.get(name.as_str()) {
                    return Some(value.clone());
                }
                if name == self.x {
                    return Some(Poly(vec![ZERO, ONE]));
                }
                let (params, body) = self.known.get(name)?;
                params.is_empty().then(|| self.poly(body, &BTreeMap::new(), depth + 8))?
            }
            Ast::Bin(op, a, b) => {
                let (a, b) = (of(a)?, of(b)?);
                match op {
                    Op::Add => a.add(&b),
                    Op::Sub => a.sub(&b),
                    Op::Mul => a.mul(&b),
                    Op::Div if b.degree() == 0 => a.times(ONE.div(b.at(0))?),
                    Op::Pow if b.degree() == 0 && b.at(0).d == 1 && (0..=MAX_DEGREE as i128).contains(&b.at(0).n) => {
                        let one = Poly::number(ONE);
                        // 0^0 is left alone.
                        if b.is_zero() && a.is_zero() {
                            return None;
                        }
                        (0..b.at(0).n).try_fold(one, |p, _| p.mul(&a))
                    }
                    _ => None,
                }
            }
            Ast::Call(name, args) => match self.known.get(name) {
                Some((params, body)) => {
                    if params.len() != args.len() || params.is_empty() {
                        return None;
                    }
                    let values = args.iter().map(of).collect::<Option<Vec<_>>>()?;
                    let given = params.iter().map(String::as_str).zip(values).collect();
                    self.poly(body, &given, depth + 8)
                }
                // Giac reads `x(x+1)` as a product.
                None if name == self.x && args.len() == 1 => of(&Ast::Name(name.clone()))?.mul(&of(&args[0])?),
                None => None,
            },
            _ => None,
        }
    }

    /// The powers of a sum of single terms, or `None` for anything longer.
    fn powers(&self, ast: &Ast, out: &mut Vec<usize>) -> Option<()> {
        match ast {
            Ast::Bin(Op::Add | Op::Sub, a, b) => {
                self.powers(a, out)?;
                self.powers(b, out)
            }
            Ast::Neg(a) => self.powers(a, out),
            Ast::Num(_) => {
                out.push(0);
                Some(())
            }
            _ => {
                let factor = |a: &Ast| match a {
                    Ast::Name(n) if n == self.x => Some(1),
                    Ast::Bin(Op::Pow, b, e) => match (&**b, &**e) {
                        (Ast::Name(n), Ast::Num(e)) if n == self.x && *e >= 2.0 => Some(*e as usize),
                        _ => None,
                    },
                    _ => None,
                };
                let number = |a: &Ast| match a {
                    Ast::Num(_) => true,
                    Ast::Bin(Op::Div, a, b) => matches!((&**a, &**b), (Ast::Num(_), Ast::Num(_))),
                    _ => false,
                };
                let power = match ast {
                    _ if number(ast) => Some(0),
                    Ast::Bin(Op::Mul, a, b) if number(a) => factor(b),
                    Ast::Bin(Op::Div, a, b) if number(b) => match &**a {
                        Ast::Bin(Op::Mul, a, b) if number(a) => factor(b),
                        a => factor(a),
                    },
                    a => factor(a),
                }?;
                out.push(power);
                Some(())
            }
        }
    }

    /// Whether there is nothing to expand or to collect.
    pub(crate) fn is_tidy(&self, ast: &Ast) -> bool {
        let mut powers = Vec::new();
        if self.powers(ast, &mut powers).is_none() {
            return false;
        }
        let count = powers.len();
        powers.sort_unstable();
        powers.dedup();
        powers.len() == count && (count == 1 || !matches!(ast, Ast::Num(0.0)))
    }

    /// The factors of a product, each with its exponent.
    fn factors(&self, ast: &Ast, times: usize, out: &mut Vec<(Poly, usize)>) -> Option<()> {
        match ast {
            Ast::Bin(Op::Mul, a, b) => {
                self.factors(a, times, out)?;
                self.factors(b, times, out)
            }
            Ast::Neg(a) => self.factors(a, times, out),
            Ast::Call(name, args) if name == self.x && args.len() == 1 && !self.known.contains_key(name) => {
                self.factors(&Ast::Name(name.clone()), times, out)?;
                self.factors(&args[0], times, out)
            }
            Ast::Bin(Op::Pow, a, e) => match **e {
                Ast::Num(e) if e.fract() == 0.0 && (1.0..=MAX_DEGREE as f64).contains(&e) => {
                    self.factors(a, times * e as usize, out)
                }
                _ => None,
            },
            other => {
                out.push((self.poly(other, &BTreeMap::new(), 0)?, times));
                Some(())
            }
        }
    }
}

pub(crate) fn names_of<'a>(ast: &'a Ast, out: &mut Vec<&'a str>) {
    match ast {
        Ast::Num(_) => {}
        Ast::Name(n) => out.push(n),
        Ast::Neg(a) | Ast::Not(a) => names_of(a, out),
        Ast::Bin(_, a, b) => {
            names_of(a, out);
            names_of(b, out);
        }
        Ast::Call(name, args) => {
            out.push(name);
            args.iter().for_each(|a| names_of(a, out));
        }
    }
}

/// Whether no definition hides an `x`; a parameter of that name is fine.
pub(crate) fn without_values_of(x: &str, known: &Known) -> bool {
    !known.contains_key(x)
        && known.values().all(|(params, body)| {
            let mut inside = Vec::new();
            names_of(body, &mut inside);
            !inside.contains(&x) || params.iter().any(|p| p == x)
        })
}

/// Splits `2x+3=7`; without `=`, the right side is 0.
pub(crate) fn sides(text: &str) -> Option<(&str, &str)> {
    if text.contains(['<', '>', '!', '"', ':', '[', '?', '{']) || text.contains("==") {
        return None;
    }
    match text.split_once('=') {
        None => Some((text, "0")),
        Some((_, r)) if r.contains('=') => None,
        Some((l, r)) => Some((l.trim(), r.trim())),
    }
}

// Solving

/// The other way round.
fn turned(relation: &'static str) -> &'static str {
    match relation {
        "<" => ">",
        ">" => "<",
        "<=" => ">=",
        ">=" => "<=",
        same => same,
    }
}

pub(crate) struct Solver<'a> {
    pub x: &'a str,
    pub decimals: bool,
    /// The equation as typed, both sides in brackets.
    pub typed: (String, String),
    pub left: Poly,
    pub right: Poly,
    /// `=`, or `<` and so on.
    pub relation: &'static str,
    /// Whether complex solutions count.
    pub complex: bool,
    /// The typed equation is this many times the current one.
    pub scale: Rat,
    pub steps: Vec<Step>,
    pub checks: Vec<String>,
}

impl Solver<'_> {
    pub(crate) fn text(&self, p: &Poly) -> String {
        p.reads(self.x, self.decimals, false)
    }

    fn inline(&self, p: &Poly) -> String {
        p.reads(self.x, self.decimals, true)
    }

    fn number(&self, r: Rat) -> String {
        self.inline(&Poly::number(r))
    }

    fn line(&self) -> String {
        format!("{}{}{}", self.text(&self.left), self.relation, self.text(&self.right))
    }

    /// `<` becomes `>` when both sides change their sign.
    fn turn(&mut self) {
        self.relation = turned(self.relation);
    }

    /// Says what was done and writes the equation down again.
    pub(crate) fn say(&mut self, text: String) {
        let line = self.line();
        self.checks.push(format!(
            "({})-({})-({})*(({})-({}))",
            self.typed.0,
            self.typed.1,
            self.scale.text(false),
            self.text(&self.left),
            self.text(&self.right),
        ));
        self.steps.push(Step { text, lines: vec![line] });
    }

    pub(crate) fn same(&mut self, a: &str, b: &str) {
        self.checks.push(format!("({a})-({b})"));
    }

    pub(crate) fn swap(&mut self) {
        std::mem::swap(&mut self.left, &mut self.right);
        self.scale = self.scale.neg();
        self.turn();
        self.say(if self.relation == "=" { tr!("Swap the sides") } else { tr!("Swap the sides and turn the sign around") });
    }

    fn take_away(&mut self, p: &Poly) -> Option<()> {
        self.left = self.left.sub(p)?;
        self.right = self.right.sub(p)?;
        let text = if p.leading().n < 0 {
            tr!("Add {0} to both sides", self.inline(&p.times(Rat::whole(-1))?))
        } else {
            tr!("Subtract {0} from both sides", self.inline(p))
        };
        self.say(text);
        Some(())
    }

    pub(crate) fn divide(&mut self, by: Rat) -> Option<()> {
        self.left = self.left.times(ONE.div(by)?)?;
        self.right = self.right.times(ONE.div(by)?)?;
        self.scale = self.scale.mul(by)?;
        let text = if by == Rat::whole(-1) || by.n.abs() == 1 && by.d != 1 {
            tr!("Multiply both sides by {0}", self.number(ONE.div(by)?))
        } else {
            tr!("Divide both sides by {0}", self.number(by))
        };
        if by.n > 0 || self.relation == "=" {
            self.say(text);
        } else {
            self.turn();
            self.say(format!("{text}. {}", tr!("It is negative, so the sign turns around")));
        }
        Some(())
    }

    /// Makes all coefficients whole.
    pub(crate) fn clear_fractions(&mut self) -> Option<()> {
        let (a, b) = (self.left.denominator()?, self.right.denominator()?);
        let all = (a / gcd(a, b)).checked_mul(b)?;
        if all != 1 {
            self.divide(Rat::new(1, all)?)?;
        }
        Some(())
    }

    /// Solves for `x^power`, if nothing else is left in the end. The answer is
    /// `None` if it disappears.
    pub(crate) fn isolate(&mut self, power: usize) -> Option<Option<Rat>> {
        if self.left.degree() == 0 && self.right.degree() > 0 {
            self.swap();
        }
        let right = self.right.variable_part();
        if !right.is_zero() {
            self.take_away(&right)?;
        }
        if self.left.degree() == 0 {
            return Some(None);
        }
        if self.left.degree() != power || !self.left.variable_part().is_single() {
            return None;
        }
        if self.left.at(0) != ZERO {
            self.take_away(&self.left.constant())?;
        }
        if self.left.leading() != ONE {
            self.divide(self.left.leading())?;
        }
        Some(Some(self.right.at(0)))
    }

    /// The roots with how often they count, for the check of all of them.
    fn finish(mut self, equation: String, mut roots: Vec<(Root, usize)>, leading: Rat, plain: Option<(Poly, Poly)>) -> Option<Worked> {
        if self.steps.is_empty() {
            return None;
        }
        let product: String = roots
            .iter()
            .map(|(r, times)| format!("*({}-({}))^{times}", self.x, r.text(self.decimals)))
            .collect();
        let (l, r) = self.typed.clone();
        self.checks.push(format!("({l})-({r})-({}){product}", leading.text(false)));
        let imaginary = roots.iter().any(|(r, _)| r.imaginary);
        if !imaginary {
            roots.sort_by(|a, b| a.0.value().total_cmp(&b.0.value()));
        }
        if let Some((left, right)) = plain.filter(|_| roots.iter().all(|(r, _)| r.n == 1 && !r.imaginary)) {
            for (root, _) in &roots {
                let (a, b) = (left.value(root.p)?, right.value(root.p)?);
                if a != b {
                    return None;
                }
                let at = format!("{}={}", self.x, root.text(self.decimals));
                self.checks.push(format!("subst(({l}),{at})-({})", a.text(false)));
                self.checks.push(format!("subst(({r}),{at})-({})", a.text(false)));
                let shown = format!("{} = {}", self.x, self.number(root.p));
                let text = tr!("Check: for {0}, both sides are {1}", shown, self.number(a));
                self.steps.push(Step { text, lines: Vec::new() });
            }
        }
        Some(Worked {
            equation,
            conclusion: if roots.len() == 1 { tr!("Solution") } else { tr!("Solutions") },
            answers: roots.iter().map(|(r, _)| r.answer(self.x, self.decimals)).collect(),
            found: if imaginary {
                Found::Checked
            } else {
                Found::Numbers(roots.iter().map(|(r, _)| r.value()).collect())
            },
            steps: self.steps,
            checks: self.checks,
        })
    }

    fn without_answers(self, equation: String, conclusion: String, found: Found) -> Option<Worked> {
        (!self.steps.is_empty()).then_some(Worked {
            equation, steps: self.steps, conclusion, answers: Vec::new(), checks: self.checks, found,
        })
    }

    fn lines_of(&self, roots: &[Root]) -> Vec<String> {
        roots.iter().map(|r| format!("{}={}", self.x, r.text(self.decimals))).collect()
    }

    /// `product = 0`, given its factors.
    pub(crate) fn product(&mut self, factors: &[(Poly, usize)]) -> Option<Vec<(Root, usize)>> {
        let mut roots: Vec<(Root, usize)> = Vec::new();
        let mut lines = Vec::new();
        let mut solved = true;
        for (f, times) in factors.iter().filter(|(f, _)| f.degree() > 0) {
            if f.degree() != 1 {
                return None;
            }
            let root = Root::rational(f.at(0).neg().div(f.at(1))?);
            solved &= *f == Poly(vec![ZERO, ONE]);
            let line = format!("{}=0", self.text(f));
            self.checks.push(format!("subst({},{}={})", self.text(f), self.x, root.text(self.decimals)));
            if !lines.contains(&line) {
                lines.push(line);
            }
            match roots.iter_mut().find(|(r, _)| *r == root) {
                Some((_, count)) => *count += times,
                None => roots.push((root, *times)),
            }
        }
        self.steps.push(Step { text: tr!("A product is zero when one of its factors is zero"), lines });
        if !solved {
            let found: Vec<Root> = roots.iter().map(|(r, _)| *r).collect();
            self.steps.push(Step {
                text: if found.len() == 1 { tr!("Solve this") } else { tr!("Solve each of these") },
                lines: self.lines_of(&found),
            });
        }
        Some(roots)
    }

    /// From `ax²+bx+c=0` with whole numbers; `None` inside if there are no roots.
    pub(crate) fn formula(&mut self) -> Option<Option<Vec<(Root, usize)>>> {
        let (a, b, c) = (self.left.at(2), self.left.at(1), self.left.at(0));
        let bracket = |r: Rat| if r.n < 0 { format!("({})", r.n) } else { r.n.to_string() };
        let d = b.mul(b)?.add(a.mul(c)?.mul(Rat::whole(-4))?)?;
        let sum = format!("{}^2-4*{}*{}", bracket(b), bracket(a), bracket(c));
        self.same(&sum, &d.n.to_string());
        self.steps.push(Step {
            text: tr!(
                "Work out the discriminant D = b² − 4ac, with a = {0}, b = {1} and c = {2}",
                self.number(a), self.number(b), self.number(c),
            ),
            lines: vec![format!("{}={sum}", tr!("D")), format!("{}={}", tr!("D"), d.n)],
        });
        if d.n < 0 && self.complex {
            let (q, n) = square_root(d.neg())?;
            let (under, minus_b) = (a.mul(Rat::whole(2))?, b.neg());
            let (middle, step) = (minus_b.div(under)?, q.div(under)?.abs());
            let filled: Vec<String> =
                ["-", "+"].iter().map(|s| format!("({}{s}i*sqrt({}))/(2*{})", minus_b.n, -d.n, a.n)).collect();
            let roots = [Root::imaginary(middle, step.neg(), n), Root::imaginary(middle, step, n)];
            self.same(&format!("(i*sqrt({}))^2", -d.n), &d.n.to_string());
            self.steps.push(Step {
                text: tr!(
                    "D is negative. Since i² = −1, its square roots are ±i√{0}, and there are two complex solutions: {1} = (−b ± √D) / (2a)",
                    -d.n, self.x,
                ),
                lines: filled.iter().map(|f| format!("{}={f}", self.x)).collect(),
            });
            // For a negative `a`, the first one is the other one.
            let ordered = if a.n < 0 { [roots[1], roots[0]] } else { roots };
            for (f, r) in filled.iter().zip(&ordered) {
                self.same(f, &r.text(self.decimals));
            }
            self.steps.push(Step { text: tr!("Simplify"), lines: self.lines_of(&ordered) });
            return Some(Some(ordered.map(|r| (r, 1)).to_vec()));
        }
        if d.n < 0 {
            self.steps.push(Step { text: tr!("D is negative, and a negative number has no real square root"), lines: Vec::new() });
            return Some(None);
        }
        let (q, n) = square_root(d)?;
        let (under, minus_b) = (a.mul(Rat::whole(2))?, b.neg());
        let middle = minus_b.div(under)?;
        let (text, filled, roots) = if d.n == 0 {
            let filled = vec![format!("{}/(2*{})", minus_b.n, a.n)];
            (tr!("D is zero, so there is one solution: {0} = −b / (2a)", self.x), filled, vec![(Root::rational(middle), 2)])
        } else {
            let step = q.div(under)?;
            let filled = ["-", "+"].iter().map(|s| format!("({}{s}sqrt({}))/(2*{})", minus_b.n, d.n, a.n)).collect();
            let roots = vec![(Root::new(middle, step.neg(), n)?, 1), (Root::new(middle, step, n)?, 1)];
            (tr!("D is positive, so there are two solutions: {0} = (−b ± √D) / (2a)", self.x), filled, roots)
        };
        self.steps.push(Step { text, lines: filled.iter().map(|f| format!("{}={f}", self.x)).collect() });
        let found: Vec<Root> = roots.iter().map(|(r, _)| *r).collect();
        for (f, r) in filled.iter().zip(&found) {
            self.same(f, &r.text(self.decimals));
        }
        self.steps.push(Step { text: tr!("Simplify"), lines: self.lines_of(&found) });
        Some(Some(roots))
    }

    /// From `x²=k`.
    pub(crate) fn square(&mut self, k: Rat) -> Option<Option<Vec<(Root, usize)>>> {
        if k.n < 0 && self.complex {
            let (q, n) = square_root(k.neg())?;
            let found = [Root::imaginary(ZERO, q.neg(), n), Root::imaginary(ZERO, q, n)];
            let under = format!("i*sqrt({})", k.neg().text(self.decimals));
            let filled = [format!("-{under}"), under];
            for (f, r) in filled.iter().zip(&found) {
                self.same(f, &r.text(self.decimals));
            }
            self.steps.push(Step {
                text: tr!("Take the square root. Since i² = −1, a negative number has two imaginary ones"),
                lines: filled.iter().map(|f| format!("{}={f}", self.x)).collect(),
            });
            self.steps.push(Step { text: tr!("Simplify"), lines: self.lines_of(&found) });
            return Some(Some(found.map(|r| (r, 1)).to_vec()));
        }
        if k.n < 0 {
            self.steps.push(Step { text: tr!("The square of a real number is never negative"), lines: Vec::new() });
            return Some(None);
        }
        if k == ZERO {
            let zero = Root::rational(ZERO);
            self.steps.push(Step { text: tr!("Only the square of zero is zero"), lines: self.lines_of(&[zero]) });
            return Some(Some(vec![(zero, 2)]));
        }
        let (q, n) = square_root(k)?;
        let found = [Root::new(ZERO, q.neg(), n)?, Root::new(ZERO, q, n)?];
        let under = format!("sqrt({})", k.text(self.decimals));
        let filled = [format!("-{under}"), under];
        for (f, r) in filled.iter().zip(&found) {
            self.same(f, &r.text(self.decimals));
        }
        let first: Vec<String> = filled.iter().map(|f| format!("{}={f}", self.x)).collect();
        let simple = self.lines_of(&found);
        let changed = first != simple;
        self.steps.push(Step { text: tr!("Take the square root: it can be negative or positive"), lines: first });
        if changed {
            self.steps.push(Step { text: tr!("Simplify"), lines: simple });
        }
        Some(Some(found.map(|r| (r, 1)).to_vec()))
    }
}

/// Steps for a line of the calculator that was calculated after `setup` with
/// the result `exact`.
pub fn work_out(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    if input.len() > MAX_BYTES {
        return None;
    }
    derive(input, setup, exact)
        .or_else(|| integrate(input, setup, exact))
        .or_else(|| limit(input, setup, exact))
        .or_else(|| system(input, setup, exact))
        .or_else(|| factoring(input, setup, exact))
        .or_else(|| matrix(input, setup, exact))
        .or_else(|| trigonometric(input, setup, exact))
        .or_else(|| equation(input, setup))
        .or_else(|| inequality(input, setup))
}

/// Steps for `solve(2x+3=7,x)` or `2x+3=7`.
fn equation(input: &str, setup: &[String]) -> Option<Worked> {
    let typed = input.trim();
    let complex = typed.starts_with("csolve(") || setup.iter().any(|s| s == COMPLEX || s == POLAR);
    let inner = typed.strip_prefix("solve(").or(typed.strip_prefix("csolve(")).and_then(|t| t.strip_suffix(')'));
    let (equation, unknown) = match inner {
        None if input.contains('=') => (input.trim(), None),
        None => return None,
        Some(inner) => match split_items(inner)[..] {
            [equation] => (equation.trim(), Some("x")),
            [equation, x] => (equation.trim(), Some(x.trim())),
            _ => return None,
        },
    };
    let (l, r) = sides(equation)?;
    let (left, right) = (parse(l).ok()?, parse(r).ok()?);
    let known = known(setup);
    let mut used = Vec::new();
    names_of(&left, &mut used);
    names_of(&right, &mut used);
    let x = match unknown {
        Some(x) => x,
        None => {
            let mut free = used.iter().filter(|n| !known.contains_key(**n));
            let x = free.next()?;
            if free.any(|n| n != x) {
                return None;
            }
            x
        }
    };
    if is_reserved(x) || known.contains_key(x) || names(x) != [x] {
        return None;
    }
    let filled_in = used.iter().any(|n| known.contains_key(*n));
    if !without_values_of(x, &known) {
        return None;
    }

    let reader = Reader { x, known: &known, work: Cell::new(0) };
    let none = BTreeMap::new();
    let polys = (reader.poly(&left, &none, 0)?, reader.poly(&right, &none, 0)?);
    let whole = polys.0.sub(&polys.1)?;
    let mut s = Solver {
        x,
        decimals: equation.contains('.'),
        typed: (l.into(), r.into()),
        left: polys.0.clone(),
        right: polys.1.clone(),
        relation: "=",
        complex,
        scale: ONE,
        steps: Vec::new(),
        checks: Vec::new(),
    };
    let shown = format!("{l}={r}");

    // Already a product: expanding it would be a detour.
    if !filled_in && polys.1.is_zero() && whole.degree() >= 1 {
        let mut factors = Vec::new();
        if reader.factors(&left, 1, &mut factors).is_some() {
            let linear = factors.iter().all(|(f, _)| f.degree() <= 1);
            let count: usize = factors.iter().filter(|(f, _)| f.degree() == 1).map(|(_, times)| times).sum();
            if linear && count >= 2 && reader.is_tidy(&right) {
                let roots = s.product(&factors)?;
                return s.finish(shown, roots, whole.leading(), None);
            }
        }
    }
    if whole.degree() > 2 {
        return None;
    }

    if filled_in {
        s.say(tr!("Put in the definitions and collect like terms"));
    } else if !reader.is_tidy(&left) || !reader.is_tidy(&right) {
        s.say(tr!("Expand and collect like terms"));
    }
    let plain = Some(polys);
    let single = whole.degree() < 2 || whole.at(1) == ZERO;
    // `3x = 1/2` and `x² = 1/4` need no detour.
    let short = single && s.left.is_single() && s.left.degree() > 0 && s.left.leading().d == 1 && s.right.degree() == 0;
    if !s.decimals && !short {
        s.clear_fractions()?;
    }
    if whole.degree() < 2 {
        return match s.isolate(1)? {
            Some(root) => s.finish(shown, vec![(Root::rational(root), 1)], whole.leading(), plain),
            None if s.left == s.right => {
                let conclusion = tr!("Both sides are always equal: every number is a solution");
                s.without_answers(shown, conclusion, Found::Everything)
            }
            None => {
                let conclusion = tr!("The two sides are never equal: there is no solution");
                s.without_answers(shown, conclusion, Found::Numbers(Vec::new()))
            }
        };
    }

    let roots = if single {
        let k = s.isolate(2)??;
        s.square(k)?
    } else {
        if s.left.is_zero() {
            s.swap();
        } else if s.right.is_single() {
            let right = s.right.clone();
            s.take_away(&right)?;
        } else if !s.right.is_zero() {
            s.left = s.left.sub(&s.right)?;
            s.right = Poly(Vec::new());
            s.say(tr!("Subtract the right side from both sides, so that zero is left there"));
        }
        s.clear_fractions()?;
        let common = s.left.0.iter().fold(0, |g, c| gcd(g, c.n)) * s.left.leading().n.signum();
        if common != 1 {
            s.divide(Rat::whole(common))?;
        }
        if s.left.0.iter().any(|c| c.n.abs() > MAX_NUMBER) {
            return None;
        }
        if s.left.at(0) == ZERO {
            let rest = Poly(s.left.0[1..].to_vec());
            let line = format!("{x}*({})", s.text(&rest));
            let before = s.text(&s.left);
            s.same(&line, &before);
            s.steps.push(Step { text: tr!("Factor out {0}", x), lines: vec![format!("{line}=0")] });
            Some(s.product(&[(Poly(vec![ZERO, ONE]), 1), (rest, 1)])?)
        } else {
            s.formula()?
        }
    };
    match roots {
        Some(roots) => s.finish(shown, roots, whole.leading(), plain),
        None => s.without_answers(shown, tr!("There is no real solution"), Found::Numbers(Vec::new())),
    }
}

/// `0.5x` as `(1/2)*x`: the CAS rounds when it calculates with decimals.
fn without_decimals(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let len = if c.is_ascii_digit() || c == '.' {
            let len = number_length(rest).max(1);
            let number = &rest[..len];
            let exact = number.parse().ok().and_then(Rat::typed).filter(|_| number.contains(['.', 'e', 'E']));
            match exact {
                Some(r) => {
                    out.push_str(&format!("({}/{})", r.n, r.d));
                    if rest[len..].starts_with(|c: char| c.is_alphabetic() || c == '(' || c == '√') {
                        out.push('*');
                    }
                }
                None => out.push_str(number),
            }
            len
        } else if c.is_alphabetic() || c == '_' {
            // The digits in `x1` aren't a number.
            rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len())
        } else {
            c.len_utf8()
        };
        if !(c.is_ascii_digit() || c == '.') {
            out.push_str(&rest[..len]);
        }
        rest = &rest[len..];
    }
    out
}

impl Worked {
    pub(crate) fn formula(equation: String, conclusion: String, steps: Vec<Step>, answers: Vec<Answer>, checks: Vec<String>) -> Worked {
        Worked { equation, steps, conclusion, answers, checks, found: Found::Checked }
    }

    /// What to calculate before the checks.
    pub fn setup(setup: &[String]) -> Vec<String> {
        setup.iter().map(|line| without_decimals(line)).collect()
    }

    /// One expression that is a list of zeros if every line is right.
    /// `simplify` knows more than `normal`, but can take forever.
    pub fn request(&self) -> String {
        let all: Vec<String> = self
            .checks
            .iter()
            .map(|c| without_decimals(c))
            .map(|c| format!("when(normal({c})==0,0,simplify({c}))"))
            .collect();
        format!("[{}]", all.join(","))
    }

    pub fn passes(&self, result: &str) -> bool {
        let inner = result.strip_prefix('[').and_then(|t| t.strip_suffix(']'));
        inner.is_some_and(|t| {
            let items = split_items(t);
            items.len() == self.checks.len() && items.iter().all(|i| i.trim() == "0")
        })
    }

    /// Whether the CAS solved the equation in the same way.
    pub fn agrees(&self, answer: &str, x_value: impl Fn(&str) -> Option<f64>) -> bool {
        let inner = answer.strip_prefix('[').and_then(|t| t.strip_suffix(']')).map(str::trim);
        let Some(inner) = inner else { return false };
        let numbers: Option<Vec<f64>> =
            if inner.is_empty() { Some(Vec::new()) } else { split_items(inner).into_iter().map(x_value).collect() };
        match (&self.found, numbers) {
            (Found::Everything, None) => names(inner) == [inner],
            (Found::Numbers(ours), Some(mut theirs)) => {
                theirs.sort_by(f64::total_cmp);
                ours.len() == theirs.len()
                    && ours.iter().zip(&theirs).all(|(a, b)| (a - b).abs() <= 1e-7 * (1.0 + a.abs()))
            }
            (Found::Checked, _) => true,
            (Found::Where(x, points), _) => {
                let items: Vec<&str> = if inner.is_empty() { Vec::new() } else { split_items(inner) };
                points.iter().all(|(at, is)| {
                    let holds = |item: &&str| {
                        // A number stands for itself, and `x` for all of them.
                        if item.trim() == x {
                            return Some(true);
                        }
                        let ast = parse(item).ok()?;
                        let mut used = Vec::new();
                        names_of(&ast, &mut used);
                        let v = compile_with(&ast, &Definitions::new(), x).ok()?.value(*at);
                        Some(if used.contains(&x.as_str()) { v == 1.0 } else { (v - at).abs() < 1e-9 })
                    };
                    let all: Option<Vec<bool>> = items.iter().map(holds).collect();
                    all.is_some_and(|all| all.contains(&true) == *is)
                })
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(input: &str) -> Vec<String> {
        let w = equation(input, &[]).unwrap_or_else(|| panic!("no steps for {input}"));
        let mut all: Vec<String> =
            w.steps.iter().map(|s| format!("{} | {}", s.text, s.lines.join(" ; "))).collect();
        all.push(w.conclusion);
        all.extend(w.answers.iter().map(|a| a.exact.clone()));
        all
    }

    #[test]
    fn linear() {
        assert_eq!(
            lines("solve(2x+3=7,x)"),
            [
                "Subtract 3 from both sides | 2*x=4",
                "Divide both sides by 2 | x=2",
                "Check: for x = 2, both sides are 7 | ",
                "Solution",
                "x=2",
            ]
        );
        assert_eq!(
            lines("3(t-1)=5t+4"),
            [
                "Expand and collect like terms | 3*t-3=5*t+4",
                "Subtract 5t from both sides | -2*t-3=4",
                "Add 3 to both sides | -2*t=7",
                "Divide both sides by −2 | t=-7/2",
                "Check: for t = −7/2, both sides are −27/2 | ",
                "Solution",
                "t=-7/2",
            ]
        );
        assert_eq!(lines("solve(0.5x+1.2=3,x)")[..2], ["Subtract 1.2 from both sides | 0.5*x=1.8", "Multiply both sides by 2 | x=3.6"]);
        assert_eq!(lines("x/2+1=x/3")[0], "Multiply both sides by 6 | 3*x+6=2*x");
    }

    #[test]
    fn quadratic() {
        assert_eq!(
            lines("solve(x^2-5x+6=0,x)"),
            [
                "Work out the discriminant D = b² − 4ac, with a = 1, b = −5 and c = 6 | D=(-5)^2-4*1*6 ; D=1",
                "D is positive, so there are two solutions: x = (−b ± √D) / (2a) | x=(5-sqrt(1))/(2*1) ; x=(5+sqrt(1))/(2*1)",
                "Simplify | x=2 ; x=3",
                "Check: for x = 2, both sides are 0 | ",
                "Check: for x = 3, both sides are 0 | ",
                "Solutions",
                "x=2",
                "x=3",
            ]
        );
        assert!(lines("solve(x^2=8,x)").contains(&"Simplify | x=-2*sqrt(2) ; x=2*sqrt(2)".to_string()));
        assert_eq!(lines("2x^2=6x")[2], "Factor out x | x*(x-3)=0");
        assert_eq!(lines("(x-1)*(2x+3)=0")[1], "Solve each of these | x=1 ; x=-3/2");
        assert_eq!(lines("x^2+x+1=0").last().unwrap(), "There is no real solution");
    }

    #[test]
    fn no_steps() {
        for input in [
            "solve(x=5,x)", "2x+3", "solve(x^3=x+1,x)", "solve(1/x=2,x)", "solve(sin(x)=1,x)", "x+y=1", "a:=2",
            "solve(x^2>4,x)", "solve([x+y=2,x-y=0],[x,y])", "solve(pi*x=2,x)", "1=1", "solve(2*x=3,2)", "solve(,x)",
            "solve(x^2=1,x,1)", "2x=_(km)", "solve(9e30*x=1,x)", "solve(x^(1/2)=2,x)", "x/0=1", "0^0*x=x",
        ] {
            assert_eq!(equation(input, &[]), None, "{input}");
        }
    }

    #[test]
    fn decimals_become_fractions() {
        assert_eq!(without_decimals("0.5x1+2*x^2-1.25(x+3)/2.0"), "(1/2)*x1+2*x^2-(5/4)*(x+3)/(2/1)");
    }

    #[test]
    fn square_roots() {
        for (n, q, m) in [(1, 1, 1), (12, 2, 3), (50, 5, 2), (72, 6, 2), (97, 1, 97), (10007 * 10007, 10007, 1), (2 * 10007 * 10007, 10007, 2)] {
            assert_eq!(square_root(Rat::whole(n)), Some((Rat::whole(q), m)), "{n}");
        }
        assert_eq!(square_root(Rat::new(3, 4).unwrap()), Some((Rat::new(1, 2).unwrap(), 3)));
        assert_eq!(square_root(Rat::new(1, 3).unwrap()), Some((Rat::new(1, 3).unwrap(), 3)));
    }
}
