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

/// Variables and functions by name, and what an angle means in them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Definitions {
    all: BTreeMap<String, Definition>,
    /// Angles are in degrees rather than radians. Saved with the document.
    #[serde(skip)]
    pub degrees: bool,
}

impl Definitions {
    pub fn new() -> Self {
        Self::default()
    }

    /// No definitions, but the same angles.
    pub fn none(&self) -> Self {
        Self { all: BTreeMap::new(), degrees: self.degrees }
    }
}

impl std::ops::Deref for Definitions {
    type Target = BTreeMap<String, Definition>;
    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

impl std::ops::DerefMut for Definitions {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.all
    }
}

impl FromIterator<(String, Definition)> for Definitions {
    fn from_iter<T: IntoIterator<Item = (String, Definition)>>(items: T) -> Self {
        Self { all: items.into_iter().collect(), degrees: false }
    }
}

impl<const N: usize> From<[(String, Definition); N]> for Definitions {
    fn from(items: [(String, Definition); N]) -> Self {
        items.into_iter().collect()
    }
}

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
            Self::Undefined(names) => f.write_str(&tr!("{0} has no value", names.join(", "))),
            Self::UnknownFunction(name) => f.write_str(&tr!("{0}() cannot be plotted", name)),
            Self::Other(m) => f.write_str(m),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fun {
    Sin, Cos, Tan, Cot, Sec, Csc, Asin, Acos, Atan, Sinh, Cosh, Tanh, Asinh, Acosh, Atanh,
    Exp, Ln, Log10, Sqrt, Abs, Sign, Floor, Ceil, Round, Gamma,
    /// With angles in degrees.
    SinD, CosD, TanD, CotD, SecD, CscD, AsinD, AcosD, AtanD,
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

const TAKE_ANGLES: &[&str] = &["sin", "cos", "tan", "cot", "sec", "csc"];
const GIVE_ANGLES: &[&str] = &["asin", "arcsin", "acos", "arccos", "atan", "arctan"];

/// Whether the angle unit matters for one of these names.
pub fn about_angles(name: &str) -> bool {
    TAKE_ANGLES.contains(&name) || GIVE_ANGLES.contains(&name)
}

/// Rewrites an expression so that it keeps its value when angles change to
/// degrees, or back to radians.
pub fn change_unit(text: &str, to_degrees: bool) -> String {
    let (more, less) = if to_degrees { ("*180/pi", "*pi/180") } else { ("*pi/180", "*180/pi") };
    // Undoing the last change keeps expressions from growing.
    let scaled = |arg: &str, factor: &str, opposite: &str| match arg.strip_suffix(opposite) {
        Some(inner) if balanced(inner) => inner.strip_prefix('(').and_then(|i| i.strip_suffix(')'))
            .filter(|i| balanced(i)).unwrap_or(inner).to_string(),
        _ => format!("({arg}){factor}"),
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_alphabetic() || c == '_') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        rest = after;
        let close = after.starts_with('(').then(|| closing(after)).flatten();
        let Some(close) = close.filter(|_| about_angles(name)) else {
            out.push_str(name);
            continue;
        };
        let arg = change_unit(&after[1..close], to_degrees);
        rest = &after[close + 1..];
        if TAKE_ANGLES.contains(&name) {
            out.push_str(&format!("{name}({})", scaled(&arg, more, less)));
        } else {
            out.push_str(&format!("({name}({arg}){less})"));
        }
    }
    out + rest
}

/// Where the bracket that `text` starts with ends.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(i);
        }
    }
    None
}

fn balanced(text: &str) -> bool {
    let mut depth = 0;
    text.chars().all(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth >= 0
    }) && depth == 0
}

/// Names that a definition may not take over.
pub fn is_reserved(name: &str) -> bool {
    OTHER_BUILT_INS.contains(&name) || FUNCTIONS.iter().any(|(n, _)| *n == name)
}

#[derive(Debug, Clone)]
enum Node {
    Const(f64),
    X,
    Y,
    Z,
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
        self.0.value(x, f64::NAN, f64::NAN)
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
        self.0.value(x, y, f64::NAN)
    }
}

/// A function of three variables.
#[derive(Debug, Clone)]
pub struct Function3(Node);

impl Function3 {
    pub fn value(&self, x: f64, y: f64, z: f64) -> f64 {
        self.0.value(x, y, z)
    }
}

/// Compiles an expression as a function of the three names.
pub fn compile_ast3(ast: &Ast, definitions: &Definitions, names: [&str; 3]) -> Result<Function3, CompileError> {
    let scope = names.map(String::from).into_iter().zip([Node::X, Node::Y, Node::Z]).collect();
    compile_ast(ast, definitions, scope).map(Function3)
}

/// Compiles an expression as a function of the variable `name`.
pub fn compile_with(ast: &Ast, definitions: &Definitions, name: &str) -> Result<Function, CompileError> {
    compile_ast(ast, definitions, BTreeMap::from([(name.to_string(), Node::X)])).map(Function)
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

/// The same for an expression that is already parsed.
pub fn compile_ast2(ast: &Ast, definitions: &Definitions) -> Result<Function2, CompileError> {
    let scope = BTreeMap::from([("x".to_string(), Node::X), ("y".to_string(), Node::Y)]);
    compile_ast(ast, definitions, scope).map(Function2)
}

/// Compiles `text` as a function of `t`.
pub fn compile_t(text: &str, definitions: &Definitions) -> Result<Function, CompileError> {
    compile_in(text, definitions, BTreeMap::from([("t".to_string(), Node::X)])).map(Function)
}

fn compile_in(text: &str, definitions: &Definitions, scope: BTreeMap<String, Node>) -> Compiled {
    let ast = parse(text).map_err(|e| CompileError::Other(e.0))?;
    compile_ast(&ast, definitions, scope)
}

fn compile_ast(ast: &Ast, definitions: &Definitions, scope: BTreeMap<String, Node>) -> Compiled {
    let mut c = Compiler { definitions, nodes: 0, calls: 0, undefined: Vec::new() };
    let node = c.node(ast, &scope)?;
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
        Ok(node.value(f64::NAN, f64::NAN, f64::NAN))
    } else {
        Err(CompileError::Undefined(c.undefined).to_string())
    }
}

impl Compiler<'_> {
    fn node(&mut self, ast: &Ast, scope: &BTreeMap<String, Node>) -> Compiled {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(CompileError::Other(tr!("expression too large to plot")));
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
            "i" => return Err(CompileError::Other(tr!("complex values cannot be plotted"))),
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
            Some(_) => Err(CompileError::Other(tr!("{0} is a function: write {0}(x)", name))),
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
            return Err(CompileError::Other(tr!("{0} refers to itself", name)));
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
                return Err(CompileError::Other(tr!("{0} is not a function: write {0}*(...)", name)));
            }
            if d.params.len() != args.len() {
                return Err(CompileError::Other(tr!("{0} takes {1} argument(s)", name, d.params.len())));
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
            (_, 1) if function.is_some() => {
                let f = function.expect("checked");
                Node::Fun(if self.definitions.degrees { in_degrees(f) } else { f }, next())
            }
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
            _ => return Err(CompileError::Other(tr!("wrong number of arguments for {0}()", name))),
        };
        Ok(fold(node))
    }
}

fn size(node: &Node) -> usize {
    1 + match node {
        Node::Const(_) | Node::X | Node::Y | Node::Z => 0,
        Node::Neg(a) | Node::Not(a) | Node::Fun(_, a) => size(a),
        Node::Bin(_, a, b) | Node::Min(a, b) | Node::Max(a, b) | Node::Surd(a, b) => size(a) + size(b),
        Node::When(a, b, c) => size(a) + size(b) + size(c),
    }
}

/// Replaces an operation on constants by its result.
fn fold(node: Node) -> Node {
    let constant = |n: &Node| matches!(n, Node::Const(_));
    let all = match &node {
        Node::Const(_) | Node::X | Node::Y | Node::Z => false,
        Node::Neg(a) | Node::Not(a) | Node::Fun(_, a) => constant(a),
        Node::Bin(_, a, b) | Node::Min(a, b) | Node::Max(a, b) | Node::Surd(a, b) => {
            constant(a) && constant(b)
        }
        Node::When(a, b, c) => constant(a) && constant(b) && constant(c),
    };
    if all { Node::Const(node.value(0.0, 0.0, 0.0)) } else { node }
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

fn in_degrees(f: Fun) -> Fun {
    match f {
        Fun::Sin => Fun::SinD,
        Fun::Cos => Fun::CosD,
        Fun::Tan => Fun::TanD,
        Fun::Cot => Fun::CotD,
        Fun::Sec => Fun::SecD,
        Fun::Csc => Fun::CscD,
        Fun::Asin => Fun::AsinD,
        Fun::Acos => Fun::AcosD,
        Fun::Atan => Fun::AtanD,
        other => other,
    }
}

/// Exact at multiples of 30 and 90 degrees, where radians can't be.
fn sin_degrees(a: f64) -> f64 {
    let r = a % 360.0;
    let (r, sign) = if r < 0.0 { (-r, -1.0) } else { (r, 1.0) };
    let (r, sign) = if r >= 180.0 { (r - 180.0, -sign) } else { (r, sign) };
    let r = if r > 90.0 { 180.0 - r } else { r };
    if r == 0.0 {
        0.0
    } else if r == 30.0 {
        0.5 * sign
    } else if r <= 45.0 {
        r.to_radians().sin() * sign
    } else {
        (90.0 - r).to_radians().cos() * sign
    }
}

fn cos_degrees(a: f64) -> f64 {
    sin_degrees(90.0 - a % 360.0)
}

/// Giac rounds halves up: `round(-2.5) = -2`.
fn round(a: f64) -> f64 {
    (a + 0.5).floor()
}

impl Node {
    fn value(&self, x: f64, y: f64, z: f64) -> f64 {
        match self {
            Node::Const(c) => *c,
            Node::X => x,
            Node::Y => y,
            Node::Z => z,
            Node::Neg(a) => -a.value(x, y, z),
            Node::Not(a) => truth(a.value(x, y, z) == 0.0),
            Node::Bin(op, a, b) => {
                let (a, b) = (a.value(x, y, z), b.value(x, y, z));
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
            Node::Min(a, b) => a.value(x, y, z).min(b.value(x, y, z)),
            Node::Max(a, b) => a.value(x, y, z).max(b.value(x, y, z)),
            Node::Surd(a, n) => surd(a.value(x, y, z), n.value(x, y, z)),
            Node::When(c, a, b) => {
                if c.value(x, y, z) != 0.0 { a.value(x, y, z) } else { b.value(x, y, z) }
            }
            Node::Fun(f, a) => {
                let a = a.value(x, y, z);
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
                    Fun::SinD => sin_degrees(a),
                    Fun::CosD => cos_degrees(a),
                    Fun::TanD => sin_degrees(a) / cos_degrees(a),
                    Fun::CotD => cos_degrees(a) / sin_degrees(a),
                    Fun::SecD => cos_degrees(a).recip(),
                    Fun::CscD => sin_degrees(a).recip(),
                    Fun::AsinD => a.asin().to_degrees(),
                    Fun::AcosD => a.acos().to_degrees(),
                    Fun::AtanD => a.atan().to_degrees(),
                }
            }
        }
    }

    fn dual(&self, x: f64) -> Dual {
        let constant = |v| Dual { v, d: 0.0 };
        match self {
            Node::Const(c) => constant(*c),
            Node::X => Dual { v: x, d: 1.0 },
            Node::Y | Node::Z => constant(f64::NAN),
            Node::Neg(a) => {
                let a = a.dual(x);
                Dual { v: -a.v, d: -a.d }
            }
            Node::Not(_) => constant(self.value(x, f64::NAN, f64::NAN)),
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
                    _ => constant(self.value(x, f64::NAN, f64::NAN)),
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
                let (a, n) = (a.dual(x), n.value(x, f64::NAN, f64::NAN));
                let v = surd(a.v, n);
                Dual { v, d: if a.d == 0.0 { 0.0 } else { v / (n * a.v) * a.d } }
            }
            Node::When(c, a, b) => {
                if c.value(x, f64::NAN, f64::NAN) != 0.0 { a.dual(x) } else { b.dual(x) }
            }
            Node::Fun(f, a) => {
                let a = a.dual(x);
                let v = Node::Fun(*f, Box::new(Node::Const(a.v))).value(0.0, 0.0, 0.0);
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
                    Fun::SinD => cos_degrees(a.v).to_radians(),
                    Fun::CosD => -sin_degrees(a.v).to_radians(),
                    Fun::TanD => (1.0 + v * v).to_radians(),
                    Fun::CotD => -(1.0 + v * v).to_radians(),
                    Fun::SecD => (v * v * sin_degrees(a.v)).to_radians(),
                    Fun::CscD => -(v * v * cos_degrees(a.v)).to_radians(),
                    Fun::AsinD => (1.0 - a.v * a.v).sqrt().recip().to_degrees(),
                    Fun::AcosD => -(1.0 - a.v * a.v).sqrt().recip().to_degrees(),
                    Fun::AtanD => (1.0 + a.v * a.v).recip().to_degrees(),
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
    fn degrees() {
        let d = Definitions { degrees: true, ..Definitions::new() };
        let at = |text: &str, x: f64| compile(text, &d).unwrap().dual(x);
        for (text, x, v) in [
            ("sin(x)", 180.0, 0.0), ("sin(x)", 30.0, 0.5), ("sin(x)", -390.0, -0.5), ("cos(x)", 90.0, 0.0),
            ("cos(x)", 60.0, 0.5), ("cos(x)", -720.0, 1.0), ("tan(x)", 180.0, 0.0), ("acos(x)", -1.0, 180.0),
            ("sin(x)", 3.6e9, 0.0), ("sinh(x)", 0.0, 0.0),
        ] {
            assert_eq!(at(text, x).v, v, "{text} at {x}");
        }
        assert!(!at("tan(x)", 90.0).v.is_finite());
        let names = ["sin(x)", "cos(x)", "tan(x)", "cot(x)", "sec(x)", "csc(x)"];
        for text in names {
            for x in [-1000.3, -123.4, 1e-3, 12.0, 44.9, 45.1, 100.0, 200.0, 359.0] {
                let plain = compile(&text.replace('x', "(x*pi/180)"), &Definitions::new());
                let (a, b) = (at(text, x), plain.unwrap_or_else(|_| panic!("{text}")).dual(x));
                assert!((a.v - b.v).abs() < 1e-9 * (1.0 + b.v.abs()), "{text} at {x}: {a:?} {b:?}");
                assert!((a.d - b.d).abs() < 1e-9 * (1.0 + b.d.abs()), "{text} at {x}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn values_survive_a_change_of_unit() {
        let mut degrees = Definitions::new();
        degrees.degrees = true;
        let value = |t: &str, d: &Definitions| compile(t, d).unwrap_or_else(|e| panic!("{t}: {e}")).value(f64::NAN);
        for text in ["sin(20)", "2*asin(1/3)", "sin(asin(0.2)+1)", "sinh(1)+cos(sin(3))^2", "atan(1)/tan(2)", "pi/6"] {
            let there = change_unit(text, true);
            let back = change_unit(&there, false);
            let v = value(text, &Definitions::new());
            assert!((value(&there, &degrees) - v).abs() < 1e-12, "{text} -> {there}");
            assert!((value(&back, &Definitions::new()) - v).abs() < 1e-12, "{text} -> {there} -> {back}");
        }
        assert_eq!(change_unit("sin(20)", true), "sin((20)*180/pi)");
        assert_eq!(change_unit("sin((20)*180/pi)", false), "sin(20)");
        assert_eq!(change_unit("asinh(x)+sin_a", true), "asinh(x)+sin_a");
    }

    #[test]
    fn chained_conditions() {
        let f = compile("piecewise(0<=x<1,x,1<=x<2<3,5,-1)", &Definitions::new()).unwrap();
        for (x, y) in [(-0.5, -1.0), (0.0, 0.0), (0.5, 0.5), (1.0, 5.0), (2.0, -1.0)] {
            assert_eq!(f.value(x), y, "{x}");
        }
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
