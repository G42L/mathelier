//! Parser for the real-valued part of Giac's syntax, both as people type it
//! and as Giac prints it (for example `2*√2`).

use std::fmt;

/// The name of the call that stands for `[1,2]`; see [`parse_lists`].
pub const LIST: &str = "[]";

/// Bounds every recursive function that later walks the tree.
const MAX_DEPTH: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Add, Sub, Mul, Div, Pow, Lt, Le, Gt, Ge, Eq, Ne, And, Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ast {
    Num(f64),
    Name(String),
    Neg(Box<Ast>),
    Not(Box<Ast>),
    Bin(Op, Box<Ast>, Box<Ast>),
    Call(String, Vec<Ast>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Name(String),
    Sym(&'static str),
}

// Longer symbols first.
const SYMBOLS: &[&str] = &[
    "<=", ">=", "==", "!=", "&&", "||", "+", "-", "*", "/", "^", "(", ")", ",", "<", ">", "=",
    "!", "?", ":", "√", "[", "]",
];

fn is_name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_name_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn tokenize(text: &str) -> Result<Vec<Token>, ParseError> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let len = if c.is_ascii_digit() || c == '.' {
            let len = number_length(rest);
            let value = rest[..len].parse().map_err(|_| ParseError(tr!("bad number '{0}'", &rest[..len])))?;
            tokens.push(Token::Num(value));
            len
        } else if is_name_start(c) {
            let len = rest.find(|c| !is_name_part(c)).unwrap_or(rest.len());
            tokens.push(Token::Name(rest[..len].to_string()));
            len
        } else if let Some(s) = SYMBOLS.iter().find(|s| rest.starts_with(**s)) {
            tokens.push(Token::Sym(s));
            s.len()
        } else {
            return Err(ParseError(tr!("'{0}' cannot be plotted", c)));
        };
        rest = rest[len..].trim_start();
    }
    Ok(tokens)
}

/// Length of `12`, `1.5` or `2e-3`; the `e` counts only if digits follow.
pub(crate) fn number_length(s: &str) -> usize {
    let b = s.as_bytes();
    let digits = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut end = digits(0);
    if b.get(end) == Some(&b'.') {
        end = digits(end + 1);
    }
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > end + 1 + sign {
            end = exponent;
        }
    }
    end
}

/// Names used in an expression, ignoring anything inside strings. `2e5`
/// reports a harmless `e5`.
pub fn names(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    // The names in `_(km/h)` are units, not variables.
    let mut unit_depth = 0;
    let mut in_string = false;
    let mut current = String::new();
    for c in text.chars().chain([' ']) {
        if c == '"' {
            in_string = !in_string;
        }
        if unit_depth > 0 || current == "_" && c == '(' {
            current.clear();
            unit_depth += i32::from(c == '(') - i32::from(c == ')');
            continue;
        }
        if !in_string && (is_name_start(c) || !current.is_empty() && is_name_part(c)) {
            current.push(c);
            continue;
        }
        if !current.is_empty() {
            let name = std::mem::take(&mut current);
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    lists: bool,
}

type Parsed = Result<Ast, ParseError>;

pub fn parse(text: &str) -> Parsed {
    parse_with(text, false)
}

/// Also reads lists and matrices, as calls of [`LIST`].
pub fn parse_lists(text: &str) -> Parsed {
    parse_with(text, true)
}

fn parse_with(text: &str, lists: bool) -> Parsed {
    let mut p = Parser { tokens: tokenize(text)?, pos: 0, depth: 0, lists };
    let ast = p.ternary()?;
    match p.tokens.get(p.pos) {
        None => Ok(ast),
        Some(t) => Err(ParseError(tr!("unexpected {0}", describe(t)))),
    }
}

fn describe(t: &Token) -> String {
    match t {
        Token::Num(n) => format!("'{n}'"),
        Token::Name(n) => format!("'{n}'"),
        Token::Sym(s) => format!("'{s}'"),
    }
}

fn bin(op: Op, a: Ast, b: Ast) -> Ast {
    Ast::Bin(op, Box::new(a), Box::new(b))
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

    fn accept_word(&mut self, word: &str) -> bool {
        let yes = matches!(self.tokens.get(self.pos), Some(Token::Name(n)) if n == word);
        self.pos += usize::from(yes);
        yes
    }

    fn expect(&mut self, symbol: &str) -> Result<(), ParseError> {
        if self.accept(symbol) {
            Ok(())
        } else {
            Err(ParseError(format!("missing '{symbol}'")))
        }
    }

    /// Counts nesting, including the left-leaning trees that loops build.
    fn deeper(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ParseError(tr!("expression too long to plot")));
        }
        Ok(())
    }

    fn ternary(&mut self) -> Parsed {
        self.deeper()?;
        let condition = self.or()?;
        let result = if self.accept("?") {
            let yes = self.ternary()?;
            self.expect(":")?;
            let no = self.ternary()?;
            Ast::Call("when".into(), vec![condition, yes, no])
        } else {
            condition
        };
        self.depth -= 1;
        Ok(result)
    }

    fn or(&mut self) -> Parsed {
        let mut a = self.and()?;
        while self.accept("||") || self.accept_word("or") {
            self.deeper()?;
            a = bin(Op::Or, a, self.and()?);
        }
        Ok(a)
    }

    fn and(&mut self) -> Parsed {
        let mut a = self.comparison()?;
        while self.accept("&&") || self.accept_word("and") {
            self.deeper()?;
            a = bin(Op::And, a, self.comparison()?);
        }
        Ok(a)
    }

    fn comparison(&mut self) -> Parsed {
        if self.accept_word("not") {
            self.deeper()?;
            return Ok(Ast::Not(Box::new(self.comparison()?)));
        }
        let a = self.sum()?;
        let Some(op) = self.relation() else { return Ok(a) };
        let mut last = self.sum()?;
        let mut all = bin(op, a, last.clone());
        // `0<x<1` is two conditions.
        while matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge) {
            let Some(next) = self.relation() else { break };
            self.deeper()?;
            let b = self.sum()?;
            all = bin(Op::And, all, bin(next, last, b.clone()));
            last = b;
        }
        Ok(all)
    }

    fn relation(&mut self) -> Option<Op> {
        for (symbol, op) in [
            ("<=", Op::Le), (">=", Op::Ge), ("==", Op::Eq), ("!=", Op::Ne),
            ("<", Op::Lt), (">", Op::Gt), ("=", Op::Eq),
        ] {
            if self.accept(symbol) {
                return Some(op);
            }
        }
        None
    }

    fn sum(&mut self) -> Parsed {
        let mut a = self.product()?;
        loop {
            let op = if self.accept("+") {
                Op::Add
            } else if self.accept("-") {
                Op::Sub
            } else {
                return Ok(a);
            };
            self.deeper()?;
            a = bin(op, a, self.product()?);
        }
    }

    fn product(&mut self) -> Parsed {
        let mut a = self.unary()?;
        loop {
            let op = if self.accept("*") {
                Op::Mul
            } else if self.accept("/") {
                Op::Div
            } else {
                return Ok(a);
            };
            self.deeper()?;
            a = bin(op, a, self.unary()?);
        }
    }

    fn unary(&mut self) -> Parsed {
        self.deeper()?;
        let result = if self.accept("-") {
            Ast::Neg(Box::new(self.unary()?))
        } else if self.accept("+") {
            self.unary()?
        } else {
            self.power()?
        };
        self.depth -= 1;
        Ok(result)
    }

    fn power(&mut self) -> Parsed {
        let base = self.postfix()?;
        if self.accept("^") {
            // `2^-x` and `2^3^2 = 2^(3^2)`.
            return Ok(bin(Op::Pow, base, self.unary()?));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Parsed {
        let mut a = self.atom()?;
        while self.accept("!") {
            self.deeper()?;
            a = Ast::Call("factorial".into(), vec![a]);
        }
        Ok(a)
    }

    /// What follows an opening bracket, separated by commas.
    fn items(&mut self, closing: &str) -> Result<Vec<Ast>, ParseError> {
        let mut items = Vec::new();
        if self.accept(closing) {
            return Ok(items);
        }
        loop {
            items.push(self.ternary()?);
            if !self.accept(",") {
                break;
            }
        }
        self.expect(closing)?;
        Ok(items)
    }

    fn atom(&mut self) -> Parsed {
        let token = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        match token {
            Some(Token::Num(n)) => {
                // `2x`, `2(x+1)`, `2√3`: the product binds like one factor.
                if matches!(self.tokens.get(self.pos), Some(Token::Name(n)) if !["and", "or", "not"].contains(&n.as_str()))
                    || self.peek("(")
                    || self.peek("√")
                {
                    self.deeper()?;
                    return Ok(bin(Op::Mul, Ast::Num(n), self.power()?));
                }
                Ok(Ast::Num(n))
            }
            Some(Token::Name(name)) => {
                if !self.accept("(") {
                    return Ok(Ast::Name(name));
                }
                Ok(Ast::Call(name, self.items(")")?))
            }
            Some(Token::Sym("[")) if self.lists => Ok(Ast::Call(LIST.into(), self.items("]")?)),
            Some(Token::Sym(s @ ("[" | "]"))) if !self.lists => Err(ParseError(tr!("'{0}' cannot be plotted", s))),
            Some(Token::Sym("(")) => {
                let inner = self.ternary()?;
                self.expect(")")?;
                Ok(inner)
            }
            Some(Token::Sym("√")) => {
                self.deeper()?;
                Ok(Ast::Call("sqrt".into(), vec![self.atom()?]))
            }
            Some(t) => Err(ParseError(tr!("unexpected {0}", describe(&t)))),
            None => Err(ParseError(tr!("the expression is incomplete"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names() {
        assert_eq!(names("a*sin(x)+2b"), ["a", "sin", "x", "b"]);
        assert_eq!(names("\"a b\"+c1"), ["c1"]);
    }

    #[test]
    fn rejects_bad_input() {
        for bad in ["", "2+", "(x", "x)", "3 4", "f(x", "[1,2]", "x y", "\"a\""] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn long_input_is_refused_not_a_stack_overflow() {
        assert!(parse(&"(".repeat(16_000)).is_err());
        assert!(parse(&"-".repeat(16_000)).is_err());
        assert!(parse(&format!("x{}", "+x".repeat(8_000))).is_err());
        assert!(parse(&"2^".repeat(8_000)).is_err());
        assert!(parse(&"not ".repeat(4_000)).is_err());
    }
}
