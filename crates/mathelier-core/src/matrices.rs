//! Determinants, reduced row echelon forms and inverses of matrices with
//! fractions, step by step. The CAS checks every line, see [`crate::steps`].

use crate::document::split_items;
use crate::parse::parse;
use crate::steps::{known, Answer, Known, Rat, Step, Worked, ONE, ZERO};
use crate::systems::Linear;

const MAX_ROWS: usize = 4;
const MAX_COLUMNS: usize = 6;
const MAX_NUMBER: i128 = 1_000_000;

type Rows = Vec<Vec<Rat>>;

fn list(text: &str) -> Option<Vec<&str>> {
    let text = text.trim();
    let text = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(text).trim();
    let text = text.strip_prefix("matrix").unwrap_or(text);
    let inner = text.strip_prefix('[')?.strip_suffix(']')?;
    Some(split_items(inner).into_iter().map(str::trim).collect())
}

/// `[[1,2],[3,4]]`, or the name of a matrix.
fn read(text: &str, setup: &[String], known: &Known) -> Option<Rows> {
    let text = text.trim();
    let start = format!("{text}:=");
    let text = setup.iter().find_map(|l| l.strip_prefix(&start)).unwrap_or(text);
    let rows = list(text)?;
    let cell = |c: &str| {
        let (_, v) = Linear::read(&parse(c).ok()?, &[], known)?;
        (v.n.abs() <= MAX_NUMBER && v.d <= MAX_NUMBER).then_some(v)
    };
    let rows: Rows = rows.into_iter().map(|r| list(r)?.into_iter().map(cell).collect()).collect::<Option<_>>()?;
    let columns = rows.first()?.len();
    let fits = (1..=MAX_ROWS).contains(&rows.len()) && (1..=MAX_COLUMNS).contains(&columns);
    (fits && rows.iter().all(|r| r.len() == columns)).then_some(rows)
}

fn text(rows: &Rows) -> String {
    let rows: Vec<String> =
        rows.iter().map(|r| format!("[{}]", r.iter().map(|c| c.text(false)).collect::<Vec<_>>().join(","))).collect();
    format!("[{}]", rows.join(","))
}

fn bracket(r: Rat) -> String {
    if r.n < 0 || r.d != 1 { format!("({})", r.text(false)) } else { r.text(false) }
}

/// For a sentence: `−1/2`.
fn said(r: Rat) -> String {
    r.text(false).replace('-', "−")
}

/// Zero if two matrices are the same.
fn difference(a: &str, b: &str) -> String {
    format!("norm({a}-({b}))")
}

struct Worker {
    rows: Rows,
    steps: Vec<Step>,
    checks: Vec<String>,
}

impl Worker {
    fn row(i: usize) -> String {
        tr!("R{0}", i + 1)
    }

    /// Another matrix with the same reduced form.
    fn step(&mut self, said: String, before: &str) {
        let now = text(&self.rows);
        self.checks.push(difference(&format!("rref({now})"), &format!("rref({before})")));
        self.steps.push(Step { text: said, lines: vec![now] });
    }

    /// To the reduced form, using the first `columns` columns. Answers how
    /// many rows aren't zero there.
    fn reduce(&mut self, columns: usize) -> Option<usize> {
        let mut top = 0;
        for column in 0..columns {
            if top == self.rows.len() {
                break;
            }
            let Some(best) = (top..self.rows.len()).filter(|i| self.rows[*i][column] != ZERO).min_by_key(|i| {
                let c = self.rows[*i][column];
                (c != ONE, c.abs() != ONE, *i)
            }) else {
                continue;
            };
            let before = text(&self.rows);
            let mut done = Vec::new();
            if best != top {
                self.rows.swap(best, top);
                done.push(tr!("swap {0} and {1}", Self::row(top), Self::row(best)));
            }
            let pivot = self.rows[top][column];
            if pivot != ONE {
                for c in &mut self.rows[top] {
                    *c = c.div(pivot)?;
                }
                done.push(tr!("divide {0} by {1}", Self::row(top), said(pivot)));
            }
            if !done.is_empty() {
                let text = tr!("Get a 1 in column {0}: {1}", column + 1, done.join(", "));
                self.step(text, &before);
            }
            let before = text(&self.rows);
            let pivot = self.rows[top].clone();
            let mut done = Vec::new();
            for i in (0..self.rows.len()).filter(|i| *i != top) {
                let factor = self.rows[i][column];
                if factor == ZERO {
                    continue;
                }
                for (c, p) in self.rows[i].iter_mut().zip(&pivot) {
                    *c = c.add(p.mul(factor)?.neg())?;
                }
                let size = if factor.abs() == ONE { String::new() } else { format!("{}·", said(factor.abs())) };
                let sign = if factor.n < 0 { "+" } else { "−" };
                done.push(format!("{} {sign} {size}{}", Self::row(i), Self::row(top)));
            }
            if !done.is_empty() {
                let text = tr!("Get zeros in the rest of column {0}: {1}", column + 1, done.join(", "));
                self.step(text, &before);
            }
            if self.rows.iter().flatten().any(|c| c.n.abs() > MAX_NUMBER || c.d > MAX_NUMBER) {
                return None;
            }
            top += 1;
        }
        Some(top)
    }
}

fn two_by_two(m: &Rows) -> Option<(String, Rat)> {
    let [a, b, c, d] = [m[0][0], m[0][1], m[1][0], m[1][1]];
    let value = a.mul(d)?.add(b.mul(c)?.neg())?;
    Some((format!("{}*{}-{}*{}", bracket(a), bracket(d), bracket(b), bracket(c)), value))
}

fn determinant(m: Rows, input: &str, typed: &str, exact: &str) -> Option<Worked> {
    let mut steps = Vec::new();
    let mut checks = vec![difference(&text(&m), typed)];
    let n = m.len();
    if !(2..=3).contains(&n) || m[0].len() != n {
        return None;
    }
    let value = if n == 2 {
        let (line, value) = two_by_two(&m)?;
        checks.push(format!("({line})-det({typed})"));
        steps.push(Step { text: tr!("For two rows, det = a·d − b·c"), lines: vec![line] });
        value
    } else {
        // Along the row with the most zeros.
        let row = (0..3).max_by_key(|i| (m[*i].iter().filter(|c| **c == ZERO).count(), std::cmp::Reverse(*i)))?;
        let mut first = String::new();
        let mut second = String::new();
        let mut parts = Vec::new();
        let mut value = ZERO;
        for column in (0..3).filter(|c| m[row][*c] != ZERO) {
            let minor: Rows = (0..3)
                .filter(|i| *i != row)
                .map(|i| (0..3).filter(|c| *c != column).map(|c| m[i][c]).collect())
                .collect();
            let plus = (row + column) % 2 == 0;
            let sign = if plus { if first.is_empty() { "" } else { "+" } } else { "-" };
            let (line, small) = two_by_two(&minor)?;
            let front = bracket(m[row][column]);
            first += &format!("{sign}{front}*det({})", text(&minor));
            second += &format!("{sign}{front}*{}", bracket(small));
            checks.push(format!("({line})-det({})", text(&minor)));
            parts.push(format!("det({})={line}", text(&minor)));
            let part = m[row][column].mul(small)?;
            value = value.add(if plus { part } else { part.neg() })?;
        }
        if first.is_empty() {
            steps.push(Step { text: tr!("Row {0} has only zeros, so the determinant is 0", row + 1), lines: Vec::new() });
        } else {
            checks.push(format!("({first})-det({typed})"));
            checks.push(format!("({second})-det({typed})"));
            steps.push(Step {
                text: tr!("Expand along row {0}: each number times the determinant of what is left without its row and column, with the signs + − +, − + −, + − +", row + 1),
                lines: vec![first],
            });
            steps.push(Step { text: tr!("Work out the small ones with a·d − b·c"), lines: parts });
            steps.push(Step { text: tr!("Put them in"), lines: vec![second] });
        }
        value
    };
    checks.push(format!("({})-({exact})", value.text(false)));
    let answer = Answer { exact: exact.into(), approx: None };
    Some(Worked::formula(input.into(), tr!("Determinant"), steps, vec![answer], checks))
}

/// Steps for `det(A)`, `rref(A)` and `inv(A)`.
pub fn matrix(input: &str, setup: &[String], exact: &str) -> Option<Worked> {
    let input = input.trim();
    let known = known(setup);
    let argument = |name: &str| input.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')').map(str::trim);
    if input.contains('.') {
        return None;
    }
    if let Some(typed) = argument("det") {
        return determinant(read(typed, setup, &known)?, input, typed, exact);
    }
    if let Some(typed) = argument("rref") {
        let rows = read(typed, setup, &known)?;
        let mut w = Worker { rows, steps: Vec::new(), checks: Vec::new() };
        w.checks.push(difference(&text(&w.rows), typed));
        w.reduce(w.rows[0].len())?;
        w.checks.push(difference(&text(&w.rows), exact));
        if w.steps.is_empty() {
            return None;
        }
        let answer = Answer { exact: exact.into(), approx: None };
        return Some(Worked::formula(input.into(), tr!("Reduced form"), w.steps, vec![answer], w.checks));
    }
    let typed = argument("inv")?;
    let rows = read(typed, setup, &known)?;
    let n = rows.len();
    if n != rows[0].len() || !(2..=3).contains(&n) {
        return None;
    }
    let mut w = Worker { rows, steps: Vec::new(), checks: Vec::new() };
    w.checks.push(difference(&text(&w.rows), typed));
    for (i, row) in w.rows.iter_mut().enumerate() {
        row.extend((0..n).map(|k| if i == k { ONE } else { ZERO }));
    }
    let start = text(&w.rows);
    w.step(tr!("Write the identity matrix on the right"), &start);
    if w.reduce(n)? != n {
        return None;
    }
    let inverse: Rows = w.rows.iter().map(|r| r[n..].to_vec()).collect();
    w.steps.push(Step { text: tr!("Now the identity is on the left, and the inverse on the right"), lines: vec![text(&inverse)] });
    w.checks.push(difference(&text(&inverse), exact));
    let answer = Answer { exact: exact.into(), approx: None };
    Some(Worked::formula(input.into(), tr!("Inverse"), w.steps, vec![answer], w.checks))
}
