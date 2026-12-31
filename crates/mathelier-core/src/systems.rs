//! Systems of linear equations, step by step: unknowns are eliminated one by
//! one, and the found numbers put back in. The CAS checks every line, see
//! [`crate::steps`].

use crate::document::{format_number, split_items};
use crate::eval::{constant, is_reserved, Definitions};
use crate::parse::{names, parse, Ast, Op};
use crate::steps::{gcd, known, sides, without_values_of, Answer, Known, Rat, Step, Worked, ONE, ZERO};
use std::collections::BTreeMap;

const MAX_UNKNOWNS: usize = 3;
const MAX_WORK: usize = 2_000;
const MAX_NUMBER: i128 = 1_000_000;

/// `2x − y = 3`: a number for each unknown, and the right side.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    a: Vec<Rat>,
    right: Rat,
}

impl Line {
    fn combine(&self, m: Rat, o: &Line, n: Rat) -> Option<Line> {
        let mix = |a: Rat, b: Rat| a.mul(m)?.add(b.mul(n)?);
        Some(Line {
            a: self.a.iter().zip(&o.a).map(|(a, b)| mix(*a, *b)).collect::<Option<_>>()?,
            right: mix(self.right, o.right)?,
        })
    }

    fn times(&self, m: Rat) -> Option<Line> {
        self.combine(m, self, ZERO)
    }

    fn is_empty(&self) -> bool {
        self.a.iter().all(|c| *c == ZERO)
    }

    /// The left side; numbers in `given` take the place of their unknowns.
    fn left(&self, unknowns: &[&str], given: &[Option<Rat>]) -> String {
        let mut out = String::new();
        for ((c, x), value) in self.a.iter().zip(unknowns).zip(given) {
            if *c == ZERO {
                continue;
            }
            if !out.is_empty() || c.n < 0 {
                out.push(if c.n < 0 { '-' } else { '+' });
            }
            let size = c.abs();
            let factor = match value {
                Some(v) if v.n < 0 || v.d != 1 => format!("({})", v.text(false)),
                Some(v) => v.text(false),
                None => x.to_string(),
            };
            match size == ONE {
                true => out.push_str(&factor),
                false if size.d == 1 => out.push_str(&format!("{}*{factor}", size.n)),
                false => out.push_str(&format!("({})*{factor}", size.text(false))),
            }
        }
        if out.is_empty() { "0".into() } else { out }
    }
}

/// Reads `2x+y-3` as numbers for the unknowns and what is left.
pub(crate) struct Linear;

impl Linear {
    pub(crate) fn read(ast: &Ast, unknowns: &[&str], known: &Known) -> Option<(Vec<Rat>, Rat)> {
        let line = Reader { unknowns, known, work: 0 }.read(ast, &BTreeMap::new(), 0)?;
        Some((line.a, line.right))
    }
}

struct Reader<'a> {
    unknowns: &'a [&'a str],
    known: &'a Known,
    work: usize,
}

impl Reader<'_> {
    /// `None` for whatever isn't linear with fractions. The right side of the
    /// result holds the constant.
    fn read(&mut self, ast: &Ast, given: &BTreeMap<&str, Line>, depth: usize) -> Option<Line> {
        self.work += 1;
        if depth > 60 || self.work > MAX_WORK {
            return None;
        }
        let number = |right| Line { a: vec![ZERO; self.unknowns.len()], right };
        Some(match ast {
            Ast::Num(v) => number(Rat::typed(*v)?),
            Ast::Neg(a) => self.read(a, given, depth + 1)?.times(Rat::whole(-1))?,
            Ast::Name(name) => {
                if let Some(line) = given.get(name.as_str()) {
                    return Some(line.clone());
                }
                if let Some(i) = self.unknowns.iter().position(|x| x == name) {
                    let mut line = number(ZERO);
                    line.a[i] = ONE;
                    return Some(line);
                }
                let (params, body) = self.known.get(name)?;
                return params.is_empty().then(|| self.read(body, &BTreeMap::new(), depth + 6))?;
            }
            Ast::Bin(op, a, b) => {
                let (a, b) = (self.read(a, given, depth + 1)?, self.read(b, given, depth + 1)?);
                match op {
                    Op::Add => a.combine(ONE, &b, ONE)?,
                    Op::Sub => a.combine(ONE, &b, Rat::whole(-1))?,
                    Op::Mul if b.is_empty() => a.times(b.right)?,
                    Op::Mul if a.is_empty() => b.times(a.right)?,
                    Op::Div if b.is_empty() => a.times(ONE.div(b.right)?)?,
                    _ => return None,
                }
            }
            Ast::Call(name, args) => {
                let args = args.iter().map(|a| self.read(a, given, depth + 1)).collect::<Option<Vec<_>>>()?;
                let (params, body) = self.known.get(name)?;
                if params.len() != args.len() {
                    return None;
                }
                let given = params.iter().map(String::as_str).zip(args).collect();
                self.read(body, &given, depth + 6)?
            }
            _ => return None,
        })
    }
}


struct Solver<'a> {
    x: &'a [&'a str],
    /// All equations, which are called (1), (2) and so on.
    lines: Vec<Line>,
    steps: Vec<Step>,
    checks: Vec<String>,
}

impl Solver<'_> {
    fn write(&self, line: &Line, given: &[Option<Rat>]) -> String {
        format!("{}={}", line.left(self.x, given), line.right.text(false))
    }

    fn plain(&self, line: &Line) -> String {
        self.write(line, &vec![None; self.x.len()])
    }

    fn step(&mut self, text: String, lines: Vec<String>) {
        self.steps.push(Step { text, lines });
    }

    /// Adds a line `is`, which `m·(i) + n·(k)` leads to.
    fn combine(&mut self, x: usize, i: usize, k: usize) -> Option<usize> {
        let (a, b) = (self.lines[i].a[x], self.lines[k].a[x]);
        let g = gcd(a.n, b.n);
        // Whole numbers, because fractions have been cleared.
        let (mut m, mut n) = (b.n / g, -a.n / g);
        if m < 0 {
            (m, n) = (-m, -n);
        }
        let new = self.lines[i].combine(Rat::whole(m), &self.lines[k], Rat::whole(n))?;
        if new.a.iter().chain([&new.right]).any(|c| c.n.abs() > MAX_NUMBER) {
            return None;
        }
        let part = |m: i128, i: usize| if m == 1 { format!("({})", i + 1) } else { format!("{m}·({})", i + 1) };
        let sign = if n < 0 { "−" } else { "+" };
        let how = format!("{} {sign} {}", part(m, i), part(n.abs(), k));
        let none = vec![None; self.x.len()];
        self.checks.push(format!(
            "({m})*(({})-({}))+({n})*(({})-({}))-(({})-({}))",
            self.lines[i].left(self.x, &none), self.lines[i].right.text(false),
            self.lines[k].left(self.x, &none), self.lines[k].right.text(false),
            new.left(self.x, &none), new.right.text(false),
        ));
        let shown = self.plain(&new);
        self.lines.push(new);
        let number = self.lines.len();
        self.step(tr!("Eliminate {0}: {1} gives equation {2}", self.x[x], how, format!("({number})")), vec![shown]);
        Some(number - 1)
    }

    /// The value of the only unknown that isn't given yet.
    fn solve(&mut self, i: usize, given: &mut [Option<Rat>]) -> Option<()> {
        let line = self.lines[i].clone();
        let x = (0..self.x.len()).find(|k| line.a[*k] != ZERO && given[*k].is_none())?;
        let mut right = line.right;
        for (c, v) in line.a.iter().zip(given.iter()) {
            if let Some(v) = v {
                right = right.add(c.mul(*v)?.neg())?;
            }
        }
        let value = right.div(line.a[x])?;
        let name = format!("({})", i + 1);
        let used = line.a.iter().zip(given.iter()).any(|(c, v)| *c != ZERO && v.is_some());
        let filled = self.write(&line, given);
        let solved = format!("{}={}", self.x[x], value.text(false));
        if used {
            self.checks.push(format!("subst({},{solved})-({})", line.left(self.x, given), line.right.text(false)));
            self.step(tr!("Put what is known into {0} and solve for {1}", name, self.x[x]), vec![filled, solved]);
        } else if filled != solved {
            self.step(tr!("Solve {0} for {1}", name, self.x[x]), vec![solved]);
        }
        given[x] = Some(value);
        Some(())
    }
}

/// Steps for `solve([x+y=3,x-y=1],[x,y])`, also as `linsolve`.
pub fn system(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let input = input.trim();
    let inner = input.strip_prefix("solve(").or_else(|| input.strip_prefix("linsolve("))?.strip_suffix(')')?;
    let list = |t: &str| t.trim().strip_prefix('[')?.strip_suffix(']').map(str::to_string);
    let [equations, unknowns] = split_items(inner)[..] else { return None };
    let (equations, unknowns) = (list(equations)?, list(unknowns)?);
    let typed: Vec<&str> = split_items(&equations).into_iter().map(str::trim).collect();
    let x: Vec<&str> = split_items(&unknowns).into_iter().map(str::trim).collect();
    let n = x.len();
    let known = known(setup);
    let fine = |x: &&str| !is_reserved(x) && names(x) == [*x] && without_values_of(x, &known);
    let different = (0..n).all(|i| !x[..i].contains(&x[i]));
    if !(2..=MAX_UNKNOWNS).contains(&n) || typed.len() != n || !x.iter().all(fine) || !different {
        return None;
    }

    let mut s = Solver { x: &x, lines: Vec::new(), steps: Vec::new(), checks: Vec::new() };
    let mut reader = Reader { unknowns: &x, known: &known, work: 0 };
    let none = vec![None; n];
    let mut pairs = Vec::new();
    for equation in &typed {
        let (l, r) = sides(equation)?;
        let mut read = |t: &str| reader.read(&parse(t).ok()?, &BTreeMap::new(), 0);
        let whole = read(l)?.combine(ONE, &read(r)?, Rat::whole(-1))?;
        let line = Line { right: whole.right.neg(), ..whole };
        if line.is_empty() {
            return None;
        }
        let under = line.a.iter().chain([&line.right]).try_fold(ONE, |m, c| Some(Rat { n: 1, d: m.common(*c)? }))?;
        let by = Rat::whole(under.d);
        let line = line.times(by)?;
        s.checks.push(format!("({})*(({l})-({r}))-(({})-({}))", by.n, line.left(&x, &none), line.right.text(false)));
        s.lines.push(line);
        pairs.push((l, r));
    }
    let numbers: Vec<String> = (1..=n).map(|i| format!("({i})")).collect();
    let tidy: Vec<String> = s.lines.iter().map(|l| s.plain(l)).collect();
    s.step(tr!("Write the unknowns on the left and number the equations: {0}", numbers.join(", ")), tidy);

    // Elimination. Every unknown but the last leaves an equation behind that
    // gives its value later.
    let mut active: Vec<usize> = (0..n).collect();
    let mut later: Vec<usize> = Vec::new();
    let mut left: Vec<usize> = (0..n).collect();
    let mut dependent = false;
    while left.len() > 1 {
        let cost = |k: &usize| {
            let with: Vec<i128> = active.iter().map(|i| s.lines[*i].a[*k].n.abs()).filter(|c| *c != 0).collect();
            (with.is_empty(), with.len(), with.iter().max().copied(), with.iter().sum::<i128>())
        };
        let k = *left.iter().min_by_key(|k| cost(k))?;
        let with: Vec<usize> = active.iter().copied().filter(|i| s.lines[*i].a[k] != ZERO).collect();
        let pivot = *with.iter().min_by_key(|i| s.lines[**i].a[k].n.abs())?;
        let mut next: Vec<usize> = active.iter().copied().filter(|i| s.lines[*i].a[k] == ZERO).collect();
        for other in with.into_iter().filter(|i| *i != pivot) {
            let (first, second) = (pivot.min(other), pivot.max(other));
            let new = s.combine(k, first, second)?;
            if s.lines[new].is_empty() {
                if s.lines[new].right != ZERO {
                    let conclusion = tr!("This is never true: there is no solution");
                    return (exact == "[]").then(|| Worked::formula(input.into(), conclusion, s.steps, Vec::new(), s.checks));
                }
                dependent = true;
            }
            next.push(new);
        }
        later.push(pivot);
        left.retain(|i| *i != k);
        active = next;
        if dependent {
            break;
        }
    }

    // What the CAS found has to be the same.
    let rows = list(exact)?;
    let found = list(&rows).unwrap_or(rows);
    let items: Vec<String> = split_items(&found).into_iter().map(|i| i.trim().to_string()).collect();
    if items.len() != n {
        return None;
    }
    let all: Vec<String> = x.iter().zip(&items).map(|(x, v)| format!("{x}={v}")).collect();
    if dependent {
        // With three unknowns, there would be more to say.
        if n != 2 {
            return None;
        }
        for (l, r) in &pairs {
            s.checks.push(format!("subst(({l})-({r}),[{}])", all.join(",")));
        }
        let conclusion = tr!("This is always true: there are infinitely many solutions, one for every {0}", x[usize::from(items[0] != x[0])]);
        let answers = all.iter().zip(&x).filter(|(a, x)| **a != format!("{x}={x}")).map(|(a, _)| Answer { exact: a.clone(), approx: None }).collect();
        return Some(Worked::formula(input.into(), conclusion, s.steps, answers, s.checks));
    }

    let mut given = vec![None; n];
    s.solve(*active.first()?, &mut given)?;
    for i in later.into_iter().rev() {
        s.solve(i, &mut given)?;
    }
    let values = given.iter().copied().collect::<Option<Vec<Rat>>>()?;
    let ours: Vec<String> = x.iter().zip(&values).map(|(x, v)| format!("{x}={}", v.text(false))).collect();
    for (l, r) in &pairs {
        s.checks.push(format!("subst(({l})-({r}),[{}])", ours.join(",")));
    }
    for (v, item) in values.iter().zip(&items) {
        if input.contains('.') {
            // Then the CAS rounds.
            let theirs = constant(&parse(item).ok()?, &Definitions::new()).ok()?;
            if (theirs - v.value()).abs() > 1e-9 * (1.0 + theirs.abs()) {
                return None;
            }
        } else {
            s.checks.push(format!("({})-({item})", v.text(false)));
        }
    }
    let proof: Vec<String> = s.lines[..n].iter().map(|l| s.write(l, &given)).collect();
    s.step(tr!("Check: with these numbers, every equation is true"), proof);
    let answers = ours
        .iter()
        .zip(&values)
        .map(|(o, v)| Answer { exact: o.clone(), approx: (v.d != 1).then(|| format_number(v.value(), 7)) })
        .collect();
    Some(Worked::formula(input.into(), tr!("Solution"), s.steps, answers, s.checks))
}
