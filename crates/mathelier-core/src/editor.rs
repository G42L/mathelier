//! Cursor and key presses for a two-dimensional formula.

use crate::math::{is_constant, is_word, linear, to_json, Kind, Node, Row};
use crate::pretty::pretty;
use serde::Deserialize;
use serde_json::{json, Value};

/// The unknowns of a new system, by the number of its equations.
const UNKNOWNS: [(usize, &str); 3] = [(2, "x,y"), (3, "x,y,z"), (4, "x,y,z,t")];

/// Keeps drawing and recursion bounded.
const MAX_NODES: usize = 2_000;
const MAX_DEPTH: usize = 20;
const MAX_UNDO: usize = 100;
/// Rows and columns of a matrix made with keys.
const MAX_SIDE: usize = 20;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Action {
    Left,
    Right,
    Up,
    Down,
    Backspace,
    Clear,
    Undo,
    /// Plain characters, such as `7`, `x` or `≔`.
    Type { text: String },
    /// `sin` gives `sin(▯)`; `after` follows inside the brackets, as `,x`.
    Call { name: String, #[serde(default)] after: String },
    /// A template, by the name used for drawing.
    Insert { template: Template },
    /// An empty matrix.
    Matrix { rows: usize, columns: usize },
    /// These change the matrix that the cursor is in. New ones go after the
    /// row or column of the cursor.
    AddRow,
    AddColumn,
    RemoveRow,
    RemoveColumn,
    /// A formula as it is, such as `u(n+1)`.
    Put { text: String },
    /// A result to use in the formula.
    Paste { text: String },
    /// Replaces everything.
    Set { text: String },
    /// Box index and slot for each level, then the position in that row.
    Move { path: Vec<(usize, usize)>, pos: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    Frac, Power, Square, Sqrt, Root, Paren, List, Abs, Integral, Definite, Derivative, Sum, Limit,
    Matrix2, Matrix3,
    /// Two equations and their unknowns, ready to solve.
    System,
    /// Two cases, the second for everything else.
    Piecewise,
    /// `e^(i·▯)`
    Turn,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    root: Row,
    path: Vec<(usize, usize)>,
    pos: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Editor {
    state: State,
    undo: Vec<State>,
}

fn row_at<'a>(mut row: &'a Row, path: &[(usize, usize)]) -> Option<&'a Row> {
    for (i, slot) in path {
        match row.get(*i)? {
            Node::Box(_, slots) => row = slots.get(*slot)?,
            Node::Char(_) => return None,
        }
    }
    Some(row)
}

fn count(row: &Row) -> usize {
    row.iter()
        .map(|n| match n {
            Node::Char(_) => 1,
            Node::Box(_, slots) => 1 + slots.iter().map(count).sum::<usize>(),
        })
        .sum()
}

fn depth(row: &Row) -> usize {
    row.iter()
        .map(|n| match n {
            Node::Char(_) => 0,
            Node::Box(_, slots) => 1 + slots.iter().map(depth).max().unwrap_or(0),
        })
        .max()
        .unwrap_or(0)
}

/// First row that must be filled in but is empty.
fn gap(row: &Row, path: &mut Vec<(usize, usize)>) -> bool {
    for (i, node) in row.iter().enumerate() {
        if let Node::Box(kind, slots) = node {
            for (s, slot) in slots.iter().enumerate() {
                path.push((i, s));
                let may_be_empty = *kind == Kind::List || kind.open_end() && s + 1 == slots.len();
                if slot.is_empty() && !may_be_empty || gap(slot, path) {
                    return true;
                }
                path.pop();
            }
        }
    }
    false
}

impl State {
    fn row(&self) -> &Row {
        row_at(&self.root, &self.path).expect("the cursor is always valid")
    }

    fn row_mut(&mut self) -> &mut Row {
        let mut row = &mut self.root;
        for (i, slot) in &self.path {
            match &mut row[*i] {
                Node::Box(_, slots) => row = &mut slots[*slot],
                Node::Char(_) => unreachable!("the cursor is always valid"),
            }
        }
        row
    }

    /// The box the cursor is in.
    fn parent(&self) -> Option<(Kind, &Vec<Row>, usize)> {
        let ((i, slot), above) = self.path.split_last()?;
        match &row_at(&self.root, above)?[*i] {
            Node::Box(kind, slots) => Some((*kind, slots, *slot)),
            Node::Char(_) => None,
        }
    }

    fn insert(&mut self, nodes: Row) {
        let pos = self.pos;
        self.pos += nodes.len();
        self.row_mut().splice(pos..pos, nodes);
    }

    /// Goes into the box at `index` of the current row.
    fn enter(&mut self, index: usize, slot: usize, at_end: bool) {
        self.path.push((index, slot));
        self.pos = if at_end { self.row().len() } else { 0 };
    }

    /// Goes to another row of the box the cursor is in.
    fn change_slot(&mut self, slot: usize, pos: usize) {
        self.path.last_mut().expect("inside a box").1 = slot;
        self.pos = pos.min(self.row().len());
    }

    fn leave(&mut self, after: bool) {
        if let Some((i, _)) = self.path.pop() {
            self.pos = i + usize::from(after);
        }
    }

    fn right(&mut self) {
        match self.row().get(self.pos) {
            Some(Node::Box(..)) => self.enter(self.pos, 0, false),
            Some(Node::Char(_)) => self.pos += 1,
            None => match self.parent() {
                Some((_, slots, slot)) if slot + 1 < slots.len() => self.change_slot(slot + 1, 0),
                Some(_) => self.leave(true),
                None => {}
            },
        }
    }

    fn left(&mut self) {
        if self.pos > 0 {
            match &self.row()[self.pos - 1] {
                Node::Box(_, slots) => {
                    let last = slots.len() - 1;
                    self.enter(self.pos - 1, last, true);
                }
                Node::Char(_) => self.pos -= 1,
            }
        } else if let Some((_, _, slot)) = self.parent() {
            if slot > 0 {
                self.change_slot(slot - 1, usize::MAX);
            } else {
                self.leave(false);
            }
        }
    }

    fn vertical(&mut self, up: bool) {
        // An exponent next to the cursor.
        if up {
            for i in [Some(self.pos), self.pos.checked_sub(1)].into_iter().flatten() {
                if matches!(self.row().get(i), Some(Node::Box(Kind::Sup, _))) {
                    self.enter(i, 0, i < self.pos);
                    return;
                }
            }
        }
        // Otherwise the nearest enclosing box with a row in that direction.
        let mut state = self.clone();
        while let Some((kind, slots, slot)) = state.parent() {
            if kind == Kind::Sup && !up {
                state.leave(true);
                *self = state;
                return;
            }
            if let Some(target) = kind.vertical(slot, up).filter(|t| *t < slots.len()) {
                let pos = state.pos;
                state.change_slot(target, pos);
                *self = state;
                return;
            }
            state.leave(true);
        }
    }

    fn backspace(&mut self) {
        if self.pos > 0 {
            let index = self.pos - 1;
            match &self.row()[index] {
                Node::Char(_) => {
                    self.pos = index;
                    self.row_mut().remove(index);
                }
                Node::Box(kind, slots) => {
                    let content = kind.content();
                    if content.iter().all(|s| slots[*s].is_empty()) && kind.columns().is_none() {
                        self.pos = index;
                        self.row_mut().remove(index);
                    } else {
                        let slot = content.last().copied().unwrap_or(slots.len() - 1);
                        self.enter(index, slot, true);
                    }
                }
            }
            return;
        }
        let Some((kind, slots, slot)) = self.parent() else { return };
        if kind.columns().is_some() && slots.iter().any(|s| !s.is_empty()) {
            // Never drop a filled matrix or system by accident.
            if slot > 0 {
                self.change_slot(slot - 1, usize::MAX);
            }
            return;
        }
        // The start of a box: remove the box and keep its content.
        let content = kind.content();
        let before: usize = content.iter().filter(|s| **s < slot).map(|s| slots[*s].len()).sum();
        let kept: Row = content.iter().flat_map(|s| slots[*s].clone()).collect();
        self.leave(false);
        let pos = self.pos;
        self.row_mut().splice(pos..=pos, kept);
        self.pos = pos + before;
    }

    /// Takes the operand just before the cursor: `2x²` from `1+2x²`.
    fn take_operand(&mut self) -> Row {
        let pos = self.pos;
        let row = self.row();
        let start = row[..pos]
            .iter()
            .rposition(|n| matches!(n, Node::Char(c) if !is_word(*c) && !is_constant(*c) && *c != '!'))
            .map_or(0, |i| i + 1);
        self.pos = start;
        self.row_mut().drain(start..pos).collect()
    }

    fn template(&mut self, template: Template) {
        let x = || vec![Node::Char('x')];
        let e = Row::new;
        let (kind, slots, slot) = match template {
            Template::Frac => {
                let numerator = self.take_operand();
                let slot = usize::from(!numerator.is_empty());
                (Kind::Frac, vec![numerator, e()], slot)
            }
            Template::Power | Template::Square => {
                if self.pos > 0 && matches!(self.row()[self.pos - 1], Node::Box(Kind::Sup, _)) {
                    // Continue in the exponent that is already there.
                    self.enter(self.pos - 1, 0, true);
                    if template == Template::Square {
                        self.insert(vec![Node::Char('2')]);
                    }
                    return;
                }
                if template == Template::Square {
                    self.insert(vec![Node::Box(Kind::Sup, vec![vec![Node::Char('2')]])]);
                    return;
                }
                (Kind::Sup, vec![e()], 0)
            }
            Template::Sqrt => (Kind::Sqrt, vec![e()], 0),
            Template::Root => (Kind::Root, vec![e(), e()], 0),
            Template::Paren => (Kind::Paren, vec![e()], 0),
            Template::List => (Kind::List, vec![e()], 0),
            Template::Abs => (Kind::Abs, vec![e()], 0),
            Template::Integral => (Kind::Integral, vec![e(), x()], 0),
            Template::Definite => (Kind::Definite, vec![e(), e(), e(), x()], 0),
            Template::Derivative => (Kind::Derivative, vec![x(), e()], 1),
            Template::Sum => (Kind::Sum, vec![vec![Node::Char('k')], e(), e(), e()], 1),
            Template::Limit => (Kind::Limit, vec![x(), e(), e()], 1),
            Template::Matrix2 => (Kind::Matrix(2), vec![e(); 4], 0),
            Template::Matrix3 => (Kind::Matrix(3), vec![e(); 9], 0),
            Template::Piecewise => (Kind::Piecewise, vec![e(); 4], 0),
            Template::Turn => {
                let power = Node::Box(Kind::Sup, vec![vec![Node::Char('ⅈ'), Node::Char('·')]]);
                self.insert(vec![Node::Char('ℯ'), power]);
                self.enter(self.pos - 1, 0, true);
                return;
            }
            Template::System => {
                self.system();
                return;
            }
        };
        self.insert(vec![Node::Box(kind, slots)]);
        self.enter(self.pos - 1, slot, true);
    }

    /// An empty system of two equations. It comes with `solve` and the
    /// unknowns, unless the cursor already is at the start of a `solve`.
    fn system(&mut self) {
        let chars = |t: &str| -> Row { t.chars().map(Node::Char).collect() };
        let system = || Node::Box(Kind::System, vec![Row::new(); 2]);
        let unknowns = || Node::Box(Kind::List, vec![chars(UNKNOWNS[0].1)]);
        let solving = self.pos == 0
            && self.path.split_last().is_some_and(|((i, _), above)| {
                let before = &row_at(&self.root, above).expect("the cursor is always valid")[..*i];
                before.ends_with(&chars("solve"))
            });
        if solving {
            if *self.row() == chars(",x") {
                self.row_mut()[1] = unknowns();
            }
            self.insert(vec![system()]);
            self.enter(self.pos - 1, 0, true);
        } else {
            self.insert(chars("solve"));
            self.insert(vec![Node::Box(Kind::Paren, vec![vec![system(), Node::Char(','), unknowns()]])]);
            self.enter(self.pos - 1, 0, false);
            self.enter(0, 0, true);
        }
    }

    /// The innermost matrix, system or list of cases around the cursor: how
    /// deep it is, its columns, its cells and the cell of the cursor.
    fn matrix(&self) -> Option<(usize, usize, usize, usize)> {
        (0..self.path.len()).rev().find_map(|level| {
            let (i, slot) = self.path[level];
            match row_at(&self.root, &self.path[..level])?.get(i)? {
                Node::Box(kind, cells) => kind.columns().map(|columns| (level, columns, cells.len(), slot)),
                Node::Char(_) => None,
            }
        })
    }

    fn resize_matrix(&mut self, action: &Action) {
        let Some((level, columns, count, slot)) = self.matrix() else { return };
        let (rows, row, column) = (count / columns, slot / columns, slot % columns);
        if !self.is_matrix(level) && matches!(action, Action::AddColumn | Action::RemoveColumn) {
            return;
        }
        // The new size, and the cell for the cursor.
        let (width, row, column) = match action {
            // Another case starts with its value.
            Action::AddRow if rows < MAX_SIDE => (columns, row + 1, if self.is_matrix(level) { column } else { 0 }),
            Action::AddColumn if columns < MAX_SIDE => (columns + 1, row, column + 1),
            Action::RemoveRow if rows > 1 => (columns, row.min(rows - 2), column),
            Action::RemoveColumn if columns > 1 => (columns - 1, row, column.min(columns - 2)),
            _ => return,
        };
        let old_row = slot / columns;
        let old_column = slot % columns;
        let index = self.path[level].0;
        self.path.truncate(level);
        let Node::Box(kind, cells) = &mut self.row_mut()[index] else { unreachable!("found above") };
        if matches!(kind, Kind::Matrix(_)) {
            *kind = Kind::Matrix(width);
        }
        let system = *kind == Kind::System;
        match action {
            Action::AddRow => {
                let at = (old_row + 1) * columns;
                cells.splice(at..at, vec![Row::new(); columns]);
            }
            Action::RemoveRow => {
                cells.drain(old_row * columns..(old_row + 1) * columns);
            }
            // From the last row to the first, so that places don't shift.
            Action::AddColumn => (0..rows).rev().for_each(|r| cells.insert(r * columns + old_column + 1, Row::new())),
            _ => (0..rows).rev().for_each(|r| {
                cells.remove(r * columns + old_column);
            }),
        }
        if system {
            let rows = cells.len();
            self.match_unknowns(index, rows);
        }
        self.enter(index, row * width + column, true);
    }

    fn is_matrix(&self, level: usize) -> bool {
        let row = row_at(&self.root, &self.path[..level]);
        matches!(row.and_then(|r| r.get(self.path[level].0)), Some(Node::Box(Kind::Matrix(_), _)))
    }

    /// Another equation usually means another unknown. The list after the
    /// system at `index` only changes if it is one that came with the system.
    fn match_unknowns(&mut self, index: usize, rows: usize) {
        let list = |names: &str| Node::Box(Kind::List, vec![names.chars().map(Node::Char).collect()]);
        let Some((_, new)) = UNKNOWNS.iter().find(|(n, _)| *n == rows) else { return };
        let row = self.row_mut();
        if row.get(index + 1) == Some(&Node::Char(','))
            && row.get(index + 2).is_some_and(|n| UNKNOWNS.iter().any(|(_, names)| *n == list(names)))
        {
            row[index + 2] = list(new);
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Left => self.left(),
            Action::Right => self.right(),
            Action::Up => self.vertical(true),
            Action::Down => self.vertical(false),
            Action::Backspace => self.backspace(),
            Action::Clear => *self = State::default(),
            Action::Undo => unreachable!("handled by the editor"),
            Action::Type { text } => {
                // A closing bracket steps out of the brackets it would close.
                if text == ")" {
                    let mut out = self.clone();
                    while let Some((kind, ..)) = out.parent() {
                        out.leave(true);
                        if kind == Kind::Paren {
                            *self = out;
                            return;
                        }
                    }
                    return;
                }
                self.insert(text.chars().filter(|c| !c.is_control()).map(Node::Char).collect());
            }
            Action::Call { name, after } => {
                self.insert(name.chars().map(Node::Char).collect());
                let inside = after.chars().map(Node::Char).collect();
                self.insert(vec![Node::Box(Kind::Paren, vec![inside])]);
                self.enter(self.pos - 1, 0, false);
            }
            Action::Insert { template } => self.template(template),
            Action::Matrix { rows, columns } => {
                let (rows, columns) = (rows.clamp(1, MAX_SIDE), columns.clamp(1, MAX_SIDE));
                self.insert(vec![Node::Box(Kind::Matrix(columns), vec![Row::new(); rows * columns])]);
                self.enter(self.pos - 1, 0, true);
            }
            Action::AddRow | Action::AddColumn | Action::RemoveRow | Action::RemoveColumn => self.resize_matrix(&action),
            Action::Put { text } => self.insert(pretty(&plain(&text))),
            Action::Paste { text } => {
                let row = pretty(&text);
                let single = row.iter().all(|n| matches!(n, Node::Char(c) if is_word(*c))) || row.len() == 1;
                if single || self.root.is_empty() {
                    self.insert(row);
                } else {
                    self.insert(vec![Node::Box(Kind::Paren, vec![row])]);
                }
            }
            Action::Set { text } => {
                let root = pretty(&text);
                *self = State { pos: root.len(), root, path: Vec::new() };
            }
            Action::Move { path, pos } => {
                if let Some(row) = row_at(&self.root, &path) {
                    self.pos = pos.min(row.len());
                    self.path = path;
                }
            }
        }
    }
}

/// A formula copied from elsewhere, written as here: `2 × (x − 1)²` is
/// `2*(x-1)^2`.
fn plain(text: &str) -> String {
    const RAISED: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";
    let mut out = String::new();
    let mut gap = false;
    let mut chars = text.trim().trim_start_matches('=').chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() || matches!(c, '\u{200b}' | '\u{2061}' | '\u{2062}' | '\u{feff}') {
            gap = true;
            continue;
        }
        // Only between two names or numbers does a space mean something.
        if gap && is_word(c) && out.ends_with(is_word) {
            out.push('*');
        }
        gap = false;
        if let Some(digit) = RAISED.chars().position(|r| r == c) {
            let mut power = digit.to_string();
            while let Some(d) = chars.peek().and_then(|n| RAISED.chars().position(|r| r == *n)) {
                power += &d.to_string();
                chars.next();
            }
            out += &format!("^{power}");
            continue;
        }
        match c {
            '×' | '⋅' | '·' | '∙' | '∗' => out.push('*'),
            '÷' | '∕' | '⁄' => out.push('/'),
            '−' | '–' | '‐' => out.push('-'),
            '≤' => out += "<=",
            '≥' => out += ">=",
            '≠' => out += "!=",
            '≔' => out += ":=",
            'π' => out += "pi",
            '∞' => out += "inf",
            '½' => out += "(1/2)",
            _ => out.push(c),
        }
    }
    out
}

impl Editor {
    pub fn apply(&mut self, action: Action) {
        if action == Action::Undo {
            if let Some(previous) = self.undo.pop() {
                self.state = previous;
            }
            return;
        }
        let before = self.state.clone();
        self.state.apply(action);
        if self.state.root == before.root {
            return;
        }
        if count(&self.state.root) > MAX_NODES || depth(&self.state.root) > MAX_DEPTH {
            self.state = before;
            return;
        }
        self.undo.push(before);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
    }

    pub fn text(&self) -> Result<String, String> {
        linear(&self.state.root)
    }

    pub fn go_to_gap(&mut self) {
        let mut path = Vec::new();
        if gap(&self.state.root, &mut path) {
            self.state.path = path;
            self.state.pos = 0;
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "row": to_json(&self.state.root, Some((&self.state.path, self.state.pos))),
            "empty": self.state.root.is_empty(),
            "text": self.text().unwrap_or_default(),
            // Rows and columns of the matrix, system or list of cases that
            // the cursor is in.
            "matrix": self.state.matrix().map(|(_, columns, cells, _)| [cells / columns, columns]),
            "wide": self.state.matrix().is_some_and(|(level, ..)| self.state.is_matrix(level)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{compile, Curve, Definitions};
    use crate::pretty::try_pretty;

    /// Presses keys written as words: `frac`, `right`, `sin(`, `x`, ...
    fn press(keys: &str) -> Editor {
        let mut e = Editor::default();
        for k in keys.split(' ') {
            let template = serde_json::from_value::<Template>(json!(k));
            e.apply(match k {
                "left" => Action::Left,
                "right" => Action::Right,
                "up" => Action::Up,
                "down" => Action::Down,
                "back" => Action::Backspace,
                "undo" => Action::Undo,
                "+row" => Action::AddRow,
                "+column" => Action::AddColumn,
                "-row" => Action::RemoveRow,
                "-column" => Action::RemoveColumn,
                "u(n)" => Action::Put { text: k.into() },
                "1by3" => Action::Matrix { rows: 1, columns: 3 },
                _ if template.is_ok() => Action::Insert { template: template.unwrap() },
                _ if k.len() > 1 && k.ends_with('(') => {
                    Action::Call { name: k.trim_end_matches('(').into(), after: String::new() }
                }
                _ => Action::Type { text: k.into() },
            });
        }
        e
    }

    #[test]
    fn formulas_from_elsewhere() {
        for (copied, expected) in [
            (" 2 × (x − 1)² ÷ 3\n", "(2*(x-1)^2)/3"),
            ("= 3 + 4", "3+4"),
            ("x¹² − 5", "x^12-5"),
            ("2 x + a b", "2x+a*b"),
            ("f(x) ≔ x² + 1", "f(x):=x^2+1"),
            ("sin(x)/x", "sin(x)/x"),
            ("√(x + 1) · π", "sqrt(x+1)*pi"),
            ("x ≤ 2", "x<=2"),
            ("integrate(x^2, x, 0, 1)", "integrate(x^2,x,0,1)"),
            ("solve(2x + 3 = 7, x)", "solve(2x+3=7,x)"),
            ("1.5e-3", "1.5*10^(-3)"),
            ("3_km / 2_h", "(3_km)/(2_h)"),
        ] {
            let mut e = Editor::default();
            e.apply(Action::Put { text: copied.into() });
            assert_eq!(e.text().as_deref(), Ok(expected), "{copied}");
            // What is copied from here can be pasted, too.
            let mut again = Editor::default();
            again.apply(Action::Put { text: expected.into() });
            assert_eq!(again.text(), e.text(), "{copied}");
        }
    }

    #[track_caller]
    fn check(keys: &str, expected: &str) {
        assert_eq!(press(keys).text().as_deref(), Ok(expected), "{keys}");
    }

    #[test]
    fn typing_formulas() {
        check("1 frac 2", "1/2");
        check("frac 1 down 2 right x", "(1/2)*x");
        check("x power 2 right + 1", "x^2+1");
        check("x power 2 down + 1", "x^2+1");
        check("1 + 2 x frac 3", "1+(2x)/3");
        check("sin( x ) square", "sin(x)^2");
        check("sin square paren x", "sin(x)^2");
        check("sin power − 1 right paren x", "asin(x)");
        check("sqrt x + 1 right 2", "sqrt(x+1)*2");
        check("root 3 right x", "surd(x,3)");
        check("integral x · sin( x", "integrate(x*sin(x),x)");
        check("definite 0 up π right x", "integrate(x,x,0,pi)");
        check("sum 1 up ∞ right 1 frac k square", "sum(1/(k^2),k,1,inf)");
        check("limit 0 right sin( x ) frac x", "limit(sin(x)/x,x,0)");
        check("derivative x square", "diff(x^2,x)");
        check("f paren x ) ≔ a x", "f(x):=ax");
        check("matrix2 1 right 2 right 3 right 4", "[[1,2],[3,4]]");
        check("2 π", "2*pi");
        check("2 ℯ power x", "2*e^x");
        check("π x", "pi*x");
        check("paren x + 1 ) paren x − 1", "(x+1)*(x-1)");
        check("x square paren x", "x^2*(x)");
        check("2 turn π frac 3", "2*e^(i*(pi/3))");
        check("2 e 3", "2*e3");
        check("x square power 3", "x^23");
        check("3 ! square", "(3!)^2");
        check("abs x − 1", "abs(x-1)");
        check("x ≤ 2", "x<=2");
        check("3 + u(n) frac 2", "3+u(n)/2");
        check("2 u(n) square", "2u(n)^2");
    }

    #[test]
    fn deleting() {
        check("1 2 back", "1");
        check("1 frac 2 left back", "12");
        check("sqrt x left back", "x");
        check("1 frac back", "1");
        check("1 frac 2 right back back 3", "1/3");
        check("a integral back", "a");
        check("x power back", "x");
        check("1 frac 2 undo 3", "1/3");
        // A filled matrix doesn't vanish when deleting at its start.
        check("matrix2 1 right 2 right 3 right 4 left left left left left left left back back back", "[[1,2],[3,4]]");
    }

    #[test]
    fn matrices_of_any_size() {
        check("1by3 1 right 2 right 3", "[[1,2,3]]");
        check("1by3 1 right 2 right 3 +row 6 left left 5 left left 4", "[[1,2,3],[4,5,6]]");
        check("matrix2 1 right 2 right 3 right 4 up +column 5 down 6", "[[1,2,5],[3,4,6]]");
        check("matrix2 1 right 2 right 3 right 4 -column", "[[1],[3]]");
        check("matrix2 1 right 2 right 3 right 4 -row", "[[1,2]]");
        check("matrix2 1 right 2 right 3 right 4 -row -row -column -column", "[[1]]");
        check("matrix2 1 right 2 right 3 right 4 up -row 5", "[[3,45]]");
        check("matrix2 1 right 2 right 3 right 4 -row undo", "[[1,2],[3,4]]");
        // From deep inside a cell, and beside other things.
        check("2 matrix2 1 right 2 right 3 right 1 frac x -row right + 1", "2*[[1,2]]+1");
        check("x +row -column", "x");
        assert_eq!(press("matrix2 1 +column").to_json()["matrix"], json!([2, 3]));
        assert_eq!(press("matrix2 1 frac 2").to_json()["matrix"], json!([2, 2]));
        assert_eq!(press("x").to_json()["matrix"], Value::Null);
        let wide = format!("matrix2{}{}", " +row".repeat(50), " +column".repeat(50));
        assert_eq!(press(&wide).to_json()["matrix"], json!([20, 20]));
    }

    #[test]
    fn systems_and_cases() {
        check("system x + y = 3 down x − y = 1", "solve([x+y=3,x-y=1],[x,y])");
        check("system x = 1 down y = 2 +row z = 3", "solve([x=1,y=2,z=3],[x,y,z])");
        check("system x = 1 down y = 2 +row -row", "solve([x=1,y=2],[x,y])");
        check("system x = 1 down x = 2 right right right right right right back a", "solve([x=1,x=2],[x,a])");
        check("solve( , x left left system x = 1 down y = 2", "solve([x=1,y=2],[x,y])");
        check("solve( system x = 1 down y = 2", "solve([x=1,y=2])");
        // Unknowns of one's own stay.
        check("system a = 1 down b = 2 right right right right right right back b left left left left left left +row a = 3", "solve([a=1,b=2,a=3],[x,b])");
        check("piecewise x square right x < 0 right − x", "piecewise(x<0,x^2,-x)");
        check("piecewise 1 right 0 < x < 1 right 2 right x > 3", "piecewise(0<x<1,1,x>3,2)");
        check("f paren x ) ≔ piecewise 1 right x < 0 right 2 right x < 1 +row 3", "f(x):=piecewise(x<0,1,x<1,2,3)");
        check("piecewise 1 right x < 0 right 2 -row", "piecewise(x<0,1)");
        check("piecewise 1 +column right x < 0 right 2", "piecewise(x<0,1,2)");
        check("piecewise 7 right right x -row -row", "(7)");
        check("a piecewise back", "a");
        assert_eq!(press("piecewise 1").to_json()["matrix"], json!([2, 2]));
        assert_eq!(press("piecewise 1").to_json()["wide"], json!(false));
        assert_eq!(press("matrix2 1").to_json()["wide"], json!(true));
        // Only the last condition may be missing.
        let mut e = press("piecewise 1 right right 2");
        assert!(e.text().is_err());
        e.go_to_gap();
        e.apply(Action::Type { text: "x>5".into() });
        assert_eq!(e.text().as_deref(), Ok("piecewise(x>5,1,2)"));
        for text in [
            "solve([x+y=3,x-y=1],[x,y])", "piecewise(x<0,-x,x^2)", "piecewise(0<=x<1,x,x>1,2)",
            "2*piecewise(x<0,1,2)+3", "f(x):=piecewise(x<0 and x>-1,1,2)",
        ] {
            let mut e = Editor::default();
            e.apply(Action::Set { text: text.into() });
            assert_eq!(e.text().as_deref(), Ok(text));
            assert!(e.state.root.iter().any(|n| matches!(n, Node::Box(..))), "{text}");
        }
    }

    #[test]
    fn gaps_are_reported_and_found() {
        let mut e = press("1 frac 2 right + frac 3");
        assert!(e.text().is_err());
        e.go_to_gap();
        e.apply(Action::Type { text: "4".into() });
        assert_eq!(e.text().as_deref(), Ok("1/2+3/4"));
        assert!(press("power 2").text().is_err());
        assert!(Editor::default().text().is_err());
    }

    #[test]
    fn formulas_from_text() {
        for (text, back) in [
            ("1/2*x", "(1/2)*x"),
            ("(a+b)*(a-b)", "(a+b)*(a-b)"),
            ("-x*cos(x)+sin(x)", "-x*cos(x)+sin(x)"),
            ("(x^2)^3", "(x^2)^3"),
            ("a-(b-c)", "a-(b-c)"),
            ("2*√2", "2*sqrt(2)"),
            ("exp(-x^2)", "e^(-x^2)"),
            ("[[1,2],[3,4]]", "[[1,2],[3,4]]"),
            ("[-√2,√2]", "[-sqrt(2),sqrt(2)]"),
            ("f(x):=a*sin(x)", "f(x):=a*sin(x)"),
            ("1.5e-7", "1.5*10^(-7)"),
            ("((x>1)?x^2:-x)", "when(x>1,x^2,-x)"),
            ("sum(k+1,k,1,3)*2", "(sum(k+1,k,1,3))*2"),
            ("x1*y", "x1*y"),
            ("-(-x)", "-(-x)"),
            ("a*-b", "a*(-b)"),
            ("f'(x)*2", "f'(x)*2"),
            ("y''+y", "y''+y"),
        ] {
            assert_eq!(linear(&try_pretty(text).expect(text)).as_deref(), Ok(back), "{text}");
        }
        // Not understood: shown and passed on unchanged.
        for text in ["a{b}", "x$k", "for k from 1", "2+"] {
            assert!(try_pretty(text).is_none(), "{text}");
            assert_eq!(linear(&pretty(text)).as_deref(), Ok(text));
        }
        assert!(try_pretty(&"(".repeat(2000)).is_none());
        assert!(try_pretty(&"-".repeat(2000)).is_none());
        assert!(try_pretty(&"[".repeat(2000)).is_none());
    }

    /// Mashes keys and checks that nothing breaks: the cursor stays valid, and
    /// showing the text as a formula and reading it back keeps its value.
    #[test]
    fn random_keys() {
        const KEYS: &[&str] = &[
            "left", "right", "right", "up", "down", "back", "frac", "power", "square", "sqrt", "root",
            "paren", "abs", "1", "2", "3", "x", "x", "+", "−", "·", "sin(", ")", "π", "ℯ", ".", "!",
            "undo", "list", "integral", "definite", "sum", "limit", "derivative", "matrix2", ",", "=",
            "1by3", "+row", "+column", "-row", "-column", "system", "piecewise", "<",
        ];
        let mut seed = 12345u64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let none = Definitions::new();
        let mut compared = 0;
        for _ in 0..150_000 {
            // Half of the rounds use only keys that give plottable formulas.
            let range = if next(2) == 0 { 27 } else { KEYS.len() };
            let keys: Vec<&str> = (0..3 + next(14)).map(|_| KEYS[next(range)]).collect();
            let keys = keys.join(" ");
            let e = press(&keys);
            e.to_json();
            let Ok(text) = e.text() else { continue };
            let Some(again) = try_pretty(&text) else { continue };
            let back = linear(&again).unwrap_or_else(|m| panic!("{keys}: {text}: {m}"));
            let (Ok(f), Ok(g)) = (compile(&text, &none), compile(&back, &none)) else {
                assert_eq!(compile(&text, &none).is_ok(), compile(&back, &none).is_ok(), "{keys}: {text} / {back}");
                continue;
            };
            for x in [0.3, 1.7] {
                let (a, b) = (f.value(x), g.value(x));
                let same = a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-9 * a.abs();
                assert!(same, "{keys}: {text} = {a}, but {back} = {b}");
            }
            compared += 1;
        }
        assert!(compared > 5_000, "only {compared} formulas compared");
    }
}
