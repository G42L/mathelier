//! Turns Giac text, typed or printed, into a two-dimensional formula. Text it
//! doesn't understand is shown as it is.

use crate::math::{Kind, Node, Row};

const MAX_DEPTH: usize = 120;
/// Longer results are unreadable as formulas and slow to lay out.
const MAX_BYTES: usize = 3_000;

/// How tightly the outermost operation binds; decides where brackets go.
type Level = u8;
const SEQUENCE: Level = 0;
const ASSIGN: Level = 10;
const ARROW: Level = 15;
const OR: Level = 20;
const AND: Level = 30;
const COMPARE: Level = 40;
const SUM: Level = 60;
const NEGATIVE: Level = 65;
/// Sums and limits extend to the right, so products need them in brackets.
const PREFIX: Level = 67;
const PRODUCT: Level = 70;
const FRACTION: Level = 80;
const POWER: Level = 90;
const ATOM: Level = 100;

type Part = (Row, Level);

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(String),
    Name(String),
    Text(String),
    Sym(&'static str),
}

const SYMBOLS: &[&str] = &[
    ":=", "<=", ">=", "==", "!=", "->", "&&", "||", "+", "-", "*", "/", "^", "(", ")", "[", "]",
    ",", "<", ">", "=", "!", "?", ":", "√", "'",
];

/// The formula for `text`.
pub fn pretty(text: &str) -> Row {
    try_pretty(text).unwrap_or_else(|| plain(text))
}

pub fn try_pretty(text: &str) -> Option<Row> {
    if text.len() > MAX_BYTES {
        return None;
    }
    let mut p = Parser { tokens: tokenize(text)?, pos: 0, depth: 0 };
    let (row, _) = p.sequence()?;
    (p.pos == p.tokens.len()).then_some(row)
}

fn plain(text: &str) -> Row {
    text.chars().map(Node::Char).collect()
}

fn tokenize(text: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let len = if c.is_ascii_digit() || c == '.' {
            let len = crate::parse::number_length(rest);
            rest[..len].parse::<f64>().ok()?;
            tokens.push(Token::Number(rest[..len].into()));
            len
        } else if c.is_alphabetic() || c == '_' {
            let len = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            tokens.push(Token::Name(rest[..len].into()));
            len
        } else if c == '"' {
            let len = rest[1..].find('"')? + 2;
            tokens.push(Token::Text(rest[..len].into()));
            len
        } else {
            let s = SYMBOLS.iter().find(|s| rest.starts_with(**s))?;
            tokens.push(Token::Sym(s));
            s.len()
        };
        rest = rest[len..].trim_start();
    }
    Some(tokens)
}

fn boxed(kind: Kind, slots: Vec<Row>) -> Row {
    vec![Node::Box(kind, slots)]
}

fn bracket_below((row, level): Part, min: Level) -> Row {
    if level < min { boxed(Kind::Paren, vec![row]) } else { row }
}

fn infix(a: Row, symbol: &str, b: Row) -> Row {
    let mut row = a;
    row.extend(plain(symbol));
    row.extend(b);
    row
}

/// Whether the row ends with a number, rather than a name such as `x1`.
fn ends_with_number(row: &Row) -> bool {
    let mut word = row
        .iter()
        .rev()
        .map_while(|n| match n {
            Node::Char(c) if crate::math::is_word(*c) => Some(*c),
            _ => None,
        })
        .peekable();
    word.peek().is_some() && word.all(|c| c.is_ascii_digit() || c == '.')
}

fn product(a: Row, b: Row) -> Row {
    // `2x` and `2(x+1)`, but `2·3`, `x·y` and `2·½`.
    let joined = ends_with_number(&a)
        && match b.first() {
            Some(Node::Char(c)) => !c.is_ascii_digit() && *c != '.' && *c != '−' && *c != '"',
            Some(Node::Box(kind, _)) => !matches!(kind, Kind::Frac | Kind::List | Kind::Matrix(_)),
            None => false,
        };
    infix(a, if joined { "" } else { "·" }, b)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self, symbol: &str) -> bool {
        matches!(self.tokens.get(self.pos), Some(Token::Sym(s)) if *s == symbol)
    }

    fn accept(&mut self, symbol: &str) -> bool {
        let yes = self.peek(symbol);
        self.pos += usize::from(yes);
        yes
    }

    fn word(&mut self, word: &str) -> bool {
        let yes = matches!(self.tokens.get(self.pos), Some(Token::Name(n)) if n == word);
        self.pos += usize::from(yes);
        yes
    }

    /// `a,b,c`
    fn sequence(&mut self) -> Option<Part> {
        let first = self.statement()?;
        if !self.peek(",") {
            return Some(first);
        }
        let mut row = first.0;
        while self.accept(",") {
            row = infix(row, ",", self.statement()?.0);
        }
        Some((row, SEQUENCE))
    }

    fn statement(&mut self) -> Option<Part> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let left = self.or()?;
        let part = if self.accept(":=") {
            (infix(left.0, "≔", self.statement()?.0), ASSIGN)
        } else if self.accept("->") {
            (infix(left.0, "→", self.statement()?.0), ARROW)
        } else if self.accept("?") {
            let yes = self.statement()?.0;
            if !self.accept(":") {
                return None;
            }
            let no = self.statement()?.0;
            (call("when", vec![left.0, yes, no]), ATOM)
        } else {
            left
        };
        self.depth -= 1;
        Some(part)
    }

    fn or(&mut self) -> Option<Part> {
        let mut a = self.and()?;
        while self.accept("||") || self.word("or") {
            a = (infix(bracket_below(a, OR), " or ", bracket_below(self.and()?, OR)), OR);
        }
        Some(a)
    }

    fn and(&mut self) -> Option<Part> {
        let mut a = self.comparison()?;
        while self.accept("&&") || self.word("and") {
            a = (infix(bracket_below(a, AND), " and ", bracket_below(self.comparison()?, AND)), AND);
        }
        Some(a)
    }

    fn comparison(&mut self) -> Option<Part> {
        let mut a = self.sum()?;
        // More than one in a row, as in `0<x<1`.
        let mut compared = false;
        while let Some((_, shown)) = [("<=", "≤"), (">=", "≥"), ("==", "=="), ("!=", "≠"), ("<", "<"), (">", ">"), ("=", "=")]
            .into_iter()
            .find(|(symbol, _)| self.accept(symbol))
        {
            let b = bracket_below(self.sum()?, SUM);
            let left = if compared { a.0 } else { bracket_below(a, SUM) };
            a = (infix(left, shown, b), COMPARE);
            compared = true;
        }
        Some(a)
    }

    fn sum(&mut self) -> Option<Part> {
        let mut a = self.product()?;
        loop {
            let symbol = if self.accept("+") {
                "+"
            } else if self.accept("-") {
                "−"
            } else {
                return Some(a);
            };
            let b = self.product()?;
            a = (infix(bracket_below(a, SUM), symbol, bracket_below(b, PREFIX)), SUM);
        }
    }

    fn product(&mut self) -> Option<Part> {
        let mut a = self.unary()?;
        loop {
            if self.accept("*") {
                let b = self.unary()?;
                // `-a*b` needs no brackets around `-a`.
                let negative = a.1 == NEGATIVE;
                let left = if negative { a.0 } else { bracket_below(a, PRODUCT) };
                let level = if negative { NEGATIVE } else { PRODUCT };
                a = (product(left, bracket_below(b, PRODUCT)), level);
            } else if self.accept("/") {
                let b = self.unary()?;
                a = (boxed(Kind::Frac, vec![a.0, b.0]), FRACTION);
            } else {
                return Some(a);
            }
        }
    }

    fn unary(&mut self) -> Option<Part> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let part = if self.accept("-") {
            let a = self.unary()?;
            (infix(Vec::new(), "−", bracket_below(a, PREFIX)), NEGATIVE)
        } else if self.accept("+") {
            self.unary()?
        } else {
            self.power()?
        };
        self.depth -= 1;
        Some(part)
    }

    fn power(&mut self) -> Option<Part> {
        let base = self.postfix()?;
        if self.accept("^") {
            let exponent = self.unary()?.0;
            let mut row = bracket_below(base, ATOM);
            row.push(Node::Box(Kind::Sup, vec![exponent]));
            return Some((row, POWER));
        }
        Some(base)
    }

    fn postfix(&mut self) -> Option<Part> {
        let mut a = self.atom()?;
        while self.accept("!") {
            a = (infix(bracket_below(a, ATOM), "!", Vec::new()), POWER);
        }
        Some(a)
    }

    fn atom(&mut self) -> Option<Part> {
        let token = self.tokens.get(self.pos)?.clone();
        self.pos += 1;
        match token {
            Token::Number(n) => {
                let row = match n.split_once(['e', 'E']) {
                    Some((mantissa, exponent)) => {
                        let exponent = plain(&exponent.trim_start_matches('+').replace('-', "−"));
                        let mut row = plain(&format!("{mantissa}·10"));
                        row.push(Node::Box(Kind::Sup, vec![exponent]));
                        return Some((row, PRODUCT));
                    }
                    None => plain(&n),
                };
                let next_name = matches!(self.tokens.get(self.pos),
                    Some(Token::Name(n)) if !matches!(n.as_str(), "and" | "or"));
                if next_name || self.peek("(") || self.peek("√") {
                    let factor = self.power()?;
                    return Some((product(row, bracket_below(factor, PRODUCT)), PRODUCT));
                }
                Some((row, ATOM))
            }
            Token::Text(t) => Some((plain(&t), ATOM)),
            Token::Name(name) => {
                if self.accept("(") {
                    let arguments = self.arguments(")")?;
                    return Some(function(&name, arguments));
                }
                if self.accept("[") {
                    let items = self.arguments("]")?;
                    if name == "matrix" {
                        return Some((list(items), ATOM));
                    }
                    let mut row = plain(&name);
                    row.push(Node::Box(Kind::List, vec![join(items)]));
                    return Some((row, ATOM));
                }
                // `y'`, `y''(0)`
                let mut primes = 0;
                while self.accept("'") {
                    primes += 1;
                }
                if primes > 0 {
                    let name = format!("{name}{}", "′".repeat(primes));
                    if self.accept("(") {
                        let arguments = self.arguments(")")?;
                        return Some((call(&name, arguments), ATOM));
                    }
                    return Some((plain(&name), ATOM));
                }
                Some((
                    match name.as_str() {
                        "pi" => plain("π"),
                        "e" => plain("ℯ"),
                        "i" => plain("ⅈ"),
                        "inf" | "infinity" => plain("∞"),
                        _ => plain(&name),
                    },
                    ATOM,
                ))
            }
            Token::Sym("(") => {
                let (row, level) = self.sequence()?;
                if !self.accept(")") {
                    return None;
                }
                // The brackets come back if the surroundings need them.
                Some(if level == SEQUENCE { (boxed(Kind::Paren, vec![row]), ATOM) } else { (row, level) })
            }
            Token::Sym("[") => {
                let items = self.arguments("]")?;
                Some((list(items), ATOM))
            }
            Token::Sym("√") => {
                let (body, _) = self.atom()?;
                Some((boxed(Kind::Sqrt, vec![body]), ATOM))
            }
            Token::Sym(_) => None,
        }
    }

    fn arguments(&mut self, close: &str) -> Option<Vec<Row>> {
        let mut items = Vec::new();
        if self.accept(close) {
            return Some(items);
        }
        loop {
            items.push(self.statement()?.0);
            if !self.accept(",") {
                break;
            }
        }
        self.accept(close).then_some(items)
    }
}

fn join(items: Vec<Row>) -> Row {
    items.into_iter().reduce(|a, b| infix(a, ",", b)).unwrap_or_default()
}

fn call(name: &str, arguments: Vec<Row>) -> Row {
    let mut row = plain(name);
    row.push(Node::Box(Kind::Paren, vec![join(arguments)]));
    row
}

/// A matrix if every item is a list of the same length.
fn list(items: Vec<Row>) -> Row {
    let split: Option<Vec<Vec<Row>>> = items.iter().map(cells).collect();
    if let Some(rows) = split {
        let columns = rows.first().map_or(0, Vec::len);
        if columns > 0 && rows.iter().all(|r| r.len() == columns) {
            return boxed(Kind::Matrix(columns), rows.into_iter().flatten().collect());
        }
    }
    boxed(Kind::List, vec![join(items)])
}

fn cells(item: &Row) -> Option<Vec<Row>> {
    match item.as_slice() {
        [Node::Box(Kind::List, slots)] if !slots[0].is_empty() => {
            Some(slots[0].split(|n| *n == Node::Char(',')).map(<[Node]>::to_vec).collect())
        }
        _ => None,
    }
}

/// Several equations in a list are shown as a system.
fn system(argument: &Row) -> Option<Row> {
    let [Node::Box(Kind::List, slots)] = argument.as_slice() else { return None };
    let items: Vec<Row> = slots[0].split(|n| *n == Node::Char(',')).map(<[Node]>::to_vec).collect();
    let relation = |n: &Node| matches!(n, Node::Char('=' | '<' | '>' | '≤' | '≥'));
    (items.len() > 1 && items.iter().all(|i| i.iter().any(relation))).then(|| boxed(Kind::System, items))
}

fn function(name: &str, mut arguments: Vec<Row>) -> Part {
    let count = arguments.len();
    if matches!(name, "solve" | "csolve" | "fsolve" | "linsolve" | "desolve") {
        if let Some(system) = arguments.first().and_then(system) {
            arguments[0] = system;
            return (call(name, arguments), ATOM);
        }
    }
    if !arguments.iter().all(|a| !a.is_empty()) {
        return (call(name, arguments), ATOM);
    }
    let mut take = arguments.clone().into_iter();
    let mut next = || take.next().expect("count checked");
    let (kind, slots, level) = match (name, count) {
        ("sqrt", 1) => (Kind::Sqrt, vec![next()], ATOM),
        ("abs", 1) => (Kind::Abs, vec![next()], ATOM),
        ("surd", 2) => {
            let (body, index) = (next(), next());
            (Kind::Root, vec![index, body], ATOM)
        }
        ("exp", 1) => {
            let exponent = next();
            if exponent == plain("1") {
                return (plain("ℯ"), ATOM);
            }
            let mut row = plain("ℯ");
            row.push(Node::Box(Kind::Sup, vec![exponent]));
            return (row, POWER);
        }
        ("integrate" | "int", 2) => (Kind::Integral, vec![next(), next()], FRACTION),
        ("integrate" | "int", 4) => {
            let (body, variable, lower, upper) = (next(), next(), next(), next());
            (Kind::Definite, vec![lower, upper, body, variable], FRACTION)
        }
        ("diff", 2) => {
            let (body, variable) = (next(), next());
            (Kind::Derivative, vec![variable, body], FRACTION)
        }
        ("sum", 4) => {
            let (body, variable, from, to) = (next(), next(), next(), next());
            (Kind::Sum, vec![variable, from, to, body], PREFIX)
        }
        ("limit", 3) => {
            let (body, variable, target) = (next(), next(), next());
            (Kind::Limit, vec![variable, target, body], PREFIX)
        }
        ("piecewise", 2..) => {
            let mut slots = Vec::new();
            for case in arguments.chunks(2) {
                match case {
                    [condition, value] => slots.extend([value.clone(), condition.clone()]),
                    rest => slots.extend([rest[0].clone(), Row::new()]),
                }
            }
            (Kind::Piecewise, slots, FRACTION)
        }
        _ => return (call(name, arguments), ATOM),
    };
    (boxed(kind, slots), level)
}
