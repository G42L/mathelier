//! Two-dimensional formulas: a row holds characters and boxes, and each box
//! holds more rows. Converts a formula to the text Giac reads.

use serde_json::{json, Value};

pub type Row = Vec<Node>;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// One character. Letters and digits in sequence form names and numbers;
    /// `π ℯ ⅈ ∞` are constants and `· − ≔ ≤ ≥ ≠ →` operators.
    Char(char),
    Box(Kind, Vec<Row>),
}

/// The comment lists the rows in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// numerator, denominator
    Frac,
    /// exponent of whatever comes before
    Sup,
    /// body
    Sqrt,
    /// index, body
    Root,
    /// body
    Paren,
    /// items separated by commas
    List,
    /// body
    Abs,
    /// body, variable
    Integral,
    /// lower, upper, body, variable
    Definite,
    /// variable, body
    Derivative,
    /// variable, from, to, body
    Sum,
    /// variable, target, body
    Limit,
    /// cells, row by row; the number is the column count
    Matrix(usize),
    /// equations, one below the other
    System,
    /// value and condition, row by row; without the last condition, the last
    /// value is for everything else
    Piecewise,
}

impl Kind {
    /// The number of columns, for boxes with rows that can be added.
    pub fn columns(self) -> Option<usize> {
        match self {
            Kind::Matrix(columns) => Some(columns),
            Kind::System => Some(1),
            Kind::Piecewise => Some(2),
            _ => None,
        }
    }

    /// Whether the last of these slots may stay empty.
    pub fn open_end(self) -> bool {
        self == Kind::Piecewise
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Frac => "frac",
            Kind::Sup => "sup",
            Kind::Sqrt => "sqrt",
            Kind::Root => "root",
            Kind::Paren => "paren",
            Kind::List => "list",
            Kind::Abs => "abs",
            Kind::Integral => "integral",
            Kind::Definite => "definite",
            Kind::Derivative => "derivative",
            Kind::Sum => "sum",
            Kind::Limit => "limit",
            Kind::Matrix(_) => "matrix",
            Kind::System => "system",
            Kind::Piecewise => "piecewise",
        }
    }

    /// Row above or below `slot`, if this box has one there.
    pub fn vertical(self, slot: usize, up: bool) -> Option<usize> {
        if let Some(columns) = self.columns() {
            return if up { slot.checked_sub(columns) } else { Some(slot + columns) };
        }
        match (self, slot, up) {
            (Kind::Frac, 0, false) => Some(1),
            (Kind::Frac, 1, true) => Some(0),
            (Kind::Root, 0, false) => Some(1),
            (Kind::Root, 1, true) => Some(0),
            (Kind::Definite, 0 | 2 | 3, true) => Some(1),
            (Kind::Definite, 1 | 2 | 3, false) => Some(0),
            (Kind::Sum, 0 | 1 | 3, true) => Some(2),
            (Kind::Sum, 2 | 3, false) => Some(1),
            (Kind::Limit, 0 | 1, true) => Some(2),
            (Kind::Limit, 2, false) => Some(1),
            _ => None,
        }
    }

    /// The rows whose content survives when the box is removed.
    pub fn content(self) -> &'static [usize] {
        match self {
            Kind::Frac => &[0, 1],
            Kind::Sup | Kind::Sqrt | Kind::Paren | Kind::List | Kind::Abs | Kind::Integral => &[0],
            Kind::Root | Kind::Derivative => &[1],
            Kind::Definite | Kind::Limit => &[2],
            Kind::Sum => &[3],
            Kind::Matrix(_) | Kind::System | Kind::Piecewise => &[],
        }
    }
}

pub fn is_constant(c: char) -> bool {
    matches!(c, 'π' | 'ℯ' | 'ⅈ' | '∞')
}

/// Part of a name or number.
pub fn is_word(c: char) -> bool {
    !is_constant(c) && (c.is_alphanumeric() || c == '_' || c == '.')
}

/// Functions that allow `sin²(x)`.
const POWER_NAMES: &[&str] =
    &["sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh", "tanh", "ln", "log"];

pub const EMPTY: &str = crate::words::word("Fill in the empty box");

/// What the text so far ends with.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Nothing, or an operator.
    Open,
    Number,
    Name,
    /// A complete operand: closing bracket or constant.
    Closed,
    /// An operand that needs brackets before it can take an exponent.
    Loose,
}

/// The formula as Giac text, or what is missing.
pub fn linear(row: &[Node]) -> Result<String, String> {
    if row.is_empty() {
        return Err(tr!(EMPTY));
    }
    let mut out = String::new();
    let mut end = End::Open;
    // Start of the current operand, to wrap it if needed.
    let mut start = 0;
    let mut in_string = false;
    let mut i = 0;
    while i < row.len() {
        let node = &row[i];
        i += 1;
        if let Node::Char(c) = node {
            let c = *c;
            if c == '"' {
                in_string = !in_string;
                out.push(c);
                end = End::Closed;
                continue;
            }
            if in_string {
                out.push(c);
                continue;
            }
            if is_word(c) {
                let digit = c.is_ascii_digit() || c == '.';
                match end {
                    End::Closed | End::Loose => {
                        out.push('*');
                        start = out.len();
                        end = if digit { End::Number } else { End::Name };
                    }
                    End::Open => {
                        start = out.len();
                        end = if digit { End::Number } else { End::Name };
                    }
                    End::Number if !digit => {
                        // `2e3` would read as 2000.
                        if matches!(c, 'e' | 'E') {
                            out.push('*');
                        }
                        start = out.len();
                        end = End::Name;
                    }
                    End::Number | End::Name => {}
                }
                out.push(c);
                continue;
            }
            if is_constant(c) {
                if end != End::Open {
                    out.push('*');
                }
                start = out.len();
                out.push_str(match c {
                    'π' => "pi",
                    'ℯ' => "e",
                    'ⅈ' => "i",
                    _ => "inf",
                });
                end = End::Closed;
                continue;
            }
            match c {
                // Part of the name: `y'(0)` is a call.
                '′' | '\'' => {
                    out.push('\'');
                    end = End::Name;
                }
                '!' => {
                    out.push('!');
                    end = End::Loose;
                }
                ')' | ']' | '}' => {
                    out.push(c);
                    end = End::Closed;
                }
                ' ' => {
                    out.push(' ');
                    if end != End::Open {
                        end = End::Open;
                    }
                }
                _ => {
                    match c {
                        '·' | '×' => out.push('*'),
                        '−' => out.push('-'),
                        '≔' => out.push_str(":="),
                        '≤' => out.push_str("<="),
                        '≥' => out.push_str(">="),
                        '≠' => out.push_str("!="),
                        '→' => out.push_str("->"),
                        _ => out.push(c),
                    }
                    end = End::Open;
                }
            }
            continue;
        }
        let Node::Box(kind, slots) = node else { unreachable!("chars handled above") };
        match kind {
            Kind::Sup => {
                if end == End::Open {
                    return Err(tr!("The exponent needs a base"));
                }
                let exponent = grouped(&slots[0])?;
                // sin²(x) means (sin(x))², and sin⁻¹(x) means asin(x).
                if let (End::Name, Some(Node::Box(Kind::Paren, arguments))) = (end, row.get(i)) {
                    let name = out[start..].to_string();
                    if POWER_NAMES.contains(&name.as_str()) {
                        i += 1;
                        let arguments = linear(&arguments[0])?;
                        let inverse = exponent == "(-1)" && !matches!(name.as_str(), "ln" | "log");
                        out.truncate(start);
                        if inverse {
                            out.push_str(&format!("a{name}({arguments})"));
                            end = End::Closed;
                        } else {
                            out.push_str(&format!("{name}({arguments})^{exponent}"));
                            end = End::Loose;
                        }
                        continue;
                    }
                }
                if end == End::Loose {
                    out.insert(start, '(');
                    out.push(')');
                }
                out.push('^');
                out.push_str(&exponent);
                end = End::Loose;
                continue;
            }
            // A name directly before brackets is a call, or an index.
            Kind::Paren | Kind::List if end == End::Name => {}
            _ => {
                if end != End::Open {
                    out.push('*');
                }
                start = out.len();
            }
        }
        let text = |slot: usize| linear(&slots[slot]);
        match kind {
            Kind::Sup => unreachable!("handled above"),
            Kind::Frac => {
                let fraction = format!("{}/{}", grouped(&slots[0])?, grouped(&slots[1])?);
                let alone = (out.is_empty() || out.ends_with(['+', '=', ',']))
                    && row.get(i).is_none_or(|n| matches!(n, Node::Char('+' | '−' | '-' | '=' | ',')));
                if alone {
                    out.push_str(&fraction);
                } else {
                    out.push_str(&format!("({fraction})"));
                }
            }
            Kind::Sqrt => out.push_str(&format!("sqrt({})", text(0)?)),
            Kind::Root => out.push_str(&format!("surd({},{})", text(1)?, text(0)?)),
            Kind::Paren => out.push_str(&format!("({})", text(0)?)),
            Kind::List if slots[0].is_empty() => out.push_str("[]"),
            Kind::List => out.push_str(&format!("[{}]", text(0)?)),
            Kind::Abs => out.push_str(&format!("abs({})", text(0)?)),
            Kind::Integral => out.push_str(&format!("integrate({},{})", text(0)?, text(1)?)),
            Kind::Definite => {
                let (a, b) = (text(0)?, text(1)?);
                out.push_str(&format!("integrate({},{},{a},{b})", text(2)?, text(3)?));
            }
            Kind::Derivative => {
                let variable = text(0)?;
                out.push_str(&format!("diff({},{variable})", text(1)?));
            }
            Kind::Sum => {
                let (variable, from, to) = (text(0)?, text(1)?, text(2)?);
                out.push_str(&format!("sum({},{variable},{from},{to})", text(3)?));
            }
            Kind::Limit => {
                let (variable, target) = (text(0)?, text(1)?);
                out.push_str(&format!("limit({},{variable},{target})", text(2)?));
            }
            Kind::Matrix(columns) => {
                let cells = slots.iter().map(|s| linear(s)).collect::<Result<Vec<_>, _>>()?;
                let rows: Vec<String> =
                    cells.chunks(*columns).map(|r| format!("[{}]", r.join(","))).collect();
                out.push_str(&format!("[{}]", rows.join(",")));
            }
            Kind::System => {
                let equations = slots.iter().map(|s| linear(s)).collect::<Result<Vec<_>, _>>()?;
                out.push_str(&format!("[{}]", equations.join(",")));
            }
            Kind::Piecewise => {
                let mut parts = Vec::new();
                for row in slots.chunks(2) {
                    if !(row[1].is_empty() && std::ptr::eq(&row[1], &slots[slots.len() - 1])) {
                        parts.push(linear(&row[1])?);
                    }
                    parts.push(linear(&row[0])?);
                }
                if parts.len() == 1 {
                    out.push_str(&format!("({})", parts[0]));
                } else {
                    out.push_str(&format!("piecewise({})", parts.join(",")));
                }
            }
        }
        end = End::Closed;
    }
    Ok(out)
}

/// The text, in brackets unless it is a single number, name, constant or call.
fn grouped(row: &[Node]) -> Result<String, String> {
    let text = linear(row)?;
    if let Some((Node::Box(kind, _), name)) = row.split_last() {
        let called = *kind == Kind::Paren
            && matches!(name.first(), Some(Node::Char(c)) if c.is_alphabetic())
            && name.iter().all(|n| matches!(n, Node::Char(c) if is_word(*c)));
        if called || name.is_empty() && !matches!(kind, Kind::Frac | Kind::Sup) {
            return Ok(text);
        }
    }
    let word = |s: &str| s.chars().all(is_word);
    let simple = word(&text)
        && (text.parse::<f64>().is_ok() || !text.starts_with(|c: char| c.is_ascii_digit() || c == '.'));
    Ok(if simple { text } else { format!("({text})") })
}

/// Whether a formula placed before `body` could seem to cover only part of it.
fn has_sum(row: &[Node]) -> bool {
    row.iter().any(|n| matches!(n, Node::Char('+' | '−' | '-' | '=' | '<' | '>' | '≤' | '≥')))
}

/// The tree for the app to draw. Characters are strings; the cursor, if it is
/// in this row, is `{"k":"cursor"}`.
pub fn to_json(row: &[Node], cursor: Option<(&[(usize, usize)], usize)>) -> Value {
    let mut items = Vec::with_capacity(row.len() + 1);
    let here = |i: usize| matches!(cursor, Some(([], pos)) if pos == i);
    for (i, node) in row.iter().enumerate() {
        if here(i) {
            items.push(json!({ "k": "cursor" }));
        }
        items.push(match node {
            Node::Char(c) => json!(c.to_string()),
            Node::Box(kind, slots) => {
                let rows: Value = slots
                    .iter()
                    .enumerate()
                    .map(|(s, slot)| {
                        let inside = match cursor {
                            Some(([(ci, cs), rest @ ..], pos)) if (*ci, *cs) == (i, s) => Some((rest, pos)),
                            _ => None,
                        };
                        to_json(slot, inside)
                    })
                    .collect();
                let columns = kind.columns().unwrap_or(0);
                let bracketed = matches!(kind, Kind::Sum | Kind::Limit)
                    && slots.last().is_some_and(|body| has_sum(body));
                json!({ "k": kind.name(), "s": rows, "c": columns, "p": bracketed })
            }
        });
    }
    if here(row.len()) {
        items.push(json!({ "k": "cursor" }));
    }
    Value::Array(items)
}
