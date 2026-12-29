//! Curves that aren't the graph of a function of `x`: parametric and polar
//! ones, equations in `x` and `y`, and the regions of inequalities.

use crate::document::split_items;
use crate::eval::{compile_ast2, compile_t, CompileError, Curve, Definitions, Function, Function2};
use crate::parse::{names, parse, Ast, Op};
use crate::plot::View;
use crate::sequence;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// `y = f(x)`; the text is just `f(x)`.
    #[default]
    Function,
    /// `r=f(t)`
    Polar,
    /// `(x(t),y(t))`
    Parametric,
    /// `x^2+y^2=9`, `y<x^2 and x>0`
    Equation,
    /// `y'=f(x,y)`
    Slope,
    /// `u(n+1)=u(n)/2+3`
    Sequence,
}

/// The name of the parameter, and of the angle.
pub const PARAMETER: &str = "t";

fn after_equals<'a>(text: &'a str, left: &str) -> Option<&'a str> {
    let rest = text.trim().strip_prefix(left)?.trim_start().strip_prefix('=')?;
    (!rest.starts_with('=')).then(|| rest.trim())
}

/// The two sides of the only comparison outside brackets.
fn sides(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '<' | '>' | '=' if depth == 0 => {
                let right = text[i + 1..].strip_prefix('=').unwrap_or(&text[i + 1..]);
                return Some((text[..i].trim(), right.trim()));
            }
            _ => {}
        }
    }
    None
}

/// Recognises what somebody typed, and tidies it.
pub fn classify(text: &str) -> Result<(Kind, String), String> {
    let text = text.trim();
    let inner = [('(', ')'), ('[', ']')]
        .into_iter()
        .find_map(|(open, close)| text.strip_prefix(open)?.strip_suffix(close))
        .filter(|t| split_items(t).len() > 1);
    let items = split_items(inner.unwrap_or(text));
    if items.len() > 1 {
        let &[x, y] = items.as_slice() else {
            return Err("Write two formulas with a comma in between: x(t), y(t)".into());
        };
        let (x, y) = (after_equals(x, "x").unwrap_or(x.trim()), after_equals(y, "y").unwrap_or(y.trim()));
        if x.is_empty() || y.is_empty() {
            return Err("Write two formulas with a comma in between: x(t), y(t)".into());
        }
        return Ok((Kind::Parametric, format!("({x},{y})")));
    }
    if let Some(found) = sequence::recognise(text) {
        return Ok((Kind::Sequence, found?));
    }
    for prime in ["y'", "y′", "diff(y,x)"] {
        if let Some(f) = after_equals(text, prime) {
            return Ok((Kind::Slope, format!("y'={f}")));
        }
    }
    if let Some(r) = after_equals(text, "r").or_else(|| after_equals(text, "r(t)")) {
        return Ok((Kind::Polar, format!("r={r}")));
    }
    if let Some(right) = after_equals(text, "y").or_else(|| after_equals(text, "f(x)")) {
        if sides(right).is_none() && !names(right).iter().any(|n| n == "y") {
            return Ok((Kind::Function, right.into()));
        }
    }
    fn compares(ast: &Ast) -> bool {
        match ast {
            Ast::Bin(Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Eq | Op::Ne, ..) => true,
            Ast::Bin(Op::And | Op::Or, a, b) => compares(a) || compares(b),
            Ast::Not(a) => compares(a),
            _ => false,
        }
    }
    if parse(text).is_ok_and(|a| compares(&a)) {
        return Ok((Kind::Equation, text.into()));
    }
    Ok((Kind::Function, text.into()))
}

/// What the CAS has to rewrite for a curve that uses calculus.
pub fn for_cas(kind: Kind, text: &str) -> Result<String, String> {
    Ok(match kind {
        Kind::Function => text.into(),
        Kind::Polar => text.trim_start_matches("r=").into(),
        Kind::Slope => text.trim_start_matches("y'=").into(),
        Kind::Parametric => format!("[{}]", &text[1..text.len() - 1]),
        Kind::Sequence => match text.split_once('=') {
            Some((_, right)) if !right.contains("u(") => right.into(),
            _ => return Err("Only functions with a value for every number work in a recurrence".into()),
        },
        Kind::Equation => {
            let one = parse(text).is_ok_and(|a| !matches!(a, Ast::Bin(Op::And | Op::Or, ..) | Ast::Not(_)));
            let (a, b) = sides(text).filter(|_| one).ok_or("Calculus works in a single equation, without and/or")?;
            format!("[{a},{b}]")
        }
    })
}

/// Puts the CAS's answer to [`for_cas`] back into the curve's form.
pub fn from_cas(kind: Kind, text: &str, answer: &str) -> Option<String> {
    if kind == Kind::Function {
        return Some(answer.into());
    }
    if kind == Kind::Polar {
        return Some(format!("r={answer}"));
    }
    if kind == Kind::Slope {
        return Some(format!("y'={answer}"));
    }
    if kind == Kind::Sequence {
        return Some(format!("{}={answer}", text.split_once('=')?.0));
    }
    let answer = answer.trim();
    let items = answer.strip_prefix("list").unwrap_or(answer).strip_prefix('[')?.strip_suffix(']')?;
    let &[a, b] = split_items(items).as_slice() else { return None };
    if kind == Kind::Parametric {
        return Some(format!("({a},{b})"));
    }
    let (left, right) = sides(text)?;
    let from = left.as_ptr() as usize - text.as_ptr() as usize + left.len();
    let to = right.as_ptr() as usize - text.as_ptr() as usize;
    Some(format!("({a}){}({b})", &text[from..to]))
}

// --- Parametric and polar curves ---

#[derive(Debug, Clone)]
enum Shape {
    Xy(Function, Function),
    /// The radius, and how many radians the unit of angles is.
    Polar(Function, f64),
}

#[derive(Debug, Clone)]
pub struct Path {
    shape: Shape,
    pub from: f64,
    pub to: f64,
}

/// Where a curve is closest to a place on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Near {
    pub x: f64,
    pub y: f64,
    /// Parameter, for curves that have one.
    pub t: Option<f64>,
    /// Pixels.
    pub distance: f64,
}

type Pixel = Option<(f64, f64)>;

/// The visible part of the plane on a screen.
#[derive(Clone, Copy)]
pub(crate) struct Screen {
    pub view: View,
    pub width: f64,
    pub height: f64,
}

impl Screen {
    pub fn new(view: View, width: f64, height: f64) -> Option<Self> {
        (view.is_valid() && width >= 1.0 && height >= 1.0).then_some(Self { view, width, height })
    }
    pub fn px(&self, x: f64) -> f64 {
        (x - self.view.xmin) / (self.view.xmax - self.view.xmin) * self.width
    }
    pub fn py(&self, y: f64) -> f64 {
        (self.view.ymax - y) / (self.view.ymax - self.view.ymin) * self.height
    }
    fn x(&self, px: f64) -> f64 {
        self.view.xmin + px / self.width * (self.view.xmax - self.view.xmin)
    }
    fn y(&self, py: f64) -> f64 {
        self.view.ymax - py / self.height * (self.view.ymax - self.view.ymin)
    }
}

fn length(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The nearest point of the segment `a`-`b`, as a part of the way.
pub(crate) fn project(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let square = dx * dx + dy * dy;
    if square == 0.0 { 0.5 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / square).clamp(0.0, 1.0) }
}

fn between(a: (f64, f64), b: (f64, f64), part: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part)
}

const PATH_STEPS: usize = 400;
const PATH_SPLITS: u32 = 8;
const MAX_POINTS: usize = 20_000;

struct Pen<'a> {
    path: &'a Path,
    screen: Screen,
    out: Vec<f32>,
}

impl Path {
    pub fn compile(kind: Kind, text: &str, d: &Definitions, from: f64, to: f64) -> Result<Self, CompileError> {
        if names(text).iter().any(|n| n == "x" || n == "y") {
            return Err(CompileError::Other(format!("here the variable is {PARAMETER}, not x or y")));
        }
        let shape = if kind == Kind::Polar {
            let unit = if d.degrees { 1f64.to_radians() } else { 1.0 };
            Shape::Polar(compile_t(text.trim_start_matches("r="), d)?, unit)
        } else {
            let inner = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(text);
            let &[x, y] = split_items(inner).as_slice() else {
                return Err(CompileError::Other("a curve needs x(t) and y(t)".into()));
            };
            Shape::Xy(compile_t(x, d)?, compile_t(y, d)?)
        };
        Ok(Self { shape, from, to })
    }

    pub fn point(&self, t: f64) -> (f64, f64) {
        match &self.shape {
            Shape::Xy(x, y) => (x.value(t), y.value(t)),
            Shape::Polar(r, unit) => {
                let (r, (sin, cos)) = (r.value(t), (t * unit).sin_cos());
                (r * cos, r * sin)
            }
        }
    }

    pub fn radius(&self, t: f64) -> Option<f64> {
        match &self.shape {
            Shape::Xy(..) => None,
            Shape::Polar(r, _) => Some(r.value(t)),
        }
    }

    fn step(&self, i: usize, n: usize) -> f64 {
        self.from + (self.to - self.from) * i as f64 / n as f64
    }

    /// Pixel pairs with a NaN pair between pieces, as in [`crate::plot::sample`].
    pub fn sample(&self, view: View, width: f64, height: f64) -> Vec<f32> {
        let Some(screen) = Screen::new(view, width, height) else { return Vec::new() };
        let mut pen = Pen { path: self, screen, out: Vec::new() };
        let mut previous = (self.from, pen.at(self.from));
        if let Some(p) = previous.1 {
            pen.push(p);
        }
        for i in 1..=PATH_STEPS {
            let t = self.step(i, PATH_STEPS);
            let next = (t, pen.at(t));
            pen.segment(previous, next, 0);
            previous = next;
        }
        pen.out
    }

    pub fn nearest(&self, view: View, width: f64, height: f64, x: f64, y: f64) -> Option<Near> {
        let screen = Screen::new(view, width, height)?;
        let target = (screen.px(x), screen.py(y));
        let far = |t: f64| {
            let (x, y) = self.point(t);
            let d = length((screen.px(x), screen.py(y)), target);
            if d.is_nan() { f64::INFINITY } else { d }
        };
        let n = 2 * PATH_STEPS;
        let best = (0..=n).min_by(|a, b| far(self.step(*a, n)).total_cmp(&far(self.step(*b, n))))?;
        let (mut a, mut b) = (self.step(best.saturating_sub(1), n), self.step((best + 1).min(n), n));
        for _ in 0..50 {
            let (l, r) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if far(l) <= far(r) { b = r } else { a = l }
        }
        let t = [a + (b - a) / 2.0, self.step(best, n)].into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
        let distance = far(t);
        let (x, y) = self.point(t);
        distance.is_finite().then_some(Near { x, y, t: Some(t), distance })
    }
}

type Step = (f64, Pixel);

impl Pen<'_> {
    /// Far away points come closer, so that they stay drawable.
    fn at(&self, t: f64) -> Pixel {
        let (x, y) = self.path.point(t);
        let (x, y, s) = (self.screen.px(x), self.screen.py(y), &self.screen);
        let near = |v: f64, size: f64| v.clamp(-20.0 * size, 21.0 * size);
        (!x.is_nan() && !y.is_nan()).then(|| (near(x, s.width), near(y, s.height)))
    }

    fn push(&mut self, p: (f64, f64)) {
        self.out.extend([p.0 as f32, p.1 as f32]);
    }

    fn lift(&mut self) {
        if self.out.last().is_some_and(|v| !v.is_nan()) {
            self.out.extend([f32::NAN, f32::NAN]);
        }
    }

    fn segment(&mut self, a: Step, b: Step, splits: u32) {
        match (a.1, b.1) {
            (None, None) => {}
            (Some(_), None) => {
                let edge = self.edge(a, b.0);
                self.connect(a, edge, splits);
                self.lift();
            }
            (None, Some(_)) => {
                let edge = self.edge(b, a.0);
                self.lift();
                self.push(edge.1.expect("defined"));
                self.connect(edge, b, splits);
            }
            (Some(_), Some(_)) => self.connect(a, b, splits),
        }
    }

    /// The last defined point from `inside` towards the undefined `out`.
    fn edge(&self, inside: Step, mut out: f64) -> Step {
        let mut known = inside;
        for _ in 0..50 {
            let t = known.0 + (out - known.0) / 2.0;
            match self.at(t) {
                None => out = t,
                p => known = (t, p),
            }
        }
        known
    }

    fn connect(&mut self, a: Step, b: Step, splits: u32) {
        let (Some(pa), Some(pb)) = (a.1, b.1) else { return };
        let t = a.0 + (b.0 - a.0) / 2.0;
        let m = (t, self.at(t));
        let more = splits < PATH_SPLITS && self.out.len() / 2 < MAX_POINTS;
        let Some(pm) = m.1 else {
            if more {
                self.segment(a, m, splits + 1);
                self.segment(m, b, splits + 1);
            } else {
                self.lift();
                self.push(pb);
            }
            return;
        };
        let part = project(pm, pa, pb);
        // A point far from the middle hints at a jump.
        let even = (0.2..0.8).contains(&part) || length(pa, pb) < 1.0;
        let flat = even && length(pm, between(pa, pb, part)) <= 0.2;
        let s = self.screen;
        let beyond = |v: fn((f64, f64)) -> f64, size: f64| {
            let all = [v(pa), v(pm), v(pb)];
            all.iter().all(|v| *v < -size) || all.iter().all(|v| *v > 2.0 * size)
        };
        if !flat && more && !beyond(|p| p.0, s.width) && !beyond(|p| p.1, s.height) {
            self.connect(a, m, splits + 1);
            self.connect(m, b, splits + 1);
            return;
        }
        if !flat && splits >= PATH_SPLITS && self.jumps(a, b) {
            self.lift();
        }
        self.push(pb);
    }

    /// Zooms in on the longest half: over a jump, the distance stays.
    fn jumps(&self, mut a: Step, mut b: Step) -> bool {
        let far = |a: Step, b: Step| a.1.zip(b.1).map_or(f64::INFINITY, |(a, b)| length(a, b));
        let first = far(a, b);
        for _ in 0..40 {
            let t = a.0 + (b.0 - a.0) / 2.0;
            let m = (t, self.at(t));
            if far(a, m) > far(m, b) { b = m } else { a = m }
        }
        first > 2.0 && far(a, b) > 0.25 * first
    }
}

// --- Equations and inequalities ---

#[derive(Debug, Clone)]
enum Condition {
    /// True where the function is positive, or zero if not strict.
    Positive(Function2, bool),
    Both(Box<Condition>, Box<Condition>),
    Either(Box<Condition>, Box<Condition>),
}

impl Condition {
    /// Positive inside, negative outside; and whether the edge that decides
    /// is a strict one.
    fn value(&self, x: f64, y: f64) -> (f64, bool) {
        match self {
            Self::Positive(f, strict) => {
                let v = f.value(x, y);
                (if v.is_nan() { f64::NEG_INFINITY } else { v }, *strict)
            }
            Self::Both(a, b) => {
                let (a, b) = (a.value(x, y), b.value(x, y));
                if a.0 <= b.0 { a } else { b }
            }
            Self::Either(a, b) => {
                let (a, b) = (a.value(x, y), b.value(x, y));
                if a.0 >= b.0 { a } else { b }
            }
        }
    }

    fn holds(&self, x: f64, y: f64) -> bool {
        match self {
            Self::Positive(f, true) => f.value(x, y) > 0.0,
            Self::Positive(f, false) => f.value(x, y) >= 0.0,
            Self::Both(a, b) => a.holds(x, y) && b.holds(x, y),
            Self::Either(a, b) => a.holds(x, y) || b.holds(x, y),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Relation {
    /// Zero on the curve.
    Equation(Function2),
    Inequality(Region),
}

#[derive(Debug, Clone)]
pub struct Region(Condition);

/// Drawn parts of a relation, in pixels.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    /// Polylines with NaN pairs in between.
    pub solid: Vec<f32>,
    pub dashed: Vec<f32>,
    /// Left and right end and the middle's height of stripes, [`STRIPE`] high.
    pub stripes: Vec<f32>,
}

pub const STRIPE: usize = 4;

/// A place where the grid's line crosses the curve.
#[derive(Clone, Copy)]
struct Crossing {
    at: (f64, f64),
    strict: bool,
    /// Not a pole or a jump.
    real: bool,
}

/// A side of a small cell: its first corner, and whether it goes down.
type Side = (i32, i32, bool);

struct Tracer<'a> {
    relation: &'a Relation,
    screen: Screen,
    cell: f64,
    values: HashMap<(i32, i32), f64>,
    crossings: HashMap<Side, Option<Crossing>>,
}

/// Small cells along the side of a large one.
const FINE: i32 = 2;

impl Relation {
    pub fn compile(text: &str, d: &Definitions) -> Result<Self, CompileError> {
        let ast = parse(text).map_err(|e| CompileError::Other(e.0))?;
        if !names(text).iter().any(|n| n == "x" || n == "y") {
            return Err(CompileError::Other("an equation needs x or y".into()));
        }
        let minus = |a: &Ast, b: &Ast| {
            compile_ast2(&Ast::Bin(Op::Sub, Box::new(a.clone()), Box::new(b.clone())), d)
        };
        if let Ast::Bin(Op::Eq, a, b) = &ast {
            return minus(a, b).map(Self::Equation);
        }
        type Compiled = Result<Condition, CompileError>;
        fn build(ast: &Ast, minus: &impl Fn(&Ast, &Ast) -> Result<Function2, CompileError>) -> Compiled {
            Ok(match ast {
                Ast::Bin(Op::Lt, a, b) => Condition::Positive(minus(b, a)?, true),
                Ast::Bin(Op::Le, a, b) => Condition::Positive(minus(b, a)?, false),
                Ast::Bin(Op::Gt, a, b) => Condition::Positive(minus(a, b)?, true),
                Ast::Bin(Op::Ge, a, b) => Condition::Positive(minus(a, b)?, false),
                Ast::Bin(Op::And, a, b) => Condition::Both(build(a, minus)?.into(), build(b, minus)?.into()),
                Ast::Bin(Op::Or, a, b) => Condition::Either(build(a, minus)?.into(), build(b, minus)?.into()),
                _ => return Err(CompileError::Other("combine inequalities with < ≤ > ≥, and, or".into())),
            })
        }
        build(&ast, &minus).map(|c| Self::Inequality(Region(c)))
    }

    fn value(&self, x: f64, y: f64) -> (f64, bool) {
        match self {
            Self::Equation(f) => (f.value(x, y), false),
            Self::Inequality(r) => r.0.value(x, y),
        }
    }

    pub fn draw(&self, view: View, width: f64, height: f64) -> Drawing {
        let Some(screen) = Screen::new(view, width, height) else { return Drawing::default() };
        let mut drawing = Drawing::default();
        for line in Tracer::new(self, screen).lines() {
            let mut previous: Option<bool> = None;
            for pair in line.windows(2) {
                let strict = pair[0].strict && pair[1].strict;
                let out = if strict { &mut drawing.dashed } else { &mut drawing.solid };
                if previous != Some(strict) {
                    if !out.is_empty() {
                        out.extend([f32::NAN, f32::NAN]);
                    }
                    out.extend([pair[0].at.0 as f32, pair[0].at.1 as f32]);
                    previous = Some(strict);
                }
                out.extend([pair[1].at.0 as f32, pair[1].at.1 as f32]);
            }
        }
        if let Self::Inequality(region) = self {
            drawing.stripes = region.stripes(screen);
        }
        drawing
    }

    pub fn nearest(&self, view: View, width: f64, height: f64, x: f64, y: f64) -> Option<Near> {
        let screen = Screen::new(view, width, height)?;
        let target = (screen.px(x), screen.py(y));
        let mut best: Option<(f64, (f64, f64))> = None;
        for line in Tracer::new(self, screen).lines() {
            for pair in line.windows(2) {
                let p = between(pair[0].at, pair[1].at, project(target, pair[0].at, pair[1].at));
                let d = length(p, target);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, p));
                }
            }
        }
        best.map(|(distance, p)| Near { x: screen.x(p.0), y: screen.y(p.1), t: None, distance })
    }
}

impl Region {
    fn stripes(&self, s: Screen) -> Vec<f32> {
        let mut out = Vec::new();
        let n = (s.width / 10.0).ceil().max(20.0) as usize;
        let mut top = 0.0;
        while top < s.height {
            let middle = top + STRIPE as f64 / 2.0;
            let y = s.y(middle);
            let inside = |px: f64| self.0.holds(s.x(px), y);
            let mut start = inside(0.0).then_some(0.0);
            let mut left = 0.0;
            for i in 1..=n {
                let right = s.width * i as f64 / n as f64;
                let now = inside(right);
                if now != start.is_some() {
                    let (mut a, mut b) = (left, right);
                    while b - a > 0.1 {
                        let m = (a + b) / 2.0;
                        if inside(m) == now { b = m } else { a = m }
                    }
                    match start.take() {
                        None => start = Some(b),
                        Some(from) => out.extend([from as f32, a as f32, middle as f32]),
                    }
                }
                left = right;
            }
            if let Some(from) = start {
                out.extend([from as f32, s.width as f32, middle as f32]);
            }
            top += STRIPE as f64;
        }
        out
    }
}

impl<'a> Tracer<'a> {
    fn new(relation: &'a Relation, screen: Screen) -> Self {
        let cell = (screen.width / 100.0).clamp(4.0, 14.0) / FINE as f64;
        Self { relation, screen, cell, values: HashMap::new(), crossings: HashMap::new() }
    }

    /// Off the pixels' own raster, so that lines such as `x=3` don't run
    /// exactly through the corners.
    fn place(&self, i: i32, j: i32) -> (f64, f64) {
        ((i as f64 - 0.618_034) * self.cell, (j as f64 - 0.414_214) * self.cell)
    }

    fn function(&self, p: (f64, f64)) -> (f64, bool) {
        self.relation.value(self.screen.x(p.0), self.screen.y(p.1))
    }

    fn value(&mut self, i: i32, j: i32) -> f64 {
        if let Some(v) = self.values.get(&(i, j)) {
            return *v;
        }
        let v = self.function(self.place(i, j)).0;
        self.values.insert((i, j), v);
        v
    }

    fn crossing(&mut self, side: Side) -> Option<Crossing> {
        if let Some(known) = self.crossings.get(&side) {
            return *known;
        }
        let (i, j, down) = side;
        let end = if down { (i, j + 1) } else { (i + 1, j) };
        let (va, vb) = (self.value(i, j), self.value(end.0, end.1));
        let found = differ(va, vb).then(|| {
            let (mut a, mut b) = ((self.place(i, j), va), (self.place(end.0, end.1), vb));
            let mut strict = false;
            for _ in 0..12 {
                let m = between(a.0, b.0, 0.5);
                let (v, s) = self.function(m);
                strict = s;
                if v.is_nan() {
                    return Crossing { at: m, strict, real: false };
                }
                if differ(a.1, v) { b = (m, v) } else { a = (m, v) }
            }
            // `!(<)` also catches infinities.
            let real = (b.1 - a.1).abs() < 0.25 * (vb - va).abs() || !(vb - va).is_finite() && (b.1 - a.1).is_finite();
            Crossing { at: between(a.0, b.0, 0.5), strict, real }
        });
        self.crossings.insert(side, found);
        found
    }

    /// The curve, as lines from side to side.
    fn lines(mut self) -> Vec<Vec<Crossing>> {
        let size = self.cell * FINE as f64;
        let columns = (self.screen.width / size).ceil() as i32 + 2;
        let rows = (self.screen.height / size).ceil() as i32 + 2;
        let mut queue = VecDeque::new();
        for j in 0..rows {
            for i in 0..columns {
                let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| self.value(i * FINE, j * FINE));
                let undefined = corners.iter().filter(|v| v.is_nan()).count();
                let change = corners.iter().any(|a| corners.iter().any(|b| differ(*a, *b)));
                if change || (1..4).contains(&undefined) {
                    queue.push_back((i, j));
                }
            }
        }
        let mut seen: HashSet<(i32, i32)> = queue.iter().copied().collect();
        let mut links: HashMap<Side, Vec<Side>> = HashMap::new();
        while let Some((column, row)) = queue.pop_front() {
            for fj in 0..FINE {
                for fi in 0..FINE {
                    let (i, j) = (column * FINE + fi, row * FINE + fj);
                    // Top, right, bottom, left.
                    let sides = [(i, j, false), (i + 1, j, true), (i, j + 1, false), (i, j, true)];
                    let crossed: Vec<usize> = (0..4).filter(|k| self.crossing(sides[*k]).is_some()).collect();
                    let mut join = |a: usize, b: usize| {
                        links.entry(sides[a]).or_default().push(sides[b]);
                        links.entry(sides[b]).or_default().push(sides[a]);
                    };
                    match crossed[..] {
                        [a, b] => join(a, b),
                        [_, _, _, _] => {
                            let (x, y) = self.place(i, j);
                            let middle = self.function((x + self.cell / 2.0, y + self.cell / 2.0)).0;
                            // Whether the middle belongs to the first corner.
                            if differ(self.value(i, j), middle) {
                                join(0, 3);
                                join(1, 2);
                            } else {
                                join(0, 1);
                                join(2, 3);
                            }
                        }
                        _ => {}
                    }
                    // Follow the curve where the large cells missed it.
                    for k in crossed {
                        let next = match k {
                            0 if fj == 0 => (column, row - 1),
                            1 if fi == FINE - 1 => (column + 1, row),
                            2 if fj == FINE - 1 => (column, row + 1),
                            3 if fi == 0 => (column - 1, row),
                            _ => continue,
                        };
                        let inside = (0..columns).contains(&next.0) && (0..rows).contains(&next.1);
                        if inside && seen.insert(next) {
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        self.chain(links)
    }

    fn chain(&self, mut links: HashMap<Side, Vec<Side>>) -> Vec<Vec<Crossing>> {
        // Sorted, so that the same curve always gives the same lines.
        let mut starts: Vec<Side> = links.keys().copied().collect();
        starts.sort_unstable_by_key(|s| (links[s].len() != 1, *s));
        let mut lines = Vec::new();
        for start in starts {
            while let Some(first) = links.get_mut(&start).and_then(Vec::pop) {
                let mut line = vec![start];
                let (mut from, mut at) = (start, first);
                loop {
                    line.push(at);
                    let Some(next) = links.get_mut(&at) else { break };
                    if let Some(k) = next.iter().position(|s| *s == from) {
                        next.swap_remove(k);
                    }
                    let Some(to) = next.pop() else { break };
                    (from, at) = (at, to);
                }
                let points: Vec<Crossing> = line.iter().filter_map(|s| self.crossings[s]).collect();
                lines.extend(points.split(|c| !c.real).filter(|l| l.len() > 1).map(<[_]>::to_vec));
            }
        }
        lines
    }
}

/// Whether one is positive and the other isn't.
fn differ(a: f64, b: f64) -> bool {
    !a.is_nan() && !b.is_nan() && (a > 0.0) != (b > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: View = View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 };
    const W: f64 = 1000.0;

    fn plane(raw: &[f32]) -> Vec<Vec<(f64, f64)>> {
        let mut all = vec![Vec::new()];
        for p in raw.chunks(2) {
            if p[0].is_nan() {
                all.push(Vec::new());
            } else {
                all.last_mut().unwrap().push((p[0] as f64 / 50.0 - 10.0, 10.0 - p[1] as f64 / 50.0));
            }
        }
        all.retain(|p| !p.is_empty());
        all
    }

    fn path(kind: Kind, text: &str, to: f64) -> Path {
        Path::compile(kind, text, &Definitions::new(), 0.0, to).unwrap()
    }

    fn relation(text: &str) -> Drawing {
        Relation::compile(text, &Definitions::new()).unwrap().draw(V, W, W)
    }

    const TURN: f64 = std::f64::consts::TAU;

    #[test]
    fn kinds() {
        for (text, kind, tidy) in [
            ("x^2", Kind::Function, "x^2"),
            ("y = x^2", Kind::Function, "x^2"),
            ("y=x*y", Kind::Equation, "y=x*y"),
            ("r = 2*cos(3*t)", Kind::Polar, "r=2*cos(3*t)"),
            ("cos(t), sin(t)", Kind::Parametric, "(cos(t),sin(t))"),
            ("(cos(t),max(t,1))", Kind::Parametric, "(cos(t),max(t,1))"),
            ("[x=t, y=t^2]", Kind::Parametric, "(t,t^2)"),
            ("(x+1)*(x-1)", Kind::Function, "(x+1)*(x-1)"),
            ("max(x,2)", Kind::Function, "max(x,2)"),
            ("x^2+y^2=9", Kind::Equation, "x^2+y^2=9"),
            ("y<x and y>0", Kind::Equation, "y<x and y>0"),
            ("y>=x^2", Kind::Equation, "y>=x^2"),
            ("x=3", Kind::Equation, "x=3"),
            ("when(x>0,1,2)", Kind::Function, "when(x>0,1,2)"),
        ] {
            assert_eq!(classify(text), Ok((kind, tidy.to_string())), "{text}");
        }
        assert!(classify("t,t,t").is_err());
        assert!(classify("t,").is_err());
    }

    #[test]
    fn calculus() {
        assert_eq!(for_cas(Kind::Equation, "diff(x^2,x) <= y").unwrap(), "[diff(x^2,x),y]");
        assert_eq!(from_cas(Kind::Equation, "diff(x^2,x) <= y", "[2*x,y]").unwrap(), "(2*x) <= (y)");
        assert_eq!(from_cas(Kind::Parametric, "(diff(t^2,t),t)", "[2*t,t]").unwrap(), "(2*t,t)");
        assert!(for_cas(Kind::Equation, "diff(x^2,x)<y and x>0").is_err());
    }

    #[test]
    fn circles() {
        for raw in [
            path(Kind::Parametric, "(3*cos(t),3*sin(t))", TURN).sample(V, W, W),
            path(Kind::Polar, "r=3", TURN).sample(V, W, W),
            relation("x^2+y^2=9").solid,
        ] {
            let pieces = plane(&raw);
            assert_eq!(pieces.len(), 1);
            let p = &pieces[0];
            assert!(p.iter().all(|(x, y)| (x.hypot(*y) - 3.0).abs() < 0.005), "on the circle");
            let around: f64 = p.windows(2).map(|w| length(w[0], w[1])).sum();
            assert!((around - 3.0 * TURN).abs() < 0.02, "{around}");
        }
    }

    #[test]
    fn breaks() {
        // tan has poles, floor has jumps, sqrt ends.
        let poles = plane(&path(Kind::Parametric, "(t,tan(t))", 6.0).sample(V, W, W));
        assert_eq!(poles.len(), 3);
        let steps = plane(&path(Kind::Parametric, "(t,floor(t))", 4.5).sample(V, W, W));
        assert_eq!(steps.len(), 5, "{steps:?}");
        let half = plane(&path(Kind::Parametric, "(sqrt(3-t),t)", 9.0).sample(V, W, W));
        assert!((half[0].last().unwrap().1 - 3.0).abs() < 0.001);
        let implicit = plane(&relation("y=tan(x)+0*y").solid);
        assert_eq!(implicit.len(), 7, "no lines at the poles");
        assert_eq!(plane(&relation("x*y=1").solid).len(), 2);
    }

    #[test]
    fn crossing_and_small() {
        let cross = relation("x^2=y^2").solid;
        let total: f64 = plane(&cross).iter().flat_map(|p| p.windows(2).map(|w| length(w[0], w[1])).collect::<Vec<_>>()).sum();
        assert!((total - 40.0 * 2f64.sqrt()).abs() < 1.0, "{total}");
        assert!(!relation("(x-1.234)^2+(y-5.678)^2=0.04").solid.is_empty());
        assert_eq!(plane(&relation("x=3").solid).len(), 1);
        assert!(plane(&relation("x=3").solid)[0].iter().all(|p| (p.0 - 3.0).abs() < 0.001));
    }

    fn area(d: &Drawing) -> f64 {
        d.stripes.chunks(3).map(|s| (s[1] - s[0]) as f64 * STRIPE as f64 / 2500.0).sum()
    }

    #[test]
    fn regions() {
        let disc = relation("x^2+y^2<9");
        assert!((area(&disc) - 9.0 * TURN / 2.0).abs() < 0.1, "{}", area(&disc));
        assert!(disc.solid.is_empty() && !disc.dashed.is_empty());
        let half = relation("x^2+y^2<9 and y>=0");
        assert!((area(&half) - 9.0 * TURN / 4.0).abs() < 0.1, "{}", area(&half));
        assert!(!half.solid.is_empty() && !half.dashed.is_empty(), "both kinds of edges");
        let straight = plane(&half.solid);
        assert!(straight.iter().flatten().all(|p| p.1.abs() < 0.05 && p.0.abs() < 3.01), "{straight:?}");
        assert!((area(&relation("x<0 or y<0")) - 300.0).abs() < 1.0);
        assert!((area(&relation("y<=sqrt(x)")) - (100.0 + 2.0 / 3.0 * 10f64.powf(1.5))).abs() < 0.5, "undefined is outside");
        // The region ends at the poles, without a line there.
        let tan = relation("y<tan(x)");
        assert!(plane(&tan.dashed).iter().flatten().all(|p| (p.1 - p.0.tan()).abs() < 0.2 * (1.0 + p.1 * p.1)));
    }

    #[test]
    fn nearest() {
        let spiral = path(Kind::Polar, "r=t", 3.0 * TURN);
        let near = spiral.nearest(V, W, W, 0.0, 7.9).unwrap();
        assert!((near.x.hypot(near.y) - near.t.unwrap()).abs() < 1e-9);
        assert!(near.distance < 5.0, "{near:?}");
        let r = Relation::compile("x^2+y^2=9", &Definitions::new()).unwrap();
        let near = r.nearest(V, W, W, 4.0, 4.0).unwrap();
        assert!((near.x - 3.0 / 2f64.sqrt()).abs() < 0.01 && (near.y - near.x).abs() < 0.01, "{near:?}");
        assert!(Relation::compile("x^2+y^2=-1", &Definitions::new()).unwrap().nearest(V, W, W, 0.0, 0.0).is_none());
    }

    #[test]
    fn fast_enough_to_drag() {
        for text in ["x^2+y^2<9 and y>sin(5*x)", "sin(x*y)=cos(x)", "x^3+y^3=6*x*y"] {
            let r = Relation::compile(text, &Definitions::new()).unwrap();
            let start = std::time::Instant::now();
            for _ in 0..10 {
                std::hint::black_box(r.draw(V, 1080.0, 1600.0));
            }
            println!("{text}: {:?}", start.elapsed() / 10);
        }
    }
}
