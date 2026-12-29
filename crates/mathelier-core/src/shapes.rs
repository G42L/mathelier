//! Checks the sizes of matrices before Giac calculates with them. Giac answers
//! without a word when they don't fit: `[1,2]+[1,2,3]` gives `[2,4,3]`, and
//! the determinant of a matrix with 2 rows and 3 columns gives a number.
//!
//! Only what is surely wrong is refused. Anything not understood passes.

use crate::eval::Definitions;
use crate::parse::{parse_lists, Ast, Op, LIST};

/// Definitions can refer to others.
const MAX_LOOKUPS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Number,
    List(usize),
    Matrix(usize, usize),
    Unknown,
}

use Shape::{List, Matrix, Number, Unknown};

impl std::fmt::Display for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Number => f.write_str(&tr!("a number")),
            List(n) => f.write_str(&tr!("a list of {0}", n)),
            Matrix(r, c) => f.write_str(&tr!("a {0}×{1} matrix", r, c)),
            Unknown => f.write_str("something"),
        }
    }
}

/// Functions that only make sense for as many rows as columns.
const SQUARE: &[&str] = &[
    "det", "inv", "inverse", "trace", "charpoly", "eigenvals", "eigenvalues", "eigenvects", "eigenvectors",
    "egvl", "egv", "jordan", "cholesky",
];

type Checked = Result<Shape, String>;

/// `is_column` tells names of table columns, whose length can change.
pub fn check(text: &str, definitions: &Definitions, is_column: &dyn Fn(&str) -> bool) -> Result<(), String> {
    match parse_lists(text) {
        Ok(ast) => Shapes { definitions, is_column, lookups: 0 }.of(&ast).map(|_| ()),
        Err(_) => Ok(()),
    }
}

struct Shapes<'a> {
    definitions: &'a Definitions,
    is_column: &'a dyn Fn(&str) -> bool,
    lookups: usize,
}

impl Shapes<'_> {
    fn of(&mut self, ast: &Ast) -> Checked {
        Ok(match ast {
            Ast::Num(_) => Number,
            Ast::Name(name) => self.name(name),
            Ast::Neg(a) => self.of(a)?,
            Ast::Not(a) => {
                self.of(a)?;
                Unknown
            }
            Ast::Bin(op, a, b) => {
                let (a, b) = (self.of(a)?, self.of(b)?);
                match op {
                    Op::Add | Op::Sub => sum(a, b)?,
                    Op::Mul => product(a, b)?,
                    Op::Div => quotient(a, b)?,
                    Op::Pow => power(a, b)?,
                    _ => Unknown,
                }
            }
            Ast::Call(name, args) => {
                let shapes = args.iter().map(|a| self.of(a)).collect::<Result<Vec<_>, _>>()?;
                call(name, args, &shapes)?
            }
        })
    }

    fn name(&mut self, name: &str) -> Shape {
        if (self.is_column)(name) {
            return Unknown;
        }
        let Some(d) = self.definitions.get(name) else { return Number };
        self.lookups += 1;
        if !d.params.is_empty() || self.lookups > MAX_LOOKUPS {
            return Unknown;
        }
        parse_lists(&d.body).ok().and_then(|ast| self.of(&ast).ok()).unwrap_or(Unknown)
    }
}

fn sum(a: Shape, b: Shape) -> Checked {
    match (a, b) {
        (Unknown, _) | (_, Unknown) => Ok(Unknown),
        // Giac adds a number to the diagonal, like other calculators do.
        (Matrix(r, c), Number) | (Number, Matrix(r, c)) if r == c => Ok(Matrix(r, c)),
        _ if a == b => Ok(a),
        _ => Err(tr!("The sizes don't fit: {0} and {1} can't be added or subtracted", a, b)),
    }
}

fn product(a: Shape, b: Shape) -> Checked {
    match (a, b) {
        (Unknown, _) | (_, Unknown) => Ok(Unknown),
        (Number, other) | (other, Number) => Ok(other),
        (List(n), List(m)) if n == m => Ok(Number),
        (Matrix(r, c), List(n)) if c == n => Ok(List(r)),
        (List(n), Matrix(r, c)) if n == r => Ok(List(c)),
        (Matrix(r, c), Matrix(s, d)) if c == s => Ok(Matrix(r, d)),
        (Matrix(_, c), Matrix(r, _)) => Err(tr!("The sizes don't fit: the first matrix has {0} columns, so the second needs {0} rows, not {1}", c, r)),
        _ => Err(tr!("The sizes don't fit: {0} can't be multiplied by {1}", a, b)),
    }
}

fn quotient(a: Shape, b: Shape) -> Checked {
    match (a, b) {
        (_, Matrix(..)) => Err(tr!("Can't divide by a matrix. Multiply by its inverse instead: A·B^(-1)")),
        (_, List(_)) => Err(tr!("Can't divide by a list")),
        (_, Number) => Ok(a),
        _ => Ok(Unknown),
    }
}

fn power(a: Shape, b: Shape) -> Checked {
    match (a, b) {
        (Matrix(r, c), _) if r != c => Err(square(a)),
        (Matrix(..), Number) => Ok(a),
        (Number, Number) => Ok(Number),
        _ => Ok(Unknown),
    }
}

fn square(shape: Shape) -> String {
    tr!("This needs as many rows as columns, not {0}", shape)
}

fn call(name: &str, args: &[Ast], shapes: &[Shape]) -> Checked {
    if let ([first @ Matrix(r, c), ..], true) = (shapes, SQUARE.contains(&name)) {
        if r != c {
            return Err(square(*first));
        }
    }
    Ok(match (name, shapes) {
        (LIST, []) => Unknown,
        (LIST, [first, rest @ ..]) => match first {
            Number if rest.iter().all(|s| s == first) => List(shapes.len()),
            List(n) if rest.iter().all(|s| s == first) => Matrix(shapes.len(), *n),
            _ => Unknown,
        },
        ("tran" | "transpose" | "trn", [Matrix(r, c)]) => Matrix(*c, *r),
        ("inv" | "inverse" | "rref" | "ref", [m @ Matrix(..)]) => *m,
        ("det" | "trace" | "rank", [Matrix(..)]) => Number,
        ("identity" | "idn", [Number]) => match args {
            [Ast::Num(n)] if *n >= 1.0 && n.fract() == 0.0 => Matrix(*n as usize, *n as usize),
            _ => Unknown,
        },
        ("dot" | "cross", [List(n), List(m)]) if n != m => {
            return Err(tr!("The sizes don't fit: a list of {0} and a list of {1}", n, m));
        }
        ("dot", [List(_), List(_)]) => Number,
        ("cross", [List(_), List(_)]) => List(3),
        ("sin" | "cos" | "tan" | "ln" | "exp" | "sqrt" | "abs", [Number]) => Number,
        _ => Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::Definition;

    fn check(text: &str, definitions: &Definitions) -> Result<(), String> {
        super::check(text, definitions, &|name| name == "dose")
    }

    fn definitions() -> Definitions {
        let define = |name: &str, params: &[&str], body: &str| {
            let params = params.iter().map(|p| p.to_string()).collect();
            (name.to_string(), Definition { params, body: body.into(), approx: None })
        };
        [
            define("A", &[], "[[1,2],[3,4]]"),
            define("B", &[], "[[1,2,√3],[4,5,6]]"),
            define("k", &[], "3"),
            define("f", &["x"], "[x,x]"),
        ]
        .into()
    }

    #[test]
    fn refuses_sizes_that_do_not_fit() {
        for text in [
            "[1,2]+[1,2,3]", "[[1,2],[3,4]]+[[1,2,3]]", "A+B", "A-B", "B*A", "B^2", "B^(-1)", "det(B)", "inv(B)",
            "trace(B)", "eigenvals(B)", "A/A", "1/A", "[1,2]*[1,2,3]", "[1,2,3]*A", "A*[1,2,3]", "dot([1,2],[1,2,3])",
            "[1,2]+1", "[1,2]+[[1,2],[3,4]]", "2*det(B)+1", "det(tran(B)*A*B)+det(B*tran(B)*B)", "B+k", "[A+B,1]",
            "det([[1,x,3],[4,5,6]])", "A+identity(3)",
        ] {
            assert!(check(text, &definitions()).is_err(), "{text}");
        }
    }

    #[test]
    fn lets_everything_else_pass() {
        for text in [
            "A*B", "A^2", "A^(-1)", "A+k", "2A", "A/2", "k*B+B", "tran(B)*A", "det(B*tran(B))", "[1,2]*A", "A*[1,2]",
            "[1,2]*[3,4]", "f(1)+[1,2,3]", "[[1,2],[3]]", "det([[1,2],[3]])", "det(M)", "rref(B)", "x+1", "2^k",
            "solve([x+y=3,x-y=1],[x,y])", "linsolve([x+y=3],[x,y])", "A[0,1]+B", "[]", "[1,2", "(1,2)", "\"a\"+[1]",
            "e^A", "mean([1,2,3])", "B-B", "identity(2)+A", "identity(k)+A", "A*x", "dose+[1,2]", "x*A+B*tran(B)",
        ] {
            assert_eq!(check(text, &definitions()), Ok(()), "{text}");
        }
    }

    #[test]
    fn long_input_is_no_problem() {
        check(&"[".repeat(16_000), &definitions()).unwrap();
        check(&format!("[{}1]", "1,".repeat(8_000)), &definitions()).unwrap();
    }
}
