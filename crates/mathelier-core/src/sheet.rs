//! The table: numbers, text and formulas in cells, and whole columns that are
//! calculated from others.
//!
//! In formulas, `B3` is a cell, `B1:B9` a range, and `B` or the column's name
//! stands for the whole column in functions such as `mean(B)`. In a column
//! formula, `B` alone is the value in the same row.

use crate::eval::{constant, Definitions};
use crate::parse::{parse, Ast};
use crate::stats;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_COLUMNS: usize = 26;
pub const MAX_ROWS: usize = 500;
const MAX_CELL_BYTES: usize = 500;
/// Bounds the work for one recalculation.
const MAX_LINKS: usize = 2_000_000;

type At = (usize, usize);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Column {
    /// Empty if the column has none.
    pub name: String,
    /// Calculates every row; empty for a column of typed cells.
    pub formula: String,
    /// What was typed, without trailing empty cells.
    pub cells: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub columns: Vec<Column>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Value {
    #[default]
    Empty,
    Number(f64),
    Text(String),
    Error(String),
}

/// Calculated values, by column.
pub type Values = Vec<Vec<Value>>;

pub fn letter(column: usize) -> char {
    // A damaged file can name any column.
    (b'A' + column.min(25) as u8) as char
}

fn cell_name((column, row): At) -> String {
    format!("{}{}", letter(column), row + 1)
}

/// `12.5`, or `12,5` with a decimal comma.
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let plain = if text.matches(',').count() == 1 && !text.contains('.') { text.replace(',', ".") } else { text.into() };
    let plain = plain.replace('−', "-");
    let numeric = plain.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'));
    plain.parse::<f64>().ok().filter(|v| numeric && v.is_finite())
}

impl Sheet {
    fn column_mut(&mut self, column: usize) -> Result<&mut Column, String> {
        if column >= MAX_COLUMNS {
            return Err(tr!("The table has at most {0} columns", MAX_COLUMNS));
        }
        if self.columns.len() <= column {
            self.columns.resize(column + 1, Column::default());
        }
        Ok(&mut self.columns[column])
    }

    fn trim(&mut self) {
        for c in &mut self.columns {
            while c.cells.last().is_some_and(String::is_empty) {
                c.cells.pop();
            }
        }
        while self.columns.last().is_some_and(|c| *c == Column::default()) {
            self.columns.pop();
        }
    }

    /// For files from elsewhere.
    pub fn repair(&mut self) {
        self.columns.truncate(MAX_COLUMNS);
        let mut names = std::collections::BTreeSet::new();
        for c in &mut self.columns {
            c.cells.truncate(MAX_ROWS);
            let word = c.name.chars().all(|x| x.is_alphanumeric() || x == '_');
            if !word || !names.insert(c.name.clone()) {
                c.name.clear();
            }
        }
    }

    pub fn set_cell(&mut self, (column, row): At, text: &str) -> Result<(), String> {
        if row >= MAX_ROWS {
            return Err(tr!("The table has at most {0} rows", MAX_ROWS));
        }
        if text.len() > MAX_CELL_BYTES {
            return Err(tr!("Too long for a cell"));
        }
        let c = self.column_mut(column)?;
        if !c.formula.is_empty() {
            return Err(tr!("Column {0} is calculated", letter(column)));
        }
        if c.cells.len() <= row {
            c.cells.resize(row + 1, String::new());
        }
        c.cells[row] = text.trim().into();
        self.trim();
        Ok(())
    }

    /// Fills cells from text copied out of a spreadsheet or a CSV file.
    pub fn paste(&mut self, (column, row): At, text: &str) -> Result<(), String> {
        let lines: Vec<&str> = text.trim_end().lines().collect();
        let separator = ['\t', ';'].into_iter().find(|s| text.contains(*s)).or_else(|| {
            // A comma separates columns unless every line reads as one number.
            let decimal = lines.iter().all(|l| l.trim().is_empty() || number(l).is_some());
            (text.contains(',') && !decimal).then_some(',')
        });
        let mut copy = self.clone();
        for (i, line) in lines.iter().enumerate() {
            let cells: Vec<&str> = separator.map_or(vec![*line], |s| line.split(s).collect());
            for (j, cell) in cells.iter().enumerate() {
                copy.set_cell((column + j, row + i), cell.trim().trim_matches('"'))?;
            }
        }
        *self = copy;
        Ok(())
    }

    pub fn set_formula(&mut self, column: usize, formula: &str) -> Result<(), String> {
        let formula = formula.trim().trim_start_matches('=').trim();
        if !formula.is_empty() {
            Formula::parse(formula, self)?;
        }
        let c = self.column_mut(column)?;
        if !formula.is_empty() {
            c.cells.clear();
        }
        c.formula = formula.into();
        self.trim();
        Ok(())
    }

    pub fn set_name(&mut self, column: usize, name: &str) -> Result<(), String> {
        self.column_mut(column)?.name = name.into();
        self.trim();
        Ok(())
    }

    pub fn clear_column(&mut self, column: usize) {
        if let Some(c) = self.columns.get_mut(column) {
            *c = Column::default();
        }
        self.trim();
    }

    /// The column with this name, or this capital letter.
    fn find(&self, name: &str) -> Option<usize> {
        if let Some(i) = self.columns.iter().position(|c| !c.name.is_empty() && c.name == name) {
            return Some(i);
        }
        match name.as_bytes() {
            [c @ b'A'..=b'Z'] => Some((c - b'A') as usize),
            _ => None,
        }
    }

    pub fn named(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| !c.name.is_empty() && c.name == name)
    }

    pub fn has_formulas(&self) -> bool {
        self.columns.iter().any(|c| !c.formula.is_empty() || c.cells.iter().any(|c| c.starts_with('=')))
    }

    /// Calculates every cell. Cells are done in order of dependence, without
    /// recursion, so long chains are no problem.
    pub fn calculate(&self, definitions: &Definitions) -> Values {
        let mut values: Values = self
            .columns
            .iter()
            .map(|c| {
                c.cells
                    .iter()
                    .map(|text| match number(text) {
                        _ if text.is_empty() => Value::Empty,
                        Some(v) => Value::Number(v),
                        None => Value::Text(text.clone()),
                    })
                    .collect()
            })
            .collect();

        // Column formulas first need to know how many rows they fill.
        let mut parsed: Vec<Option<Result<Formula, String>>> = self
            .columns
            .iter()
            .map(|c| (!c.formula.is_empty()).then(|| Formula::parse(&c.formula, self)))
            .collect();
        let lengths = self.lengths(&parsed);
        let mut jobs: HashMap<At, (Formula, bool)> = HashMap::new();
        for (i, c) in self.columns.iter().enumerate() {
            match parsed[i].take() {
                Some(Ok(f)) => {
                    values[i] = vec![Value::Empty; lengths[i]];
                    jobs.extend((0..lengths[i]).map(|row| ((i, row), (f.clone(), true))));
                }
                Some(Err(m)) => values[i] = vec![Value::Error(m)],
                None => {
                    for (row, text) in c.cells.iter().enumerate() {
                        if let Some(text) = text.strip_prefix('=') {
                            match Formula::parse(text, self) {
                                Ok(f) => {
                                    jobs.insert((i, row), (f, false));
                                }
                                Err(m) => values[i][row] = Value::Error(m),
                            }
                        }
                    }
                }
            }
        }

        // Which formulas wait for which: repeatedly calculate those that wait
        // for nothing.
        let mut waiting: HashMap<At, usize> = HashMap::new();
        let mut users: HashMap<At, Vec<At>> = HashMap::new();
        let mut links = 0;
        for (at, (f, by_row)) in &jobs {
            let mut count = 0;
            for used in f.uses(by_row.then_some(at.1), &values) {
                links += 1;
                if jobs.contains_key(&used) {
                    users.entry(used).or_default().push(*at);
                    count += 1;
                }
            }
            waiting.insert(*at, count);
            if links > MAX_LINKS {
                for (c, r) in jobs.keys() {
                    values[*c][*r] = Value::Error(tr!("The table is too large to calculate"));
                }
                return values;
            }
        }
        let mut ready: Vec<At> = waiting.iter().filter(|(_, n)| **n == 0).map(|(at, _)| *at).collect();
        while let Some(at) = ready.pop() {
            waiting.remove(&at);
            let (f, by_row) = &jobs[&at];
            values[at.0][at.1] = f.value(by_row.then_some(at.1), self, &values, definitions);
            for user in users.remove(&at).unwrap_or_default() {
                let n = waiting.get_mut(&user).expect("not calculated yet");
                *n -= 1;
                if *n == 0 {
                    ready.push(user);
                }
            }
        }
        for (c, r) in waiting.into_keys() {
            values[c][r] = Value::Error(tr!("Refers to itself"));
        }
        values
    }

    /// Rows in each column; a calculated one is as long as the longest column
    /// it uses row by row.
    fn lengths(&self, parsed: &[Option<Result<Formula, String>>]) -> Vec<usize> {
        let mut lengths: Vec<usize> = self.columns.iter().map(|c| c.cells.len()).collect();
        // Enough rounds for a chain through every column.
        for _ in 0..self.columns.len() {
            for (i, f) in parsed.iter().enumerate() {
                if let Some(Ok(f)) = f {
                    lengths[i] = f.rows.iter().filter_map(|c| lengths.get(*c)).copied().max().unwrap_or(0);
                }
            }
        }
        // Columns that only use each other get one cell, to show the error.
        let calculated = |c: &usize| parsed.get(*c).is_some_and(Option::is_some);
        let circular: Vec<bool> = parsed
            .iter()
            .zip(&lengths)
            .map(|(f, n)| *n == 0 && matches!(f, Some(Ok(f)) if f.rows.iter().any(calculated)))
            .collect();
        for (n, circular) in lengths.iter_mut().zip(circular) {
            *n += usize::from(circular);
        }
        lengths
    }
}

/// Functions that take ranges and columns, with the names Giac uses.
const TOTALS: &[&str] = &["sum", "mean", "median", "stddev", "stddevp", "variance", "min", "max", "count"];

#[derive(Debug, Clone)]
struct Formula {
    ast: Ast,
    /// Columns whose value in the same row is used.
    rows: Vec<usize>,
}

/// What a name in a formula stands for.
enum Reference {
    Cell(At),
    Range(At, At),
    Column(usize),
}

fn reference(name: &str, sheet: &Sheet) -> Option<Reference> {
    if let Some(code) = name.strip_prefix("_cell") {
        let n: Vec<usize> = code.split('_').filter_map(|p| p.parse().ok()).collect();
        return match n[..] {
            [c, r] => Some(Reference::Cell((c, r))),
            [c, r, c2, r2] => Some(Reference::Range((c, r), (c2, r2))),
            _ => None,
        };
    }
    sheet.find(name).map(Reference::Column)
}

/// Reads `B12` at the start of `text`; returns the cell and its length.
fn read_cell(text: &str) -> Option<(At, usize)> {
    let column = text.bytes().next().filter(u8::is_ascii_alphabetic)?.to_ascii_uppercase() - b'A';
    let digits = text[1..].bytes().take_while(u8::is_ascii_digit).count();
    let row: usize = text[1..1 + digits].parse().ok()?;
    let next = text[1 + digits..].chars().next();
    let ends = !next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '(');
    (ends && (1..=MAX_ROWS).contains(&row)).then_some(((column as usize, row - 1), 1 + digits))
}

/// Replaces cells and ranges by names that the parser accepts.
fn encode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut in_name = false;
    while let Some(c) = rest.chars().next() {
        if !in_name {
            if let Some(((c1, r1), n)) = read_cell(rest) {
                let after = rest[n..].trim_start();
                let range = after.strip_prefix(':').map(str::trim_start).and_then(|t| Some((read_cell(t)?, t)));
                match range {
                    Some((((c2, r2), n2), t)) => {
                        let (left, right) = (c1.min(c2), c1.max(c2));
                        let (top, bottom) = (r1.min(r2), r1.max(r2));
                        out.push_str(&format!("_cell{left}_{top}_{right}_{bottom}"));
                        rest = &t[n2..];
                    }
                    None => {
                        out.push_str(&format!("_cell{c1}_{r1}"));
                        rest = &rest[n..];
                    }
                }
                continue;
            }
        }
        in_name = c.is_alphanumeric() || c == '_';
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

enum Problem {
    /// A cell that is needed has nothing in it.
    Blank(At),
    Message(String),
}

impl Formula {
    fn parse(text: &str, sheet: &Sheet) -> Result<Self, String> {
        let ast = parse(&encode(text)).map_err(|e| e.0)?;
        let mut rows = Vec::new();
        walk(&ast, false, &mut |name, total| {
            if let (Some(Reference::Column(c)), false) = (reference(name, sheet), total) {
                if !rows.contains(&c) {
                    rows.push(c);
                }
            }
        });
        Ok(Self { ast: resolve_names(ast, sheet), rows })
    }

    /// Every cell the formula looks at.
    fn uses(&self, row: Option<usize>, values: &Values) -> Vec<At> {
        let mut found = Vec::new();
        walk(&self.ast, false, &mut |name, total| match decode(name) {
            Some(Reference::Cell(at)) => found.push(at),
            Some(Reference::Range((c1, r1), (c2, r2))) => {
                for c in c1..=c2 {
                    let length = values.get(c).map_or(0, Vec::len);
                    found.extend((r1..=r2.min(length.saturating_sub(1))).map(|r| (c, r)));
                }
            }
            Some(Reference::Column(c)) if total => {
                found.extend((0..values.get(c).map_or(0, Vec::len)).map(|r| (c, r)));
            }
            Some(Reference::Column(c)) => found.extend(row.map(|r| (c, r))),
            None => {}
        });
        found
    }

    fn value(&self, row: Option<usize>, sheet: &Sheet, values: &Values, definitions: &Definitions) -> Value {
        let result = substitute(&self.ast, row, sheet, values, definitions)
            .and_then(|ast| constant(&ast, definitions).map_err(Problem::Message));
        match result {
            Ok(v) if v.is_finite() => Value::Number(v),
            Ok(_) => Value::Error(tr!("Undefined")),
            // A gap in the data is a gap in the calculated column.
            Err(Problem::Blank(_)) if row.is_some() => Value::Empty,
            Err(Problem::Blank(at)) => Value::Error(tr!("{0} is empty", cell_name(at))),
            Err(Problem::Message(m)) => Value::Error(m),
        }
    }
}

/// Column references by number, so that later steps need no names.
fn resolve_names(ast: Ast, sheet: &Sheet) -> Ast {
    let again = |a: Box<Ast>| Box::new(resolve_names(*a, sheet));
    match ast {
        Ast::Name(name) => match reference(&name, sheet) {
            Some(Reference::Column(c)) => Ast::Name(format!("_column{c}")),
            _ => Ast::Name(name),
        },
        Ast::Neg(a) => Ast::Neg(again(a)),
        Ast::Not(a) => Ast::Not(again(a)),
        Ast::Bin(op, a, b) => Ast::Bin(op, again(a), again(b)),
        Ast::Call(name, args) => {
            Ast::Call(name, args.into_iter().map(|a| resolve_names(a, sheet)).collect())
        }
        Ast::Num(_) => ast,
    }
}

fn decode(name: &str) -> Option<Reference> {
    match name.strip_prefix("_column") {
        Some(c) => c.parse().ok().map(Reference::Column),
        None => name.starts_with("_cell").then(|| reference(name, &Sheet::default())).flatten(),
    }
}

/// Visits every name; the flag tells whether it is an argument of a total.
fn walk(ast: &Ast, total: bool, visit: &mut impl FnMut(&str, bool)) {
    match ast {
        Ast::Num(_) => {}
        Ast::Name(name) => visit(name, total),
        Ast::Neg(a) | Ast::Not(a) => walk(a, false, visit),
        Ast::Bin(_, a, b) => {
            walk(a, false, visit);
            walk(b, false, visit);
        }
        Ast::Call(name, args) => {
            for a in args {
                walk(a, TOTALS.contains(&name.as_str()), visit);
            }
        }
    }
}

/// Replaces references and totals by their numbers.
fn substitute(
    ast: &Ast,
    row: Option<usize>,
    sheet: &Sheet,
    values: &Values,
    definitions: &Definitions,
) -> Result<Ast, Problem> {
    let again = |a: &Ast| substitute(a, row, sheet, values, definitions);
    let boxed = |a: &Ast| again(a).map(Box::new);
    let read = |at: At| match values.get(at.0).and_then(|c| c.get(at.1)).unwrap_or(&Value::Empty) {
        Value::Number(v) => Ok(*v),
        Value::Empty => Err(Problem::Blank(at)),
        Value::Text(_) => Err(Problem::Message(tr!("{0} is not a number", cell_name(at)))),
        Value::Error(_) => Err(Problem::Message(tr!("{0} has an error", cell_name(at)))),
    };
    Ok(match ast {
        Ast::Num(_) => ast.clone(),
        Ast::Neg(a) => Ast::Neg(boxed(a)?),
        Ast::Not(a) => Ast::Not(boxed(a)?),
        Ast::Bin(op, a, b) => Ast::Bin(*op, boxed(a)?, boxed(b)?),
        Ast::Name(name) => match decode(name) {
            None => ast.clone(),
            Some(Reference::Cell(at)) => Ast::Num(read(at)?),
            Some(Reference::Column(c)) => match row {
                Some(r) => Ast::Num(read((c, r))?),
                None => {
                    let name = sheet.columns.get(c).map(|c| c.name.clone()).filter(|n| !n.is_empty());
                    let name = name.unwrap_or_else(|| letter(c).to_string());
                    return Err(Problem::Message(tr!("{0} is a whole column: try mean({0})", name)));
                }
            },
            Some(Reference::Range(..)) => {
                return Err(Problem::Message(tr!("A range needs a function, such as sum(A1:A9)")));
            }
        },
        Ast::Call(name, args) if TOTALS.contains(&name.as_str()) => {
            let mut list = Vec::new();
            for a in args {
                let range = match a {
                    Ast::Name(n) => decode(n),
                    _ => None,
                };
                let (from, to) = match range {
                    Some(Reference::Range(from, to)) => (from, to),
                    Some(Reference::Column(c)) => ((c, 0), (c, MAX_ROWS - 1)),
                    _ => {
                        let v = constant(&again(a)?, definitions).map_err(Problem::Message)?;
                        list.push(v);
                        continue;
                    }
                };
                for c in from.0..=to.0 {
                    let Some(column) = values.get(c) else { continue };
                    for r in from.1..=to.1.min(column.len().saturating_sub(1)) {
                        // Totals skip gaps and headings, but not errors.
                        match read((c, r)) {
                            Ok(v) => list.push(v),
                            Err(_) if !matches!(column.get(r), Some(Value::Error(_))) => {}
                            Err(e) => return Err(e),
                        }
                    }
                }
            }
            Ast::Num(total(name, &list).map_err(Problem::Message)?)
        }
        Ast::Call(name, args) => Ast::Call(name.clone(), args.iter().map(again).collect::<Result<_, _>>()?),
    })
}

fn total(name: &str, v: &[f64]) -> Result<f64, String> {
    match name {
        "count" => return Ok(v.len() as f64),
        "sum" => return Ok(v.iter().sum()),
        _ if v.is_empty() => return Err(tr!("There are no numbers")),
        _ => {}
    }
    Ok(match name {
        "mean" => stats::mean(v),
        "median" => stats::median(v),
        "min" => v.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        // As in Giac: stddev and variance divide by n, stddevp by n-1.
        "variance" => stats::variance(v, 0).expect("not empty"),
        "stddev" => stats::variance(v, 0).expect("not empty").sqrt(),
        _ => stats::variance(v, 1).ok_or_else(|| tr!("Needs two numbers"))?.sqrt(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::Definition;

    /// Columns separated by `|`, cells by spaces; `f:` starts a column formula
    /// and `n:` a name.
    fn sheet(text: &str) -> Sheet {
        let mut s = Sheet::default();
        for (c, column) in text.split('|').enumerate() {
            let mut row = 0;
            for item in column.split_whitespace() {
                if let Some(n) = item.strip_prefix("n:") {
                    s.set_name(c, n).unwrap();
                } else if let Some(f) = item.strip_prefix("f:") {
                    s.column_mut(c).unwrap().formula = f.into();
                } else {
                    s.set_cell((c, row), if item == "." { "" } else { item }).unwrap();
                    row += 1;
                }
            }
        }
        s
    }

    fn shown(text: &str) -> String {
        let values = sheet(text).calculate(&Definitions::new());
        let cell = |v: &Value| match v {
            Value::Empty => ".".into(),
            Value::Number(v) => crate::document::format_number(*v, 6),
            Value::Text(t) => t.clone(),
            Value::Error(_) => "!".into(),
        };
        let column = |c: &Vec<Value>| c.iter().map(cell).collect::<Vec<String>>().join(" ");
        values.iter().map(column).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn cells_and_ranges() {
        assert_eq!(shown("1 2 3 =A1+A2*A3"), "1 2 3 7");
        assert_eq!(shown("1 2 3|=sum(A1:A3) =mean(A) =a1/4"), "1 2 3|6 2 0.25");
        assert_eq!(shown("1 2|3 4|=sum(A1:B2) =max(B2:A1,9) =count(A)"), "1 2|3 4|10 9 2");
        assert_eq!(shown("1,5 -2 =A1+A2"), "1.5 -2 -0.5");
        assert_eq!(shown("title 4 6|=mean(A) =A1+1"), "title 4 6|5 !");
        assert_eq!(shown("2026-12-27 1/2"), "2026-12-27 1/2", "only = calculates");
    }

    #[test]
    fn column_formulas() {
        assert_eq!(shown("n:t 1 2 3|f:t^2"), "1 2 3|1 4 9");
        assert_eq!(shown("1 . 3|f:2*A+1|f:B-mean(A)"), "1 . 3|3 . 7|1 . 5");
        assert_eq!(shown("f:B+1|f:C+1|1 2"), "3 4|2 3|1 2");
    }

    #[test]
    fn errors_stay_where_they_are() {
        assert_eq!(shown("=A1"), "!");
        assert_eq!(shown("=A2 =A3 =A1 5"), "! ! ! 5");
        assert_eq!(shown("f:B|f:A"), "!|!");
        assert_eq!(shown("=1/0 =sqrt(-1) =B7 =nothing =sum(A1:A2) =2+ 3"), "! ! ! ! ! ! 3");
        assert_eq!(shown("=sum(A1:A3) 1"), "! 1");
        assert_eq!(shown("=mean(B)"), "!");
    }

    #[test]
    fn definitions_can_be_used() {
        let k = Definition { params: vec![], body: "3".into(), approx: None };
        let f = Definition { params: vec!["u".into()], body: "k*u".into(), approx: None };
        let d = Definitions::from([("k".to_string(), k), ("f".to_string(), f)]);
        assert_eq!(sheet("2 =f(A1)+k").calculate(&d)[0][1], Value::Number(9.0));
    }

    #[test]
    fn long_chains_and_big_tables() {
        let mut s = Sheet::default();
        for c in 0..MAX_COLUMNS {
            for r in 0..MAX_ROWS {
                let text = match (c, r) {
                    (0, 0) => "1".into(),
                    (_, 0) => format!("={}+1", cell_name((c - 1, MAX_ROWS - 1))),
                    _ => format!("={}+1", cell_name((c, r - 1))),
                };
                s.set_cell((c, r), &text).unwrap();
            }
        }
        let v = s.calculate(&Definitions::new());
        assert_eq!(v[MAX_COLUMNS - 1][MAX_ROWS - 1], Value::Number((MAX_COLUMNS * MAX_ROWS) as f64));
    }

    #[test]
    fn pasting() {
        let mut s = Sheet::default();
        s.paste((1, 2), "a\tb\n1\t2\n3\t4\n").unwrap();
        assert_eq!(s.columns[2].cells, ["", "", "b", "2", "4"]);
        let mut s = Sheet::default();
        s.paste((0, 0), "1,5\n2,5").unwrap();
        assert_eq!(s.columns.len(), 1, "decimal commas");
        s.paste((0, 0), "1,2\n3,4\nx,y").unwrap();
        assert_eq!(s.columns[1].cells, ["2", "4", "y"]);
        s.paste((0, 0), "1,5;2\n3;4").unwrap();
        assert_eq!(s.columns[0].cells[0], "1,5");
        let before = s.clone();
        assert!(s.paste((25, 0), "1\t2").is_err());
        assert!(s.paste((0, 499), "1\n2").is_err());
        assert_eq!(s, before, "nothing is half pasted");
    }
}
