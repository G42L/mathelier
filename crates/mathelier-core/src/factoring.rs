//! Factoring polynomials, step by step. The CAS checks that every line is
//! equal to what was typed, see [`crate::steps`].

use crate::document::split_items;
use crate::eval::is_reserved;
use crate::parse::{names, parse};
use crate::steps::{gcd, known, square_root, without_values_of, Answer, Poly, Rat, Reader, Step, Worked, ONE, ZERO};
use cas_core::{COMPLEX, POLAR};
use std::cell::Cell;
use std::collections::BTreeMap;

const MAX_NUMBER: i128 = 1_000_000;

struct Factoring<'a> {
    x: &'a str,
    typed: &'a str,
    /// In front of everything.
    number: Rat,
    /// What can't be factored further, with powers.
    done: Vec<(Poly, usize)>,
    todo: Vec<(Poly, usize)>,
    steps: Vec<Step>,
    checks: Vec<String>,
}

fn whole(n: i128) -> Rat {
    Rat::whole(n)
}

impl Factoring<'_> {
    fn text(&self, p: &Poly) -> String {
        p.text(self.x)
    }

    /// `2*(x-1)^2*(x+3)`
    fn product(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        let sign = if self.number == whole(-1) { "-" } else { "" };
        if self.number != ONE && sign.is_empty() {
            let text = self.number.text(false);
            parts.push(if self.number.d == 1 { text } else { format!("({text})") });
        }
        let mut all: Vec<&(Poly, usize)> = self.done.iter().chain(&self.todo).collect();
        all.sort_by_key(|(p, _)| !p.is_single());
        for (p, times) in all {
            let bare = self.text(p);
            let one = if p.is_single() && p.leading() == ONE { bare } else { format!("({bare})") };
            parts.push(if *times == 1 { one } else { format!("{one}^{times}") });
        }
        if parts.is_empty() { self.number.text(false) } else { format!("{sign}{}", parts.join("*")) }
    }

    fn step(&mut self, text: String, before: Vec<String>) {
        let mut lines = before;
        let line = self.product();
        if lines.last() != Some(&line) {
            lines.push(line);
        }
        for l in &lines {
            self.checks.push(format!("({l})-({})", self.typed));
        }
        self.steps.push(Step { text, lines });
    }

    fn add_done(&mut self, p: Poly, times: usize) {
        match self.done.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += times,
            None => self.done.push((p, times)),
        }
    }

    /// `rest` stands for a part of the whole line.
    fn within(&self, times: usize, part: &str) -> Vec<String> {
        // Beside other factors, such a line would be hard to read.
        if times == 1 && self.done.is_empty() && self.todo.is_empty() && self.number == ONE {
            vec![part.to_string()]
        } else {
            Vec::new()
        }
    }

    fn quadratic(&mut self, p: Poly, times: usize) -> Option<()> {
        let (a, b, c) = (p.at(2).n, p.at(1).n, p.at(0).n);
        let square = |n: i128| square_root(whole(n)).filter(|(_, rest)| n > 0 && *rest == 1).map(|(q, _)| q.n);
        let linear = |k: i128, m: i128| Poly(vec![whole(m), whole(k)]);
        if let (0, Some(s), Some(t)) = (b, square(a), square(-c)) {
            let line = format!("({})^2-{t}^2", Poly(vec![ZERO, whole(s)]).text(self.x));
            let lines = self.within(times, &line);
            self.add_done(linear(s, -t), times);
            self.add_done(linear(s, t), times);
            self.step(tr!("A difference of two squares: a² − b² = (a − b)·(a + b)"), lines);
            return Some(());
        }
        let d = b.checked_mul(b)?.checked_sub(a.checked_mul(c)?.checked_mul(4)?)?;
        if d < 0 {
            let text = tr!("{0} is never zero, so it can't be factored with real numbers", p.inline(self.x));
            self.add_done(p, times);
            self.steps.push(Step { text, lines: Vec::new() });
            return Some(());
        }
        if d == 0 {
            let (s, t) = (square(a)?, square(c)?);
            let t = if b < 0 { -t } else { t };
            self.add_done(linear(s, t), 2 * times);
            let text = if b < 0 {
                tr!("A perfect square: a² − 2ab + b² = (a − b)²")
            } else {
                tr!("A perfect square: a² + 2ab + b² = (a + b)²")
            };
            self.step(text, Vec::new());
            return Some(());
        }
        // Without whole numbers, the zeros say more than this method.
        let root = square(d)?;
        let (m, n) = ((b - root) / 2, (b + root) / 2);
        let (m, n) = if m.abs() <= n.abs() { (m, n) } else { (n, m) };
        let shown = |n: i128| if n < 0 { format!("−{}", -n) } else { n.to_string() };
        if a == 1 {
            self.add_done(linear(1, m), times);
            self.add_done(linear(1, n), times);
            let text = tr!("Look for two numbers with the product {0} and the sum {1}: they are {2} and {3}", shown(c), shown(b), shown(m), shown(n));
            self.step(text, Vec::new());
            return Some(());
        }
        // ax² + mx + nx + c = g(…)x + h(…)
        let g = gcd(a, m);
        let inner = linear(a / g, m / g);
        let h = n / (a / g);
        let sign = |n: i128| if n < 0 { "-" } else { "+" };
        let x = self.x;
        let term = |n: i128| if n.abs() == 1 { format!("{}{x}", sign(n)) } else { format!("{}{}*{x}", sign(n), n.abs()) };
        let split = format!("{}{}{}{}{}", Poly(vec![ZERO, ZERO, whole(a)]).text(x), term(m), term(n), sign(c), c.abs());
        let first = Poly(vec![ZERO, whole(g)]).text(x);
        let grouped = format!("{first}*({0}){1}{2}*({0})", inner.text(x), sign(h), h.abs());
        let mut lines = self.within(times, &split);
        lines.extend(self.within(times, &grouped));
        if lines.is_empty() {
            // Checked all the same, against its own part.
            for l in [&split, &grouped] {
                self.checks.push(format!("({l})-({})", p.text(x)));
            }
            lines = vec![format!("{}={split}", p.text(x)), format!("{}={grouped}", p.text(x))];
            self.add_done(inner, times);
            self.add_done(linear(g, h), times);
            let result = self.product();
            self.checks.push(format!("({result})-({})", self.typed));
            lines.push(result);
        } else {
            self.add_done(inner, times);
            self.add_done(linear(g, h), times);
            let result = self.product();
            lines.push(result);
            for l in &lines {
                self.checks.push(format!("({l})-({})", self.typed));
            }
        }
        let text = tr!(
            "Look for two numbers with the product {0}·{1} = {2} and the sum {3}: they are {4} and {5}. Split the middle term with them and take out common factors",
            shown(a), if c < 0 { format!("({})", shown(c)) } else { shown(c) }, shown(a * c), shown(b), shown(m), shown(n),
        );
        self.steps.push(Step { text, lines });
        Some(())
    }

    /// A zero `n/d` of a polynomial with whole numbers.
    fn zero(p: &Poly) -> Option<Rat> {
        let divisors = |n: i128| (1..=n.abs().min(MAX_NUMBER)).take(2_000).filter(move |d| n % d == 0);
        let mut all: Vec<Rat> = Vec::new();
        for n in divisors(p.at(0).n) {
            for d in divisors(p.leading().n).filter(|d| gcd(n, *d) == 1) {
                all.extend([Rat::new(n, d)?, Rat::new(-n, d)?]);
            }
        }
        // Whole and small ones are tried first on paper, too.
        all.sort_by_key(|r| (r.d, r.n.abs(), r.n < 0));
        all.into_iter().find(|r| p.value(*r) == Some(ZERO))
    }

    fn higher(&mut self, p: Poly, times: usize) -> Option<()> {
        let even = p.0.iter().enumerate().all(|(k, c)| k % 2 == 0 || *c == ZERO);
        if even && p.degree() == 4 {
            let (a, b, c) = (p.at(4).n, p.at(2).n, p.at(0).n);
            let d = b.checked_mul(b)?.checked_sub(a.checked_mul(c)?.checked_mul(4)?)?;
            if let Some((root, 1)) = square_root(whole(d)).filter(|_| d >= 0) {
                // As in a quadratic for x², with whole numbers in both factors.
                let zero = Rat::new(-b - root.n, 2 * a)?;
                let one = Poly(vec![whole(-zero.n), ZERO, whole(zero.d)]);
                let other = p.over(&one)?;
                self.todo.push((one, times));
                self.todo.push((other, times));
                let square = format!("{}²", self.x);
                self.step(tr!("Only even powers: factor it like a quadratic in {0}", square), Vec::new());
                return Some(());
            }
            return None;
        }
        let r = Self::zero(&p)?;
        let factor = Poly(vec![whole(-r.n), whole(r.d)]);
        let rest = p.over(&factor)?;
        self.checks.push(format!("subst({},{}={})", self.text(&p), self.x, r.text(false)));
        self.add_done(factor.clone(), times);
        self.todo.push((rest, times));
        let shown = r.text(false).replace('-', "−");
        let text = tr!("Try small numbers: {0} is zero for {1} = {2}. So divide by {3}", p.inline(self.x), self.x, shown, factor.inline(self.x));
        self.step(text, Vec::new());
        Some(())
    }
}

/// Steps for `factor(x^2-5x+6)`.
pub fn factoring(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let typed = input.trim().strip_prefix("factor(")?.strip_suffix(')')?;
    if setup.iter().any(|s| s == COMPLEX || s == POLAR) || typed.contains(['=', '<', '>', '.', '[']) {
        return None;
    }
    let typed = match split_items(typed)[..] {
        [one] => one.trim(),
        _ => return None,
    };
    let ast = parse(typed).ok()?;
    let known = known(setup);
    let all = names(typed);
    let mut free = all.iter().filter(|n| !known.contains_key(*n));
    let x = free.next()?;
    if free.any(|n| n != x) || is_reserved(x) || !without_values_of(x, &known) {
        return None;
    }
    let reader = Reader { x, known: &known, work: Cell::new(0) };
    let p = reader.poly(&ast, &BTreeMap::new(), 0)?;
    if p.degree() < 2 {
        return None;
    }
    let mut f = Factoring { x, typed, number: ONE, done: Vec::new(), todo: Vec::new(), steps: Vec::new(), checks: Vec::new() };
    if !reader.is_tidy(&ast) {
        let line = f.text(&p);
        f.checks.push(format!("({line})-({typed})"));
        f.steps.push(Step { text: tr!("Expand and collect like terms"), lines: vec![line] });
    }
    // A number in front, so that the rest has small whole numbers.
    let under = p.denominator()?;
    let top = p.0.iter().try_fold(0, |g, c| Some(gcd(g, c.mul(whole(under))?.n)))? * p.leading().n.signum();
    let number = Rat::new(top, under)?;
    let mut rest = p.times(ONE.div(number)?)?;
    if rest.0.iter().any(|c| c.n.abs() > MAX_NUMBER) {
        return None;
    }
    let zeros = rest.0.iter().take_while(|c| **c == ZERO).count();
    if number != ONE || zeros > 0 {
        f.number = number;
        rest = Poly(rest.0[zeros..].to_vec());
        if zeros > 0 {
            f.done.push((Poly(vec![ZERO, ONE]), zeros));
        }
        let shown = if number == ONE || number == whole(-1) || number.d != 1 {
            let power = Poly([vec![ZERO; zeros], vec![ONE]].concat()).inline(x);
            match (number, zeros) {
                (ONE, _) => power,
                (n, 0) => n.text(false).replace('-', "−"),
                (n, _) if n.d == 1 => format!("−{power}"),
                (n, _) => format!("{}·{power}", n.text(false).replace('-', "−")),
            }
        } else {
            Poly([vec![ZERO; zeros], vec![number]].concat()).inline(x)
        };
        if rest.degree() == 0 {
            return None;
        }
        f.todo.push((rest, 1));
        f.step(tr!("Take out the common factor {0}", shown), Vec::new());
    } else {
        f.todo.push((rest, 1));
    }
    while let Some((p, times)) = f.todo.pop() {
        match p.degree() {
            0 => {}
            1 => f.add_done(p, times),
            2 => f.quadratic(p, times)?,
            _ => f.higher(p, times)?,
        }
        if f.steps.len() > 12 {
            return None;
        }
    }
    let ours = f.product();
    f.checks.push(format!("({ours})-({exact})"));
    // The CAS goes on where only roots help.
    if exact.contains(['√', '.']) || f.steps.is_empty() {
        return None;
    }
    let answer = Answer { exact: exact.into(), approx: None };
    Some(Worked::formula(input.trim().into(), tr!("Factored"), f.steps, vec![answer], f.checks))
}
