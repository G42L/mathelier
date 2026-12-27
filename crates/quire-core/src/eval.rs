//! Compiles an expression into a tree that maps `x` to `y` quickly, with an
//! exact derivative (forward-mode automatic differentiation).

use crate::parse::{parse, Ast, Op};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_NODES: usize = 20_000;
const MAX_CALLS: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    /// Empty for a variable.
    pub params: Vec<String>,
    /// Expression text; for a variable, its value.
    pub body: String,
    /// Decimal value of a variable, for exact values that only the CAS can
    /// read, such as `rootof(...)`.
    pub approx: Option<String>,
}

pub type Definitions = BTreeMap<String, Definition>;

#[derive(Debug, Clone, PartialEq)]
pub enum CompileError {
    /// Variables without a value. The app offers a slider for each.
    Undefined(Vec<String>),
    /// Needs the CAS first, for example `diff(sin(x),x)`.
    UnknownFunction(String),
    Other(String),
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Undefined(names) => write!(f, "{} has no value", names.join(", ")),
            Self::UnknownFunction(name) => write!(f, "{name}() cannot be plotted"),
            Self::Other(m) => f.write_str(m),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fun {
    Sin, Cos, Tan, Cot, Sec, Csc, Asin, Acos, Atan, Sinh, Cosh, Tanh, Asinh, Acosh, Atanh,
    Exp, Ln, Log10, Sqrt, Abs, Sign, Floor, Ceil, Round, Gamma,
}

/// Every name that means a built-in function here, in Giac's spelling.
const FUNCTIONS: &[(&str, Fun)] = &[
    ("sin", Fun::Sin), ("cos", Fun::Cos), ("tan", Fun::Tan), ("cot", Fun::Cot),
    ("sec", Fun::Sec), ("csc", Fun::Csc),
    ("asin", Fun::Asin), ("arcsin", Fun::Asin), ("acos", Fun::Acos), ("arccos", Fun::Acos),
    ("atan", Fun::Atan), ("arctan", Fun::Atan),
    ("sinh", Fun::Sinh), ("cosh", Fun::Cosh), ("tanh", Fun::Tanh),
    ("asinh", Fun::Asinh), ("acosh", Fun::Acosh), ("atanh", Fun::Atanh),
    ("exp", Fun::Exp), ("ln", Fun::Ln), ("log", Fun::Ln), ("log10", Fun::Log10),
    ("sqrt", Fun::Sqrt), ("abs", Fun::Abs), ("sign", Fun::Sign),
    ("floor", Fun::Floor), ("ceil", Fun::Ceil), ("ceiling", Fun::Ceil), ("round", Fun::Round),
    ("Gamma", Fun::Gamma),
];
const OTHER_BUILT_INS: &[&str] =
    &["min", "max", "surd", "when", "ifte", "piecewise", "factorial", "pi", "e", "i", "and", "or", "not"];

/// Names that a definition may not take over.
pub fn is_reserved(name: &str) -> bool {
    OTHER_BUILT_INS.contains(&name) || FUNCTIONS.iter().any(|(n, _)| *n == name)
}

#[derive(Debug, Clone)]
enum Node {
    Const(f64),
    X,
    Y,
    Neg(Box<Node>),
    Not(Box<Node>),
    Bin(Op, Box<Node>, Box<Node>),
    Fun(Fun, Box<Node>),
    Min(Box<Node>, Box<Node>),
    Max(Box<Node>, Box<Node>),
    /// Real n-th root for a constant odd or even n.
    Surd(Box<Node>, Box<Node>),
    When(Box<Node>, Box<Node>, Box<Node>),
}

/// A function of `x`.
#[derive(Debug, Clone)]
pub struct Function(Node);

/// A value and its derivative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dual {
    pub v: f64,
    pub d: f64,
}

/// What sampling and analysis need, so they also work on `f - g`.
pub trait Curve {
    fn value(&self, x: f64) -> f64;
    fn dual(&self, x: f64) -> Dual;
}

impl Curve for Function {
    fn value(&self, x: f64) -> f64 {
        self.0.value(x, f64::NAN)
    }
    fn dual(&self, x: f64) -> Dual {
        self.0.dual(x)
    }
}

pub struct Difference<'a>(pub &'a Function, pub &'a Function);

impl Curve for Difference<'_> {
    fn value(&self, x: f64) -> f64 {
        self.0.value(x) - self.1.value(x)
    }
    fn dual(&self, x: f64) -> Dual {
        let (a, b) = (self.0.dual(x), self.1.dual(x));
        Dual { v: a.v - b.v, d: a.d - b.d }
    }
}

struct Compiler<'a> {
    definitions: &'a Definitions,
    nodes: usize,
    calls: usize,
    undefined: Vec<String>,
}

type Compiled = Result<Node, CompileError>;

/// A function of `x` and `y`.
#[derive(Debug, Clone)]
pub struct Function2(Node);

impl Function2 {
    pub fn value(&self, x: f64, y: f64) -> f64 {
        self.0.value(x, y)
    }
}

/// Compiles `text` as a function of `x`, inlining definitions.
pub fn compile(text: &str, definitions: &Definitions) -> Result<Function, CompileError> {
    let scope = BTreeMap::from([("x".to_string(), Node::X)]);
    compile_in(text, definitions, scope).map(Function)
}

/// Compiles `text` as a function of `x` and `y`.
pub fn compile2(text: &str, definitions: &Definitions) -> Result<Function2, CompileError> {
    let scope = BTreeMap::from([("x".to_string(), Node::X), ("y".to_string(), Node::Y)]);
    compile_in(text, definitions, scope).map(Function2)
}

fn compile_in(text: &str, definitions: &Definitions, scope: BTreeMap<String, Node>) -> Compiled {
    let ast = parse(text).map_err(|e| CompileError::Other(e.0))?;
    let mut c = Compiler { definitions, nodes: 0, calls: 0, undefined: Vec::new() };
    let node = c.node(&ast, &scope)?;
    if c.undefined.is_empty() {
        Ok(node)
    } else {
        Err(CompileError::Undefined(c.undefined))
    }
}

/// The value of an expression without `x`.
pub fn constant(ast: &Ast, definitions: &Definitions) -> Result<f64, String> {
    let mut c = Compiler { definitions, nodes: 0, calls: 0, undefined: Vec::new() };
    let node = c.node(ast, &BTreeMap::new()).map_err(|e| e.to_string())?;
    if c.undefined.is_empty() {
        Ok(node.value(f64::NAN, f64::NAN))
    } else {
        Err(CompileError::Undefined(c.undefined).to_string())
    }
}

impl Compiler<'_> {
    fn node(&mut self, ast: &Ast, scope: &BTreeMap<String, Node>) -> Compiled {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(CompileError::Other("expression too large to plot".into()));
        }
        let mut sub = |a: &Ast| self.node(a, scope).map(Box::new);
        let node = match ast {
            Ast::Num(n) => Node::Const(*n),
            Ast::Neg(a) => Node::Neg(sub(a)?),
            Ast::Not(a) => Node::Not(sub(a)?),
            Ast::Bin(op, a, b) => Node::Bin(*op, sub(a)?, sub(b)?),
            Ast::Name(name) => return self.name(name, scope),
            Ast::Call(name, args) => return self.call(name, args, scope),
        };
        Ok(fold(node))
    }

    fn name(&mut self, name: &str, scope: &BTreeMap<String, Node>) -> Compiled {
        if let Some(node) = scope.get(name) {
            self.nodes += size(node);
            return Ok(node.clone());
        }
        match name {
            "pi" => return Ok(Node::Const(std::f64::consts::PI)),
            "e" => return Ok(Node::Const(std::f64::consts::E)),
            "i" => return Err(CompileError::Other("complex values cannot be plotted".into())),
            _ => {}
        }
        let definitions = self.definitions;
        match definitions.get(name) {
            Some(d) if d.params.is_empty() => {
                let calls = self.calls;
                let exact = self.inline(name, &d.body, &BTreeMap::new());
                let approx = d.approx.as_deref().and_then(|a| a.parse().ok());
                match (exact, approx) {
                    (Err(_), Some(value)) => {
                        self.calls = calls;
                        Ok(Node::Const(value))
                    }
                    (exact, _) => exact,
                }
            }
            Some(_) => Err(CompileError::Other(format!("{name} is a function: write {name}(x)"))),
            None => {
                if !self.undefined.iter().any(|n| n == name) {
                    self.undefined.push(name.to_string());
                }
                Ok(Node::Const(f64::NAN))
            }
        }
    }

    fn inline(&mut self, name: &str, body: &str, scope: &BTreeMap<String, Node>) -> Compiled {
        self.calls += 1;
        if self.calls > MAX_CALLS {
            return Err(CompileError::Other(format!("{name} refers to itself")));
        }
        let ast = parse(body).map_err(|e| CompileError::Other(format!("{name}: {}", e.0)))?;
        let node = self.node(&ast, scope)?;
        self.calls -= 1;
        Ok(node)
    }

    fn call(&mut self, name: &str, args: &[Ast], scope: &BTreeMap<String, Node>) -> Compiled {
        let definitions = self.definitions;
        let mut nodes = Vec::with_capacity(args.len());
        // A user definition wins, as it does in the CAS.
        if let Some(d) = definitions.get(name) {
            if d.params.is_empty() {
                return Err(CompileError::Other(format!("{name} is not a function: write {name}*(...)")));
            }
            if d.params.len() != args.len() {
                return Err(CompileError::Other(format!("{name} takes {} argument(s)", d.params.len())));
            }
            for a in args {
                nodes.push(self.node(a, scope)?);
            }
            let inner = d.params.iter().cloned().zip(nodes).collect();
            return self.inline(name, &d.body, &inner);
        }
        let function = FUNCTIONS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f);
        if function.is_none() && !OTHER_BUILT_INS.contains(&name) {
            return Err(CompileError::UnknownFunction(name.into()));
        }
        for a in args {
            nodes.push(self.node(a, scope)?);
        }
        let count = nodes.len();
        let mut args = nodes.into_iter().map(Box::new);
        let mut next = || args.next().expect("count checked");
        let node = match (name, count) {
            (_, 1) if function.is_some() => Node::Fun(function.expect("checked"), next()),
            ("factorial", 1) => {
                let plus_one = Node::Bin(Op::Add, next(), Box::new(Node::Const(1.0)));
                Node::Fun(Fun::Gamma, Box::new(plus_one))
            }
            ("min", 2) => Node::Min(next(), next()),
            ("max", 2) => Node::Max(next(), next()),
            ("surd", 2) => Node::Surd(next(), next()),
            ("when" | "ifte", 3) => Node::When(next(), next(), next()),
            ("piecewise", 2..) => {
                let mut parts: Vec<Node> = args.map(|n| *n).collect();
                let mut result = if parts.len() % 2 == 1 {
                    parts.pop().expect("not empty")
                } else {
                    Node::Const(f64::NAN)
                };
                while let (Some(value), Some(condition)) = (parts.pop(), parts.pop()) {
                    result = Node::When(Box::new(condition), Box::new(value), Box::new(result));
                }
                result
            }
            _ => return Err(CompileError::Other(format!("wrong number of arguments for {name}()"))),
        };
        Ok(fold(node))
    }
}

fn size(node: &Node) -> usize {
    1 + match node {
        Node::Const(_) | Node::X | Node::Y => 0,
        Node::Neg(a) | Node::Not(a) | Node::Fun(_, a) => size(a),
        Node::Bin(_, a, b) | Node::Min(a, b) | Node::Max(a, b) | Node::Surd(a, b) => size(a) + size(b),
        Node::When(a, b, c) => size(a) + size(b) + size(c),
    }
}

/// Replaces an operation on constants by its result.
fn fold(node: Node) -> Node {
    let constant = |n: &Node| matches!(n, Node::Const(_));
    let all = match &node {
        Node::Const(_) | Node::X | Node::Y => false,
        Node::Neg(a) | Node::Not(a) | Node::Fun(_, a) => constant(a),
        Node::Bin(_, a, b) | Node::Min(a, b) | Node::Max(a, b) | Node::Surd(a, b) => {
            constant(a) && constant(b)
        }
        Node::When(a, b, c) => constant(a) && constant(b) && constant(c),
    };
    if all { Node::Const(node.value(0.0, 0.0)) } else { node }
}

fn truth(b: bool) -> f64 {
    f64::from(u8::from(b))
}

fn surd(a: f64, n: f64) -> f64 {
    if n == 3.0 {
        a.cbrt()
    } else if a < 0.0 && n.fract() == 0.0 && n % 2.0 != 0.0 {
        -(-a).powf(1.0 / n)
    } else {
        a.powf(1.0 / n)
    }
}

/// Giac rounds halves up: `round(-2.5) = -2`.
fn round(a: f64) -> f64 {
    (a + 0.5).floor()
}

impl Node {
    fn value(&self, x: f64, y: f64) -> f64 {
        match self {
            Node::Const(c) => *c,
            Node::X => x,
            Node::Y => y,
            Node::Neg(a) => -a.value(x, y),
            Node::Not(a) => truth(a.value(x, y) == 0.0),
            Node::Bin(op, a, b) => {
                let (a, b) = (a.value(x, y), b.value(x, y));
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div => a / b,
                    Op::Pow => a.powf(b),
                    Op::Lt => truth(a < b),
                    Op::Le => truth(a <= b),
                    Op::Gt => truth(a > b),
                    Op::Ge => truth(a >= b),
                    Op::Eq => truth(a == b),
                    Op::Ne => truth(a != b),
                    Op::And => truth(a != 0.0 && b != 0.0),
                    Op::Or => truth(a != 0.0 || b != 0.0),
                }
            }
            Node::Min(a, b) => a.value(x, y).min(b.value(x, y)),
            Node::Max(a, b) => a.value(x, y).max(b.value(x, y)),
            Node::Surd(a, n) => surd(a.value(x, y), n.value(x, y)),
            Node::When(c, a, b) => {
                if c.value(x, y) != 0.0 { a.value(x, y) } else { b.value(x, y) }
            }
            Node::Fun(f, a) => {
                let a = a.value(x, y);
                match f {
                    Fun::Sin => a.sin(),
                    Fun::Cos => a.cos(),
                    Fun::Tan => a.tan(),
                    Fun::Cot => a.tan().recip(),
                    Fun::Sec => a.cos().recip(),
                    Fun::Csc => a.sin().recip(),
                    Fun::Asin => a.asin(),
                    Fun::Acos => a.acos(),
                    Fun::Atan => a.atan(),
                    Fun::Sinh => a.sinh(),
                    Fun::Cosh => a.cosh(),
                    Fun::Tanh => a.tanh(),
                    Fun::Asinh => a.asinh(),
                    Fun::Acosh => a.acosh(),
                    Fun::Atanh => a.atanh(),
                    Fun::Exp => a.exp(),
                    Fun::Ln => a.ln(),
                    Fun::Log10 => a.log10(),
                    Fun::Sqrt => a.sqrt(),
                    Fun::Abs => a.abs(),
                    Fun::Sign => if a == 0.0 { 0.0 } else { a.signum() },
                    Fun::Floor => a.floor(),
                    Fun::Ceil => a.ceil(),
                    Fun::Round => round(a),
                    Fun::Gamma => libm::tgamma(a),
                }
            }
        }
    }

    fn dual(&self, x: f64) -> Dual {
        let constant = |v| Dual { v, d: 0.0 };
        match self {
            Node::Const(c) => constant(*c),
            Node::X => Dual { v: x, d: 1.0 },
            Node::Y => constant(f64::NAN),
            Node::Neg(a) => {
                let a = a.dual(x);
                Dual { v: -a.v, d: -a.d }
            }
            Node::Not(_) => constant(self.value(x, f64::NAN)),
            Node::Bin(op, na, nb) => {
                let (a, b) = (na.dual(x), nb.dual(x));
                match op {
                    Op::Add => Dual { v: a.v + b.v, d: a.d + b.d },
                    Op::Sub => Dual { v: a.v - b.v, d: a.d - b.d },
                    Op::Mul => Dual { v: a.v * b.v, d: a.d * b.v + a.v * b.d },
                    Op::Div => Dual { v: a.v / b.v, d: (a.d - a.v / b.v * b.d) / b.v },
                    Op::Pow => {
                        let v = a.v.powf(b.v);
                        let from_base = if a.d == 0.0 { 0.0 } else { b.v * a.v.powf(b.v - 1.0) * a.d };
                        let from_exponent = if b.d == 0.0 { 0.0 } else { v * a.v.ln() * b.d };
                        Dual { v, d: from_base + from_exponent }
                    }
                    _ => constant(self.value(x, f64::NAN)),
                }
            }
            Node::Min(a, b) => {
                let (a, b) = (a.dual(x), b.dual(x));
                if a.v <= b.v { a } else { b }
            }
            Node::Max(a, b) => {
                let (a, b) = (a.dual(x), b.dual(x));
                if a.v >= b.v { a } else { b }
            }
            Node::Surd(a, n) => {
                let (a, n) = (a.dual(x), n.value(x, f64::NAN));
                let v = surd(a.v, n);
                Dual { v, d: if a.d == 0.0 { 0.0 } else { v / (n * a.v) * a.d } }
            }
            Node::When(c, a, b) => {
                if c.value(x, f64::NAN) != 0.0 { a.dual(x) } else { b.dual(x) }
            }
            Node::Fun(f, a) => {
                let a = a.dual(x);
                let v = Node::Fun(*f, Box::new(Node::Const(a.v))).value(0.0, 0.0);
                let slope = match f {
                    Fun::Sin => a.v.cos(),
                    Fun::Cos => -a.v.sin(),
                    Fun::Tan => 1.0 + v * v,
                    Fun::Cot => -(1.0 + v * v),
                    Fun::Sec => v * a.v.tan(),
                    Fun::Csc => -v / a.v.tan(),
                    Fun::Asin => (1.0 - a.v * a.v).sqrt().recip(),
                    Fun::Acos => -(1.0 - a.v * a.v).sqrt().recip(),
                    Fun::Atan => (1.0 + a.v * a.v).recip(),
                    Fun::Sinh => a.v.cosh(),
                    Fun::Cosh => a.v.sinh(),
                    Fun::Tanh => 1.0 - v * v,
                    Fun::Asinh => (a.v * a.v + 1.0).sqrt().recip(),
                    Fun::Acosh => (a.v * a.v - 1.0).sqrt().recip(),
                    Fun::Atanh => (1.0 - a.v * a.v).recip(),
                    Fun::Exp => v,
                    Fun::Ln => a.v.recip(),
                    Fun::Log10 => (a.v * std::f64::consts::LN_10).recip(),
                    Fun::Sqrt => 0.5 / v,
                    Fun::Abs => if a.v < 0.0 { -1.0 } else { 1.0 },
                    Fun::Sign | Fun::Floor | Fun::Ceil | Fun::Round => 0.0,
                    Fun::Gamma => v * digamma(a.v),
                };
                Dual { v, d: if a.d == 0.0 { 0.0 } else { slope * a.d } }
            }
        }
    }
}

/// Derivative of ln(Gamma): recurrence up to 10, then the asymptotic series.
fn digamma(mut x: f64) -> f64 {
    use std::f64::consts::PI;
    if x < 0.5 {
        return digamma(1.0 - x) - PI / (PI * x).tan();
    }
    let mut shift = 0.0;
    while x < 10.0 {
        shift -= 1.0 / x;
        x += 1.0;
    }
    let y = 1.0 / (x * x);
    let series = y * (1.0 / 12.0 - y * (1.0 / 120.0 - y * (1.0 / 252.0 - y * (1.0 / 240.0 - y / 132.0))));
    shift + x.ln() - 0.5 / x - series
}

#[cfg(test)]
mod tests {
    use super::*;

    fn define(items: &[(&str, &[&str], &str)]) -> Definitions {
        items
            .iter()
            .map(|(n, p, b)| {
                let params = p.iter().map(|s| s.to_string()).collect();
                (n.to_string(), Definition { params, body: b.to_string(), approx: None })
            })
            .collect()
    }

    #[test]
    fn inlines_definitions() {
        let d = define(&[("a", &[], "2*√2"), ("f", &["t"], "a*t^2"), ("g", &["u", "v"], "u-v")]);
        let f = compile("f(x+1)+g(1,x)", &d).unwrap();
        assert!((f.value(2.0) - (2.0 * 8f64.sqrt() * 4.5 - 1.0)).abs() < 1e-12, "{}", f.value(2.0));
    }

    #[test]
    fn a_parameter_hides_a_variable() {
        let d = define(&[("x", &[], "5"), ("a", &[], "7"), ("f", &["a"], "a+1")]);
        assert_eq!(compile("f(x)", &d).unwrap().value(1.0), 2.0);
    }

    #[test]
    fn reports_what_is_missing() {
        let d = define(&[("f", &["x"], "a*x+b")]);
        assert_eq!(
            compile("f(x)", &d).unwrap_err(),
            CompileError::Undefined(vec!["a".into(), "b".into()])
        );
        assert_eq!(
            compile("diff(sin(x),x)", &d).unwrap_err(),
            CompileError::UnknownFunction("diff".into())
        );
    }

    #[test]
    fn recursion_is_refused() {
        let d = define(&[
            ("f", &["x"], "f(x+1)"),
            ("g", &["x"], "h(x)+h(x)"), ("h", &["x"], "g(x)+g(x)"),
            ("a", &[], "a+1"),
        ]);
        for bad in ["f(x)", "g(x)", "a"] {
            assert!(matches!(compile(bad, &d), Err(CompileError::Other(_))), "{bad}");
        }
    }

    #[test]
    fn derivatives_match_finite_differences() {
        let none = Definitions::new();
        for text in [
            "x^3-2x", "x^x", "2^x", "sin(x)*exp(-x)", "tan(x)/x", "ln(x)^2", "atan(x^2)", "sqrt(x+1)",
            "surd(x,3)", "surd(x,5)", "asinh(x)", "acosh(x+1)", "atanh(x/3)", "asin(x/2)", "acos(x/2)",
            "sinh(x)-cosh(x)*tanh(x)", "cot(x)+sec(x)+csc(x)", "log10(x)", "Gamma(x)", "x!", "abs(x-3)",
            "max(x,1)+min(x,2)", "when(x>1,x^2,-x)", "x/(x^2+1)",
        ] {
            let f = compile(text, &none).unwrap();
            for x in [0.3, 0.7, 1.3] {
                let h = 1e-5;
                let numeric = (f.value(x + h) - f.value(x - h)) / (2.0 * h);
                let exact = f.dual(x);
                assert_eq!(exact.v, f.value(x), "{text}");
                assert!((exact.d - numeric).abs() < 1e-6 * (1.0 + numeric.abs()), "{text} at {x}: {} {numeric}", exact.d);
            }
        }
    }
}
