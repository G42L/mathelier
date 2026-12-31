//! Constructions: objects that depend on earlier ones and follow when a point
//! is dragged.

use crate::words::word;
use crate::document::format_number;
use crate::plot::View;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_OBJECTS: usize = 400;
/// Each of them calculates a part of the drawing hundreds of times.
const MAX_PATHS: usize = 12;
const MAX_SAMPLES: usize = 2_000;

type Id = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    fn plus(self, o: P, k: f64) -> P {
        P::new(self.x + k * o.x, self.y + k * o.y)
    }
    fn minus(self, o: P) -> P {
        self.plus(o, -1.0)
    }
    fn dot(self, o: P) -> f64 {
        self.x * o.x + self.y * o.y
    }
    fn cross(self, o: P) -> f64 {
        self.x * o.y - self.y * o.x
    }
    fn length(self) -> f64 {
        self.x.hypot(self.y)
    }
    fn scaled(self, k: f64) -> P {
        P::new(self.x * k, self.y * k)
    }
    fn turned(self) -> P {
        P::new(-self.y, self.x)
    }
}

/// What moves points to their images.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Map {
    Reflect { line: Id },
    /// Counter-clockwise, in degrees.
    Rotate { center: Id, angle: f64 },
    Translate { from: Id, to: Id },
    Scale { center: Id, factor: f64 },
}

impl Map {
    fn uses(&self) -> Vec<Id> {
        match self {
            Map::Reflect { line } => vec![*line],
            Map::Rotate { center, .. } | Map::Scale { center, .. } => vec![*center],
            Map::Translate { from, to } => vec![*from, *to],
        }
    }

    fn apply(&self, p: P, v: &Values) -> Option<P> {
        let point = |id: &Id| match v.get(id)? {
            Value::Point(p) => Some(*p),
            _ => None,
        };
        Some(match self {
            Map::Reflect { line } => {
                let Value::Straight { a, b, .. } = v.get(line)? else { return None };
                let u = b.minus(*a);
                let square = u.dot(u);
                if square == 0.0 {
                    return None;
                }
                let foot = a.plus(u, p.minus(*a).dot(u) / square);
                foot.plus(foot.minus(p), 1.0)
            }
            Map::Rotate { center, angle } => {
                let c = point(center)?;
                let d = p.minus(c);
                // Exact for quarter turns, so that squares are squares.
                let (sin, cos) = match angle.rem_euclid(360.0) {
                    0.0 => (0.0, 1.0),
                    90.0 => (1.0, 0.0),
                    180.0 => (0.0, -1.0),
                    270.0 => (-1.0, 0.0),
                    a => a.to_radians().sin_cos(),
                };
                c.plus(d.scaled(cos), 1.0).plus(d.turned(), sin)
            }
            Map::Translate { from, to } => p.plus(point(to)?.minus(point(from)?), 1.0),
            Map::Scale { center, factor } => {
                let c = point(center)?;
                c.plus(p.minus(c), *factor)
            }
        })
    }
}

/// How an object is constructed. It only refers to objects before it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Shape {
    Free { at: P },
    /// Slides along a line, segment or circle; `t` says where it is.
    On { path: Id, t: f64 },
    /// `second` chooses between the two crossings with a circle.
    Crossing { a: Id, b: Id, second: bool },
    Midpoint { a: Id, b: Id },
    Segment { a: Id, b: Id },
    Line { a: Id, b: Id },
    Perpendicular { point: Id, line: Id },
    Parallel { point: Id, line: Id },
    /// Perpendicular through the middle of two points.
    Bisector { a: Id, b: Id },
    Circle { center: Id, through: Id },
    Polygon { corners: Vec<Id> },
    Distance { a: Id, b: Id },
    /// Length, radius and area, or area and perimeter, depending on the object.
    Size { of: Id },
    /// At `b`, in degrees.
    Angle { a: Id, b: Id, c: Id },
    /// Of a point. Shapes with points are made from the images of these.
    Image { of: Id, by: Map },
    /// Of a line that has no points of its own, such as a perpendicular.
    ImageLine { of: Id, by: Map },
    /// Where `point` goes while `driver` slides along its path.
    Locus { point: Id, driver: Id },
}

impl Shape {
    fn uses(&self) -> Vec<Id> {
        match self {
            Shape::Free { .. } => vec![],
            Shape::On { path, .. } => vec![*path],
            Shape::Crossing { a, b, .. }
            | Shape::Midpoint { a, b }
            | Shape::Segment { a, b }
            | Shape::Line { a, b }
            | Shape::Bisector { a, b }
            | Shape::Distance { a, b } => vec![*a, *b],
            Shape::Perpendicular { point, line } | Shape::Parallel { point, line } => vec![*point, *line],
            Shape::Circle { center, through } => vec![*center, *through],
            Shape::Polygon { corners } => corners.clone(),
            Shape::Size { of } => vec![*of],
            Shape::Angle { a, b, c } => vec![*a, *b, *c],
            Shape::Image { of, by } | Shape::ImageLine { of, by } => [vec![*of], by.uses()].concat(),
            Shape::Locus { point, driver } => vec![*point, *driver],
        }
    }

    fn is_point(&self) -> bool {
        matches!(
            self,
            Shape::Free { .. } | Shape::On { .. } | Shape::Crossing { .. } | Shape::Midpoint { .. } | Shape::Image { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: Id,
    /// Points only.
    pub name: String,
    pub shape: Shape,
    /// How far a measurement's label was dragged, in screen units (dp).
    #[serde(default)]
    pub shift: P,
    /// Variables of the calculator that follow the numbers of a measurement,
    /// in their order. Empty text for a number without one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
}

/// A number of a measurement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quantity {
    pub what: String,
    pub value: String,
    /// The variable that follows it, if any.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Measured {
    pub id: Id,
    pub quantities: Vec<Quantity>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    next_id: Id,
    pub objects: Vec<Object>,
    pub view: View,
    /// Of the screen, in dp: labels keep their distance when zooming.
    #[serde(skip, default = "usual_width")]
    pub width: f64,
}

fn usual_width() -> f64 {
    400.0
}

impl Default for Geometry {
    fn default() -> Self {
        Self { next_id: 1, objects: Vec::new(), view: View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 }, width: usual_width() }
    }
}

/// What an object currently is.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Point(P),
    /// From `a` to `b`; endless if it isn't a segment.
    Straight { a: P, b: P, segment: bool },
    Circle { center: P, radius: f64 },
    Polygon(Vec<P>),
    /// A measurement and the centre of its label. An angle also has its three
    /// points.
    Text { text: String, at: P, angle: Option<[P; 3]> },
    /// Pieces of a curve, as points close to each other.
    Path(Vec<Vec<P>>),
}

type Values = BTreeMap<Id, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Move,
    Point,
    Segment,
    Line,
    Circle,
    Polygon,
    Midpoint,
    Perpendicular,
    Parallel,
    Bisector,
    Measure,
    Angle,
    Reflect,
    Rotate,
    Translate,
    Scale,
    Locus,
    Delete,
}

/// The number of a rotation or a scaling, to be changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Amount {
    pub id: Id,
    /// `angle` or `factor`.
    pub kind: &'static str,
    pub value: f64,
}

/// For drawing. Coordinates are those of the plane.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Drawn {
    pub id: Id,
    pub kind: &'static str,
    /// Description for screen readers, and the text of a measurement.
    pub text: String,
    pub name: String,
    pub points: Vec<P>,
    /// Of a path.
    pub pieces: Vec<Vec<P>>,
    /// Where the text of a measurement goes.
    pub label: Option<P>,
    pub radius: f64,
    /// Can be dragged.
    pub movable: bool,
    /// Chosen for the construction in progress.
    pub chosen: bool,
}

fn show(v: f64) -> String {
    format_number(v, 5)
}

fn polygon_size(p: &[P]) -> (f64, f64) {
    let next = |i: usize| p[(i + 1) % p.len()];
    let area: f64 = (0..p.len()).map(|i| p[i].minus(p[0]).cross(next(i).minus(p[0]))).sum();
    let around = (0..p.len()).map(|i| next(i).minus(p[i]).length()).sum();
    (area.abs() / 2.0, around)
}

fn center(p: &[P]) -> P {
    let n = p.len() as f64;
    p.iter().fold(P::new(0.0, 0.0), |sum, p| sum.plus(*p, 1.0 / n))
}

/// Whether a path turns noticeably on its way to `p` and `q`.
fn bends(pieces: &[Vec<P>], p: P, q: P) -> bool {
    let Some(before) = pieces.last().and_then(|piece| piece.iter().rev().find(|b| **b != p)) else { return false };
    let (u, w) = (p.minus(*before), q.minus(p));
    u.cross(w).abs().atan2(u.dot(w)) > 0.12
}

/// Angle at `b` in degrees, from 0 to 180.
fn angle(a: P, b: P, c: P) -> f64 {
    let (u, v) = (a.minus(b), c.minus(b));
    u.cross(v).abs().atan2(u.dot(v)).to_degrees()
}

/// Crossings in a stable order: along the line for a line and a circle, and
/// left before right of the line between the centres for two circles. So the
/// two points don't swap while something is dragged.
fn crossings(a: &Value, b: &Value) -> [Option<P>; 2] {
    let on = |v: &Value, t: f64| !matches!(v, Value::Straight { segment: true, .. }) || (-1e-9..=1.0 + 1e-9).contains(&t);
    match (a, b) {
        (Value::Straight { a: p, b: q, .. }, Value::Straight { a: r, b: s, .. }) => {
            let (u, v) = (q.minus(*p), s.minus(*r));
            let d = u.cross(v);
            if d.abs() <= 1e-12 * u.length() * v.length() {
                return [None, None];
            }
            let (t, w) = (r.minus(*p).cross(v) / d, r.minus(*p).cross(u) / d);
            [(on(a, t) && on(b, w)).then(|| p.plus(u, t)), None]
        }
        (Value::Straight { a: p, b: q, .. }, Value::Circle { center, radius }) => {
            let u = q.minus(*p);
            let length = u.length();
            if length == 0.0 {
                return [None, None];
            }
            let foot = center.minus(*p).dot(u) / (length * length);
            let distance = center.minus(p.plus(u, foot)).length();
            // Touching lines are common in constructions; allow for rounding.
            let left = radius * radius - distance * distance;
            if left < -1e-9 * radius * radius {
                return [None, None];
            }
            let half = left.max(0.0).sqrt() / length;
            [foot - half, foot + half].map(|t| on(a, t).then(|| p.plus(u, t)))
        }
        (Value::Circle { .. }, Value::Straight { .. }) => crossings(b, a),
        (Value::Circle { center: p, radius: r }, Value::Circle { center: q, radius: s }) => {
            let u = q.minus(*p);
            let d = u.length();
            if d <= 1e-12 * (r + s) {
                return [None, None];
            }
            let along = (d * d + r * r - s * s) / (2.0 * d);
            let left = r * r - along * along;
            if left < -1e-9 * r * r {
                return [None, None];
            }
            let foot = p.plus(u, along / d);
            let half = left.max(0.0).sqrt() / d;
            [half, -half].map(|k| Some(foot.plus(u.turned(), k)))
        }
        _ => [None, None],
    }
}

/// The nearest position on a path, as its parameter.
fn nearest(path: &Value, p: P) -> Option<f64> {
    match path {
        Value::Straight { a, b, segment } => {
            let u = b.minus(*a);
            let square = u.dot(u);
            if square == 0.0 {
                return Some(0.0);
            }
            let t = p.minus(*a).dot(u) / square;
            Some(if *segment { t.clamp(0.0, 1.0) } else { t })
        }
        Value::Circle { center, .. } => {
            let v = p.minus(*center);
            Some(v.y.atan2(v.x))
        }
        _ => None,
    }
}

fn along(path: &Value, t: f64) -> Option<P> {
    match path {
        Value::Straight { a, b, .. } => Some(a.plus(b.minus(*a), t)),
        Value::Circle { center, radius } => Some(center.plus(P::new(t.cos(), t.sin()), *radius)),
        _ => None,
    }
}

/// A finger's position and how far off it may be.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Touch {
    pub x: f64,
    pub y: f64,
    pub reach: f64,
    /// Distance between grid lines; points snap to their crossings.
    pub grid: f64,
}

impl Touch {
    fn at(&self) -> P {
        P::new(self.x, self.y)
    }

    fn snapped(&self, p: P) -> P {
        if !(self.grid > 0.0) {
            return p;
        }
        let near = P::new((p.x / self.grid).round() * self.grid, (p.y / self.grid).round() * self.grid);
        if near.minus(p).length() <= self.reach / 2.5 { near } else { p }
    }
}

impl Geometry {
    /// For files from elsewhere: every object may only use earlier ones.
    pub fn repair(&mut self) {
        if !self.view.is_valid() {
            self.view = Self::default().view;
        }
        self.objects.truncate(MAX_OBJECTS);
        let mut known = std::collections::BTreeSet::new();
        let mut paths = 0;
        self.objects.retain(|o| {
            paths += usize::from(matches!(o.shape, Shape::Locus { .. }));
            if paths > MAX_PATHS && matches!(o.shape, Shape::Locus { .. }) {
                return false;
            }
            let corners = !matches!(&o.shape, Shape::Polygon { corners } if corners.len() < 3);
            corners && o.id < u64::MAX / 2 && o.shape.uses().iter().all(|u| known.contains(u)) && known.insert(o.id)
        });
        let mut used = std::collections::BTreeSet::new();
        for o in &mut self.objects {
            o.links.truncate(2);
            for name in &mut o.links {
                if !name.is_empty() && !used.insert(name.clone()) {
                    name.clear();
                }
            }
        }
        self.next_id = self.next_id.max(known.last().map_or(1, |id| id + 1)).min(u64::MAX / 2 + 1);
    }

    /// The size of one dp in the plane.
    fn unit(&self) -> f64 {
        (self.view.xmax - self.view.xmin) / self.width
    }

    fn shape(&self, id: Id) -> Option<&Shape> {
        self.objects.iter().find(|o| o.id == id).map(|o| &o.shape)
    }

    fn values(&self) -> Values {
        let mut v = Values::new();
        for o in &self.objects {
            if let Some(mut value) = Self::value(o, &v) {
                if let Value::Text { at, angle, .. } = &mut value {
                    let unit = self.unit();
                    let away = match angle {
                        // Inside the angle, along the line that halves it.
                        Some([a, b, c]) => {
                            let arm = |p: &P| p.minus(*b).scaled(1.0 / p.minus(*b).length());
                            let both = arm(a).plus(arm(c), 1.0);
                            let half = if both.length() > 1e-6 { both } else { arm(a).turned() };
                            half.scaled(48.0 / half.length())
                        }
                        None => P::new(0.0, -18.0),
                    };
                    *at = at.plus(away, unit).plus(o.shift, unit);
                }
                v.insert(o.id, value);
            } else if let Shape::Locus { point, driver } = o.shape {
                if let Some(path) = self.locus(point, driver, &v) {
                    v.insert(o.id, Value::Path(path));
                }
            }
        }
        v
    }

    /// The objects that move along when `driver` does and that `point` needs,
    /// in their order. Nothing if the point stays.
    fn chain(&self, point: Id, driver: Id) -> Vec<&Object> {
        let mut needed = vec![point];
        let mut chain: Vec<&Object> = Vec::new();
        for o in self.objects.iter().rev() {
            if needed.contains(&o.id) && o.id != driver {
                needed.extend(o.shape.uses());
            }
        }
        let mut moving = vec![driver];
        for o in self.objects.iter().filter(|o| needed.contains(&o.id)) {
            if o.shape.uses().iter().any(|u| moving.contains(u)) {
                moving.push(o.id);
                chain.push(o);
            }
        }
        if chain.last().is_some_and(|o| o.id == point) { chain } else { Vec::new() }
    }

    fn locus(&self, point: Id, driver: Id, v: &Values) -> Option<Vec<Vec<P>>> {
        let Some(Shape::On { path, .. }) = self.shape(driver) else { return None };
        let path = v.get(path)?;
        let chain = self.chain(point, driver);
        if chain.is_empty() {
            return None;
        }
        let w = &self.view;
        let (width, middle) = (w.xmax - w.xmin, P::new((w.xmin + w.xmax) / 2.0, (w.ymin + w.ymax) / 2.0));
        // From -1 to 1, the driver goes along all of its path.
        let place: Box<dyn Fn(f64) -> f64> = match path {
            Value::Straight { segment: true, .. } => Box::new(|s| (s + 1.0) / 2.0),
            Value::Circle { .. } => Box::new(|s| s * std::f64::consts::PI),
            Value::Straight { a, b, .. } => {
                let start = nearest(path, middle)?;
                let scale = width / b.minus(*a).length();
                Box::new(move |s| start + scale * s / (1.0 - 0.9999 * s.abs()))
            }
            _ => return None,
        };
        let mut now = v.clone();
        let left = std::cell::Cell::new(MAX_SAMPLES);
        let mut at = |s: f64| -> Option<P> {
            left.set(left.get().saturating_sub(1));
            let p = along(path, place(s))?;
            now.insert(driver, Value::Point(p));
            for o in &chain {
                match Self::value(o, &now) {
                    Some(value) => now.insert(o.id, value),
                    None => now.remove(&o.id),
                };
            }
            match now.get(&point) {
                // Far outside, nobody sees it.
                Some(Value::Point(p)) if p.minus(middle).length() < 20.0 * width => Some(*p),
                _ => None,
            }
        };
        let mut pieces: Vec<Vec<P>> = vec![Vec::new()];
        let steps = 64;
        let mut from = (-1.0, at(-1.0));
        pieces[0].extend(from.1);
        for i in 1..=steps {
            let s = -1.0 + 2.0 * i as f64 / steps as f64;
            let to = (s, at(s));
            // The halves still to do, the first on top.
            let mut todo = vec![(from, to, 0)];
            while let Some((a, b, depth)) = todo.pop() {
                let s = (a.0 + b.0) / 2.0;
                let rough = match (a.1, b.1) {
                    (None, None) => depth < 1,
                    (Some(p), Some(q)) if depth < 9 => {
                        let long = q.minus(p).length();
                        // Between the two, or somewhere else?
                        depth < 1 && long > width / 200.0 || long > width / 40.0 || depth > 0 && bends(&pieces, p, q)
                    }
                    (Some(_), Some(_)) => false,
                    _ => depth < 12,
                };
                if rough && left.get() > 0 {
                    let m = (s, at(s));
                    todo.push((m, b, depth + 1));
                    todo.push((a, m, depth + 1));
                    continue;
                }
                match (a.1, b.1) {
                    (Some(p), Some(q)) if q.minus(p).length() < width / 10.0 => {
                        pieces.last_mut().expect("never empty").push(q);
                    }
                    (_, Some(q)) => pieces.push(vec![q]),
                    (_, None) => pieces.push(Vec::new()),
                }
            }
            from = to;
        }
        pieces.retain(|p| p.len() > 1);
        Some(pieces)
    }

    /// Nothing if it can't exist at the moment, such as the crossing of
    /// circles that are apart.
    fn value(o: &Object, v: &Values) -> Option<Value> {
        let shape = &o.shape;
        let point = |id: &Id| match v.get(id)? {
            Value::Point(p) => Some(*p),
            _ => None,
        };
        let direction = |id: &Id| match v.get(id)? {
            Value::Straight { a, b, .. } => Some(b.minus(*a)).filter(|d| d.length() > 0.0),
            _ => None,
        };
        // One line for each number, after the name of its variable.
        let text = || -> Option<String> {
            let sizes = Self::sizes(shape, v)?;
            let several = sizes.len() > 1;
            let unit = if matches!(shape, Shape::Angle { .. }) { "°" } else { "" };
            let lines = sizes.iter().enumerate().map(|(i, (what, size))| {
                let size = format!("{}{unit}", show(*size));
                match o.links.get(i).filter(|n| !n.is_empty()) {
                    Some(name) => format!("{name} = {size}"),
                    None if several => match *what {
                        "Radius" => tr!("r = {0}", size),
                        "Area" => tr!("area = {0}", size),
                        _ => tr!("perimeter = {0}", size),
                    },
                    None => size,
                }
            });
            Some(lines.collect::<Vec<_>>().join("\n"))
        };
        let endless = |a: P, d: P| Value::Straight { a, b: a.plus(d, 1.0), segment: false };
        Some(match shape {
            Shape::Free { at } => Value::Point(*at),
            Shape::On { path, t } => Value::Point(along(v.get(path)?, *t)?),
            Shape::Crossing { a, b, second } => {
                Value::Point(crossings(v.get(a)?, v.get(b)?)[usize::from(*second)]?)
            }
            Shape::Midpoint { a, b } => Value::Point(center(&[point(a)?, point(b)?])),
            Shape::Segment { a, b } => Value::Straight { a: point(a)?, b: point(b)?, segment: true },
            Shape::Line { a, b } => {
                let (a, b) = (point(a)?, point(b)?);
                (a != b).then_some(Value::Straight { a, b, segment: false })?
            }
            Shape::Perpendicular { point: p, line } => endless(point(p)?, direction(line)?.turned()),
            Shape::Parallel { point: p, line } => endless(point(p)?, direction(line)?),
            Shape::Bisector { a, b } => {
                let (a, b) = (point(a)?, point(b)?);
                (a != b).then(|| endless(center(&[a, b]), b.minus(a).turned()))?
            }
            Shape::Circle { center, through } => {
                let c = point(center)?;
                Value::Circle { center: c, radius: point(through)?.minus(c).length() }
            }
            Shape::Polygon { corners } => Value::Polygon(corners.iter().map(point).collect::<Option<_>>()?),
            Shape::Distance { a, b } => {
                let (a, b) = (point(a)?, point(b)?);
                Value::Text { text: text()?, at: center(&[a, b]), angle: None }
            }
            Shape::Size { of } => match v.get(of)? {
                Value::Straight { a, b, segment: true } => {
                    Value::Text { text: text()?, at: center(&[*a, *b]), angle: None }
                }
                Value::Circle { center, radius } => Value::Text {
                    text: text()?,
                    at: center.plus(P::new(0.0, -0.5), *radius),
                    angle: None,
                },
                Value::Polygon(p) => Value::Text { text: text()?, at: center(p), angle: None },
                _ => return None,
            },
            Shape::Angle { a, b, c } => {
                let (a, b, c) = (point(a)?, point(b)?, point(c)?);
                if a == b || b == c {
                    return None;
                }
                Value::Text { text: text()?, at: b, angle: Some([a, b, c]) }
            }
            Shape::Image { of, by } => Value::Point(by.apply(point(of)?, v)?),
            Shape::ImageLine { of, by } => {
                let Value::Straight { a, b, segment } = v.get(of)? else { return None };
                Value::Straight { a: by.apply(*a, v)?, b: by.apply(*b, v)?, segment: *segment }
            }
            // Needs more than the values; see `values`.
            Shape::Locus { .. } => return None,
        })
    }

    /// The numbers of a measurement and what they are.
    fn sizes(shape: &Shape, v: &Values) -> Option<Vec<(&'static str, f64)>> {
        let point = |id: &Id| match v.get(id)? {
            Value::Point(p) => Some(*p),
            _ => None,
        };
        Some(match shape {
            Shape::Distance { a, b } => vec![(word("Length"), point(b)?.minus(point(a)?).length())],
            Shape::Size { of } => match v.get(of)? {
                Value::Straight { a, b, segment: true } => vec![(word("Length"), b.minus(*a).length())],
                Value::Circle { radius, .. } => {
                    vec![(word("Radius"), *radius), (word("Area"), std::f64::consts::PI * radius * radius)]
                }
                Value::Polygon(p) => {
                    let (area, around) = polygon_size(p);
                    vec![(word("Area"), area), (word("Perimeter"), around)]
                }
                _ => return None,
            },
            Shape::Angle { a, b, c } => vec![(word("Angle"), angle(point(a)?, point(b)?, point(c)?))],
            _ => return None,
        })
    }

    /// The measurement at a position.
    pub fn measured(&self, touch: &Touch) -> Option<Measured> {
        let v = self.values();
        let id = self.find(&v, touch, |v| matches!(v, Value::Text { .. }))?;
        let o = self.objects.iter().find(|o| o.id == id)?;
        let sizes = Self::sizes(&o.shape, &v)?;
        let unit = if matches!(o.shape, Shape::Angle { .. }) { "°" } else { "" };
        let quantities = sizes.into_iter().enumerate().map(|(i, (what, size))| Quantity {
            what: tr!(what),
            value: format!("{}{unit}", show(size)),
            name: o.links.get(i).cloned().unwrap_or_default(),
        });
        Some(Measured { id, quantities: quantities.collect() })
    }

    /// The variables that follow measurements, with their current numbers.
    pub fn linked(&self) -> Vec<(String, f64)> {
        if self.objects.iter().all(|o| o.links.is_empty()) {
            return Vec::new();
        }
        let v = self.values();
        self.objects
            .iter()
            .filter(|o| !o.links.is_empty())
            .filter_map(|o| Some((o, Self::sizes(&o.shape, &v)?)))
            .flat_map(|(o, sizes)| o.links.iter().cloned().zip(sizes.into_iter().map(|(_, size)| size)))
            .filter(|(name, size)| !name.is_empty() && size.is_finite())
            .collect()
    }

    /// `name` no longer follows a measurement.
    pub fn unlink(&mut self, name: &str) {
        for o in &mut self.objects {
            for link in o.links.iter_mut().filter(|l| *l == name) {
                link.clear();
            }
            if o.links.iter().all(String::is_empty) {
                o.links.clear();
            }
        }
    }

    fn add(&mut self, shape: Shape) -> Result<Id, String> {
        if let Some(o) = self.objects.iter().find(|o| o.shape == shape) {
            return Ok(o.id);
        }
        if self.objects.len() >= MAX_OBJECTS {
            return Err(tr!("At most {0} objects", MAX_OBJECTS));
        }
        let name = match &shape {
            Shape::Image { of, .. } => self.image_name(*of),
            shape if shape.is_point() => self.free_name(),
            _ => String::new(),
        };
        let id = self.next_id;
        self.next_id += 1;
        self.objects.push(Object { id, name, shape, shift: P::default(), links: Vec::new() });
        Ok(id)
    }

    /// A′ for the image of A, or A″ if that exists.
    fn image_name(&self, of: Id) -> String {
        let first = self.objects.iter().find(|o| o.id == of).map_or("", |o| &o.name);
        ["′", "″", "‴"]
            .iter()
            .map(|primes| format!("{first}{primes}"))
            .find(|name| !first.is_empty() && first.len() < 12 && self.objects.iter().all(|o| o.name != *name))
            .unwrap_or_else(|| self.free_name())
    }

    /// The image of an object, with the points that it is made of.
    fn image(&mut self, id: Id, by: Map) -> Result<Id, String> {
        let stays = match (by, self.shape(id)) {
            (Map::Reflect { line }, Some(Shape::On { path, .. })) => *path == line,
            (Map::Reflect { line }, _) => {
                id == line || matches!(self.shape(line), Some(Shape::Segment { a, b } | Shape::Line { a, b }) if *a == id || *b == id)
            }
            (Map::Rotate { center, .. } | Map::Scale { center, .. }, _) => id == center,
            _ => false,
        };
        if stays {
            return Ok(id);
        }
        let shape = match self.shape(id).cloned().ok_or("no such object")? {
            shape if shape.is_point() => Shape::Image { of: id, by },
            Shape::Segment { a, b } => Shape::Segment { a: self.image(a, by)?, b: self.image(b, by)? },
            Shape::Line { a, b } => Shape::Line { a: self.image(a, by)?, b: self.image(b, by)? },
            Shape::Circle { center, through } => {
                Shape::Circle { center: self.image(center, by)?, through: self.image(through, by)? }
            }
            Shape::Polygon { corners } => {
                Shape::Polygon { corners: corners.into_iter().map(|c| self.image(c, by)).collect::<Result<_, _>>()? }
            }
            Shape::Perpendicular { .. } | Shape::Parallel { .. } | Shape::Bisector { .. } | Shape::ImageLine { .. } => {
                Shape::ImageLine { of: id, by }
            }
            _ => return Err(tr!("Tap a point, a line, a circle or a polygon")),
        };
        self.add(shape)
    }

    /// The map that an object is an image by, if it has one.
    fn map_of(&self, id: Id) -> Option<Map> {
        match self.shape(id)? {
            Shape::Image { by, .. } | Shape::ImageLine { by, .. } => Some(*by),
            shape @ (Shape::Segment { .. } | Shape::Line { .. } | Shape::Circle { .. } | Shape::Polygon { .. }) => {
                let maps: Vec<Option<Map>> = shape
                    .uses()
                    .into_iter()
                    .map(|p| match self.shape(p) {
                        Some(Shape::Image { by, .. }) => Some(*by),
                        _ => None,
                    })
                    .collect();
                // The centre may be a corner that stays.
                let by = maps.iter().flatten().next().copied()?;
                let stays = |id: Id| matches!(by, Map::Rotate { center, .. } | Map::Scale { center, .. } if center == id);
                let same = shape.uses().iter().zip(&maps).all(|(id, m)| *m == Some(by) || stays(*id));
                same.then_some(by)
            }
            _ => None,
        }
    }

    pub fn amount_of(&self, id: Id) -> Option<Amount> {
        match self.map_of(id)? {
            Map::Rotate { angle, .. } => Some(Amount { id, kind: "angle", value: angle }),
            Map::Scale { factor, .. } => Some(Amount { id, kind: "factor", value: factor }),
            _ => None,
        }
    }

    /// The angle or factor of the image at a position.
    pub fn amount(&self, touch: &Touch) -> Option<Amount> {
        self.amount_of(self.find(&self.values(), touch, |_| true)?)
    }

    /// A to Z, then A1 to Z1, and so on.
    fn free_name(&self) -> String {
        (0..)
            .map(|n: usize| {
                let letter = (b'A' + (n % 26) as u8) as char;
                if n < 26 { letter.to_string() } else { format!("{letter}{}", n / 26) }
            })
            .find(|name| self.objects.iter().all(|o| o.name != *name))
            .expect("endless names")
    }

    fn distance(&self, value: &Value, p: P) -> f64 {
        match value {
            Value::Point(q) => q.minus(p).length(),
            Value::Straight { .. } => {
                nearest(value, p).and_then(|t| along(value, t)).map_or(f64::INFINITY, |q| q.minus(p).length())
            }
            Value::Circle { center, radius } => (center.minus(p).length() - radius).abs(),
            Value::Polygon(c) => {
                // Inside counts as touching.
                let inside = (0..c.len()).fold(false, |inside, i| {
                    let (a, b) = (c[i], c[(i + 1) % c.len()]);
                    let crosses = (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
                    inside != crosses
                });
                if inside { 0.0 } else { f64::INFINITY }
            }
            Value::Text { at, text, .. } => {
                // To the label's box, going by a usual letter's size.
                let letters = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
                let half = P::new(4.0 * letters, 10.0 * text.lines().count() as f64).scaled(self.unit());
                let d = p.minus(*at);
                P::new((d.x.abs() - half.x).max(0.0), (d.y.abs() - half.y).max(0.0)).length()
            }
            Value::Path(pieces) => pieces
                .iter()
                .flat_map(|piece| piece.windows(2))
                .map(|ends| {
                    let side = Value::Straight { a: ends[0], b: ends[1], segment: true };
                    self.distance(&side, p)
                })
                .fold(f64::INFINITY, f64::min),
        }
    }

    /// The object at a position: points first, then lines, then areas.
    fn find(&self, v: &Values, touch: &Touch, accept: impl Fn(&Value) -> bool) -> Option<Id> {
        let rank = |value: &Value| match value {
            Value::Point(_) => 0,
            Value::Text { .. } => 1,
            Value::Straight { .. } | Value::Circle { .. } | Value::Path(_) => 2,
            Value::Polygon(_) => 3,
        };
        self.objects
            .iter()
            .filter_map(|o| v.get(&o.id).map(|value| (o.id, value)))
            .filter(|(_, value)| accept(value))
            .map(|(id, value)| (rank(value), self.distance(value, touch.at()), id))
            .filter(|(_, d, _)| *d <= touch.reach)
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, _, id)| id)
    }

    /// The point at a position, making one if needed: at a crossing, on a line
    /// or circle, or on its own.
    fn point_at(&mut self, touch: &Touch) -> Result<Id, String> {
        let v = self.values();
        if let Some(id) = self.find(&v, touch, |v| matches!(v, Value::Point(_))) {
            return Ok(id);
        }
        let p = touch.at();
        let mut paths: Vec<(f64, Id)> = self
            .objects
            .iter()
            .filter_map(|o| match v.get(&o.id)? {
                value @ (Value::Straight { .. } | Value::Circle { .. }) => Some((self.distance(value, p), o.id)),
                _ => None,
            })
            .filter(|(d, _)| *d <= touch.reach)
            .collect();
        paths.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f64, Shape)> = None;
        for (i, (_, a)) in paths.iter().enumerate() {
            for (_, b) in &paths[i + 1..] {
                let (a, b) = (*a.min(b), *a.max(b));
                for (n, q) in crossings(&v[&a], &v[&b]).into_iter().enumerate() {
                    let Some(d) = q.map(|q| q.minus(p).length()).filter(|d| *d <= touch.reach) else { continue };
                    if best.as_ref().is_none_or(|best| d < best.0) {
                        best = Some((d, Shape::Crossing { a, b, second: n == 1 }));
                    }
                }
            }
        }
        if let Some((_, shape)) = best {
            return self.add(shape);
        }
        if let Some((_, path)) = paths.first() {
            let t = nearest(&v[path], p).expect("a path");
            return self.add(Shape::On { path: *path, t });
        }
        self.add(Shape::Free { at: touch.snapped(p) })
    }

    /// Removes an object and everything built on it.
    fn delete(&mut self, id: Id) {
        let mut gone = vec![id];
        // Objects only use earlier ones, so one pass finds them all.
        for o in &self.objects {
            if o.shape.uses().iter().any(|u| gone.contains(u)) {
                gone.push(o.id);
            }
        }
        self.objects.retain(|o| !gone.contains(&o.id));
    }

    /// Free or sliding points that move when `id` is dragged.
    fn handles(&self, id: Id) -> Vec<Id> {
        let Some(shape) = self.shape(id) else { return vec![] };
        match shape {
            Shape::Free { .. } | Shape::On { .. } => vec![id],
            Shape::Segment { .. } | Shape::Line { .. } | Shape::Circle { .. } | Shape::Polygon { .. } => {
                let points = shape.uses();
                let free = |p: &Id| matches!(self.shape(*p), Some(Shape::Free { .. }));
                if points.iter().all(free) { points } else { vec![] }
            }
            Shape::Distance { .. } | Shape::Size { .. } | Shape::Angle { .. } => vec![id],
            _ => vec![],
        }
    }

    fn text(&self, o: &Object, value: &Value) -> String {
        let name = |id: &Id| self.objects.iter().find(|o| o.id == *id).map_or("", |o| &o.name);
        match (&o.shape, value) {
            (_, Value::Text { text, .. }) => text.clone(),
            (_, Value::Point(p)) => tr!("Point {0} at {1}, {2}", o.name, show(p.x), show(p.y)),
            (Shape::Segment { a, b }, _) => tr!("Segment {0}{1}", name(a), name(b)),
            (Shape::Line { a, b }, _) => tr!("Line {0}{1}", name(a), name(b)),
            (Shape::Perpendicular { point, .. }, _) => tr!("Perpendicular through {0}", name(point)),
            (Shape::Parallel { point, .. }, _) => tr!("Parallel through {0}", name(point)),
            (Shape::Bisector { a, b }, _) => tr!("Perpendicular bisector of {0}{1}", name(a), name(b)),
            (Shape::Circle { center, through }, _) => {
                tr!("Circle around {0} through {1}", name(center), name(through))
            }
            (Shape::Polygon { corners }, _) => {
                tr!("Polygon {0}", corners.iter().map(name).collect::<String>())
            }
            (Shape::ImageLine { .. }, _) => tr!("Image of a line"),
            (Shape::Locus { point, driver }, _) => tr!("Path of {0} while {1} moves", name(point), name(driver)),
            _ => String::new(),
        }
    }

    /// A copy for the notes, with what is drawn in the middle, and its height
    /// for a width of 1. Its numbers belong to no variables.
    pub(crate) fn copy(&self) -> Result<(Self, f64), String> {
        if self.objects.is_empty() {
            return Err(tr!("There is nothing to add yet: draw it in Geometry first"));
        }
        let mut copy = self.clone();
        copy.objects.iter_mut().for_each(|o| o.links.clear());
        copy.width = usual_width();
        let (width, height) = (self.view.xmax - self.view.xmin, self.view.ymax - self.view.ymin);
        let mut range = (f64::INFINITY, f64::NEG_INFINITY);
        for d in copy.drawn(&[]) {
            let radius = if d.kind == "circle" { d.radius } else { 0.0 };
            // Lines go on for ever, but not the points on them.
            let points = if d.kind == "line" { &[][..] } else { &d.points[..] };
            for p in points.iter().chain(&d.label) {
                range = (range.0.min(p.y - radius), range.1.max(p.y + radius));
            }
        }
        let (low, high) = (range.0.max(self.view.ymin), range.1.min(self.view.ymax));
        if low < high || range.0 == range.1 {
            let needed = ((high - low).max(0.0) + 0.2 * width).clamp(0.4 * width, height.max(0.4 * width));
            let middle = (low + high) / 2.0;
            let new = View { ymin: middle - needed / 2.0, ymax: middle + needed / 2.0, ..self.view };
            if new.is_valid() {
                copy.view = new;
            }
        }
        let ratio = (copy.view.ymax - copy.view.ymin) / width;
        Ok((copy, ratio))
    }

    pub(crate) fn drawn(&self, chosen: &[Id]) -> Vec<Drawn> {
        let v = self.values();
        let w = &self.view;
        let middle = P::new((w.xmin + w.xmax) / 2.0, (w.ymin + w.ymax) / 2.0);
        let far = (w.xmax - w.xmin) + (w.ymax - w.ymin);
        let mut all: Vec<Drawn> = self
            .objects
            .iter()
            .filter_map(|o| {
                let value = v.get(&o.id)?;
                let (kind, points, radius) = match value {
                    Value::Point(p) => ("point", vec![*p], 0.0),
                    Value::Straight { a, b, segment: true } => ("line", vec![*a, *b], 0.0),
                    Value::Straight { a, b, segment: false } => {
                        // As much as can be seen, wherever its points are.
                        let foot = along(value, nearest(value, middle)?)?;
                        let u = b.minus(*a);
                        let k = far / u.length();
                        ("line", vec![foot.plus(u, -k), foot.plus(u, k)], 0.0)
                    }
                    Value::Circle { center, radius } => ("circle", vec![*center], *radius),
                    Value::Polygon(p) => ("polygon", p.clone(), 0.0),
                    Value::Text { angle: None, .. } => ("text", vec![], 0.0),
                    Value::Text { angle: Some(p), .. } => ("angle", p.to_vec(), 0.0),
                    Value::Path(_) => ("path", vec![], 0.0),
                };
                let pieces = if let Value::Path(pieces) = value { pieces.clone() } else { Vec::new() };
                let label = match value {
                    Value::Text { at, .. } => Some(*at),
                    _ => None,
                };
                Some(Drawn {
                    id: o.id,
                    kind,
                    text: self.text(o, value),
                    name: o.name.clone(),
                    points,
                    pieces,
                    label,
                    radius,
                    movable: o.shape.is_point() && !self.handles(o.id).is_empty(),
                    chosen: chosen.contains(&o.id),
                })
            })
            .collect();
        // Areas at the back, points in front.
        all.sort_by_key(|d| match d.kind {
            "polygon" => 0,
            "angle" => 1,
            "line" | "circle" | "path" => 2,
            "point" => 4,
            _ => 3,
        });
        all
    }
}

const MAX_UNDO: usize = 100;

/// A geometry being edited: the tool, what was chosen so far, and undo.
#[derive(Debug, Clone)]
pub struct Workshop {
    pub tool: Tool,
    chosen: Vec<Id>,
    undo: Vec<Vec<Object>>,
    redo: Vec<Vec<Object>>,
    /// How it was when something was grabbed that hasn't moved yet.
    grabbed: Option<Vec<Object>>,
    /// The last angle and factor, for the next rotation or scaling.
    angle: f64,
    factor: f64,
}

impl Default for Workshop {
    fn default() -> Self {
        Self { tool: Tool::Move, chosen: Vec::new(), undo: Vec::new(), redo: Vec::new(), grabbed: None, angle: 90.0, factor: 2.0 }
    }
}

impl Workshop {
    pub fn choose(&mut self, tool: Tool) {
        self.tool = tool;
        self.chosen.clear();
    }

    /// What to do next.
    pub fn hint(&self, g: &Geometry) -> String {
        let n = self.chosen.len();
        let first_is_point = self.chosen.first().and_then(|id| g.shape(*id)).is_some_and(Shape::is_point);
        let turned = |g: &Geometry| {
            let last = g.objects.iter().rev().find_map(|o| match o.shape {
                Shape::Distance { .. } | Shape::Size { .. } | Shape::Angle { .. } => Some(false),
                _ => g.amount_of(o.id).map(|_| true),
            });
            last == Some(true)
        };
        let hint = match (self.tool, n) {
            (Tool::Move, _) if g.objects.is_empty() => word("Choose a tool to start drawing"),
            // About what was made last.
            (Tool::Move, _) if turned(g) => word("Drag points and shapes. Tap an image to change its angle or factor"),
            (Tool::Move, _) => word("Drag points and shapes. Tap a measurement to use it in the calculator"),
            (Tool::Point, _) => word("Tap to place a point"),
            (Tool::Segment | Tool::Line, 0) => word("Tap the first point"),
            (Tool::Segment | Tool::Line, _) => word("Tap the second point"),
            (Tool::Circle, 0) => word("Tap the centre"),
            (Tool::Circle, _) => word("Tap a point on the circle"),
            (Tool::Polygon, 0) => word("Tap the first corner"),
            (Tool::Polygon, 1 | 2) => word("Tap the next corner"),
            (Tool::Polygon, _) => word("Tap the next corner, or the first one to finish"),
            (Tool::Midpoint, 0) => word("Tap a segment, or two points"),
            (Tool::Bisector, 0) => word("Tap a segment, or two points"),
            (Tool::Midpoint | Tool::Bisector, _) => word("Tap the second point"),
            (Tool::Perpendicular | Tool::Parallel, 0) => word("Tap a line and a point"),
            (Tool::Perpendicular | Tool::Parallel, _) if first_is_point => word("Now tap a line"),
            (Tool::Perpendicular | Tool::Parallel, _) => word("Now tap a point"),
            (Tool::Measure, 0) => word("Tap a shape, or two points"),
            (Tool::Measure, _) => word("Tap the second point"),
            (Tool::Angle, 0) => word("Tap a point on the first side"),
            (Tool::Angle, 1) => word("Tap the corner of the angle"),
            (Tool::Angle, _) => word("Tap a point on the second side"),
            (Tool::Reflect | Tool::Rotate | Tool::Translate | Tool::Scale, 0) => word("Tap a point, a line, a circle or a polygon"),
            (Tool::Reflect, _) => word("Now tap the mirror line"),
            (Tool::Rotate | Tool::Scale, _) => word("Now tap the centre"),
            (Tool::Translate, 1) => word("Now tap where the arrow starts"),
            (Tool::Translate, _) => word("Now tap where the arrow ends"),
            (Tool::Locus, 0) => word("Tap the point that draws"),
            (Tool::Locus, _) => word("Now tap the point that moves: one on a line or circle"),
            (Tool::Delete, _) => word("Tap what to delete"),
        };
        tr!(hint)
    }

    fn remember(&mut self, before: Vec<Object>) {
        self.redo.clear();
        self.undo.push(before);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self, g: &mut Geometry) {
        self.chosen.clear();
        self.grabbed = None;
        if let Some(before) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut g.objects, before));
        }
    }

    /// Brings back what `undo` took away, until something else changes.
    pub fn redo(&mut self, g: &mut Geometry) {
        self.chosen.clear();
        self.grabbed = None;
        if let Some(after) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut g.objects, after));
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Shows another drawing. What was there can be brought back.
    pub(crate) fn open(&mut self, g: &mut Geometry, other: &Geometry, view: View) {
        self.chosen.clear();
        let before = std::mem::replace(&mut g.objects, other.objects.clone());
        if g.objects != before {
            self.remember(before);
        }
        g.next_id = g.next_id.max(other.next_id);
        g.view = view;
    }

    pub fn clear(&mut self, g: &mut Geometry) {
        self.chosen.clear();
        if !g.objects.is_empty() {
            self.remember(std::mem::take(&mut g.objects));
        }
    }

    /// Lets variables follow the numbers of a measurement.
    pub fn link(&mut self, g: &mut Geometry, id: Id, names: Vec<String>) {
        let before = g.objects.clone();
        for name in names.iter().filter(|n| !n.is_empty()) {
            g.unlink(name);
        }
        if let Some(o) = g.objects.iter_mut().find(|o| o.id == id) {
            o.links = if names.iter().all(String::is_empty) { Vec::new() } else { names };
        }
        if g.objects != before {
            self.remember(before);
        }
    }

    /// Changes the angle or factor of an image, and of all others by the same
    /// rotation or scaling.
    pub fn set_amount(&mut self, g: &mut Geometry, id: Id, value: f64) -> Result<(), String> {
        let old = g.map_of(id).ok_or("no such image")?;
        let new = match old {
            Map::Rotate { center, .. } => Map::Rotate { center, angle: value },
            Map::Scale { center, .. } => Map::Scale { center, factor: value },
            _ => return Err("nothing to set".into()),
        };
        let fine = value.is_finite() && value.abs() <= 1e6 && (value != 0.0 || matches!(new, Map::Rotate { .. }));
        if !fine {
            return Err(tr!("This number can't be used here"));
        }
        match new {
            Map::Rotate { .. } => self.angle = value,
            _ => self.factor = value,
        }
        let before = g.objects.clone();
        for o in &mut g.objects {
            if let Shape::Image { by, .. } | Shape::ImageLine { by, .. } = &mut o.shape {
                if *by == old {
                    *by = new;
                }
            }
        }
        if g.objects != before {
            self.remember(before);
        }
        Ok(())
    }

    /// Answers with the angle or factor of a new image, which the app asks for.
    pub fn tap(&mut self, g: &mut Geometry, touch: Touch) -> Result<Option<Amount>, String> {
        let before = g.objects.clone();
        let chosen = self.chosen.clone();
        let result = self.apply(g, &touch);
        if result.is_err() {
            g.objects = before;
            self.chosen = chosen;
        } else if g.objects != before {
            self.remember(before);
        }
        result
    }

    fn transform(&mut self, g: &mut Geometry, touch: &Touch) -> Result<Option<Amount>, String> {
        let v = g.values();
        let Some(of) = self.chosen.first().copied() else {
            let found = g.find(&v, touch, |v| !matches!(v, Value::Text { .. } | Value::Path(_)));
            self.chosen.push(match found {
                Some(id) => id,
                None => g.point_at(touch)?,
            });
            return Ok(None);
        };
        let by = match self.tool {
            Tool::Reflect => {
                let line = g.find(&v, touch, |v| matches!(v, Value::Straight { .. }));
                let line = line.ok_or_else(|| tr!("There is no line here"))?;
                if line == of {
                    return Err(tr!("Choose another line"));
                }
                Map::Reflect { line }
            }
            Tool::Translate => {
                self.chosen.push(g.point_at(touch)?);
                let [_, from, to] = self.chosen[..] else { return Ok(None) };
                if from == to {
                    return Err(tr!("Choose another point"));
                }
                Map::Translate { from, to }
            }
            tool => {
                let center = g.point_at(touch)?;
                if center == of {
                    return Err(tr!("Choose another point"));
                }
                if tool == Tool::Rotate {
                    Map::Rotate { center, angle: self.angle }
                } else {
                    Map::Scale { center, factor: self.factor }
                }
            }
        };
        self.chosen.clear();
        let image = g.image(of, by)?;
        Ok(g.amount_of(image))
    }

    fn trace(&mut self, g: &mut Geometry, touch: &Touch) -> Result<(), String> {
        let v = g.values();
        let id = g.find(&v, touch, |v| matches!(v, Value::Point(_))).ok_or_else(|| tr!("There is no point here"))?;
        self.chosen.push(id);
        let [point, driver] = self.chosen[..] else { return Ok(()) };
        if !matches!(g.shape(driver), Some(Shape::On { .. })) {
            return Err(tr!("Only a point on a line, a segment or a circle can move along it"));
        }
        if g.chain(point, driver).is_empty() {
            return Err(tr!("The first point doesn't depend on this one"));
        }
        if g.objects.iter().filter(|o| matches!(o.shape, Shape::Locus { .. })).count() >= MAX_PATHS {
            return Err(tr!("At most {0} paths", MAX_PATHS));
        }
        self.chosen.clear();
        g.add(Shape::Locus { point, driver }).map(|_| ())
    }

    fn apply(&mut self, g: &mut Geometry, touch: &Touch) -> Result<Option<Amount>, String> {
        match self.tool {
            Tool::Reflect | Tool::Rotate | Tool::Translate | Tool::Scale => self.transform(g, touch),
            Tool::Locus => self.trace(g, touch).map(|_| None),
            _ => self.construct(g, touch).map(|_| None),
        }
    }

    fn construct(&mut self, g: &mut Geometry, touch: &Touch) -> Result<(), String> {
        let v = g.values();
        let straight = |v: &Value| matches!(v, Value::Straight { .. });
        let segment = |v: &Value| matches!(v, Value::Straight { segment: true, .. });
        let is_point = |id: Id| g.shape(id).is_some_and(Shape::is_point);
        match self.tool {
            Tool::Move => return Ok(()),
            Tool::Delete => {
                if let Some(id) = g.find(&v, touch, |_| true) {
                    g.delete(id);
                }
                return Ok(());
            }
            Tool::Point => return g.point_at(touch).map(|_| ()),
            Tool::Midpoint | Tool::Bisector | Tool::Measure if self.chosen.is_empty() => {
                // Something that is complete by itself, unless a point is
                // nearer.
                let whole = |v: &Value| {
                    segment(v) || self.tool == Tool::Measure && matches!(v, Value::Circle { .. } | Value::Polygon(_))
                };
                let found = g.find(&v, touch, |v| matches!(v, Value::Point(_)) || whole(v));
                if let Some(id) = found.filter(|id| !is_point(*id)) {
                    let shape = match (self.tool, g.shape(id)) {
                        (Tool::Measure, _) => Shape::Size { of: id },
                        (Tool::Midpoint, Some(Shape::Segment { a, b })) => Shape::Midpoint { a: *a, b: *b },
                        (_, Some(Shape::Segment { a, b })) => Shape::Bisector { a: *a, b: *b },
                        _ => return Ok(()),
                    };
                    return g.add(shape).map(|_| ());
                }
            }
            Tool::Perpendicular | Tool::Parallel => {
                let has_point = self.chosen.first().is_some_and(|id| is_point(*id));
                let existing = g.find(&v, touch, |v| matches!(v, Value::Point(_)));
                let line = g.find(&v, touch, straight);
                // The first tap is a line if there is one and no point is
                // nearer; the second is whatever is still missing.
                let wants_line = if self.chosen.is_empty() { existing.is_none() && line.is_some() } else { has_point };
                let id = if wants_line {
                    line.ok_or_else(|| tr!("There is no line here"))?
                } else {
                    g.point_at(touch)?
                };
                self.chosen.push(id);
                if let [a, b] = self.chosen[..] {
                    let (point, line) = if has_point { (a, b) } else { (b, a) };
                    self.chosen.clear();
                    g.add(match self.tool {
                        Tool::Perpendicular => Shape::Perpendicular { point, line },
                        _ => Shape::Parallel { point, line },
                    })?;
                }
                return Ok(());
            }
            _ => {}
        }

        let id = g.point_at(touch)?;
        if self.tool == Tool::Polygon {
            if self.chosen.first() == Some(&id) && self.chosen.len() >= 3 {
                g.add(Shape::Polygon { corners: std::mem::take(&mut self.chosen) })?;
            } else if !self.chosen.contains(&id) {
                self.chosen.push(id);
            }
            return Ok(());
        }
        if self.chosen.contains(&id) {
            return Err(tr!("Choose another point"));
        }
        self.chosen.push(id);
        let shape = match (self.tool, &self.chosen[..]) {
            (Tool::Segment, [a, b]) => Shape::Segment { a: *a, b: *b },
            (Tool::Line, [a, b]) => Shape::Line { a: *a, b: *b },
            (Tool::Circle, [a, b]) => Shape::Circle { center: *a, through: *b },
            (Tool::Midpoint, [a, b]) => Shape::Midpoint { a: *a, b: *b },
            (Tool::Bisector, [a, b]) => Shape::Bisector { a: *a, b: *b },
            (Tool::Measure, [a, b]) => Shape::Distance { a: *a, b: *b },
            (Tool::Angle, [a, b, c]) => Shape::Angle { a: *a, b: *b, c: *c },
            _ => return Ok(()),
        };
        self.chosen.clear();
        g.add(shape).map(|_| ())
    }

    /// What a drag that starts here would move.
    pub fn grab(&mut self, g: &Geometry, touch: Touch) -> Option<Id> {
        let v = g.values();
        let movable = |id: Id| !g.handles(id).is_empty();
        // Something fixed doesn't get in the way of a label.
        let id = g
            .find(&v, &touch, |_| true)
            .filter(|id| movable(*id))
            .or_else(|| g.find(&v, &touch, |v| matches!(v, Value::Text { .. })))?;
        self.grabbed = Some(g.objects.clone());
        Some(id)
    }

    /// Moves a grabbed object. A single point goes to the finger; a shape
    /// moves by the distance given.
    pub fn drag(&mut self, g: &mut Geometry, id: Id, touch: Touch, by: P) {
        let v = g.values();
        let handles = g.handles(id);
        let single = handles == [id];
        let unit = g.unit();
        for o in g.objects.iter_mut().filter(|o| handles.contains(&o.id)) {
            match &mut o.shape {
                Shape::Free { at } => *at = if single { touch.snapped(touch.at()) } else { at.plus(by, 1.0) },
                Shape::On { path, t } => {
                    if let Some(new) = v.get(path).and_then(|path| nearest(path, touch.at())) {
                        *t = new;
                    }
                }
                _ => o.shift = o.shift.plus(by, 1.0 / unit),
            }
        }
        // One step to undo for the whole drag, and none without a change.
        if self.grabbed.as_ref().is_some_and(|before| *before != g.objects) {
            let before = self.grabbed.take().unwrap_or_default();
            self.remember(before);
        }
    }

    pub fn drawn(&self, g: &Geometry) -> Vec<Drawn> {
        g.drawn(&self.chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Board {
        g: Geometry,
        w: Workshop,
    }

    impl Board {
        fn new() -> Self {
            Self { g: Geometry::default(), w: Workshop::default() }
        }

        fn touch(x: f64, y: f64) -> Touch {
            Touch { x, y, reach: 0.4, grid: 0.0 }
        }

        fn tap(&mut self, tool: Tool, at: &[(f64, f64)]) -> &mut Self {
            if self.w.tool != tool {
                self.w.choose(tool);
            }
            for (x, y) in at {
                self.w.tap(&mut self.g, Self::touch(*x, *y)).unwrap();
            }
            self
        }

        fn drag(&mut self, from: (f64, f64), to: (f64, f64)) -> bool {
            let Some(id) = self.w.grab(&self.g, Self::touch(from.0, from.1)) else { return false };
            self.w.drag(&mut self.g, id, Self::touch(to.0, to.1), P::new(to.0 - from.0, to.1 - from.1));
            true
        }

        fn texts(&self) -> Vec<String> {
            let kinds = ["text", "angle"];
            self.w.drawn(&self.g).into_iter().filter(|d| kinds.contains(&d.kind)).map(|d| d.text).collect()
        }

        fn point(&self, name: &str) -> Option<P> {
            self.w.drawn(&self.g).into_iter().find(|d| d.name == name).map(|d| d.points[0])
        }

        fn count(&self, kind: &str) -> usize {
            self.w.drawn(&self.g).iter().filter(|d| d.kind == kind).count()
        }
    }

    fn close(p: Option<P>, x: f64, y: f64) {
        let p = p.expect("the point exists");
        assert!((p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9, "{p:?} instead of {x}, {y}");
    }

    #[test]
    fn transformations() {
        let mut b = Board::new();
        b.tap(Tool::Polygon, &[(1.0, 1.0), (4.0, 1.0), (1.0, 3.0), (1.0, 1.0)]); // A B C
        b.tap(Tool::Line, &[(0.0, -5.0), (0.0, 5.0)]); // D E
        b.tap(Tool::Reflect, &[(2.0, 1.5), (0.0, 2.0)]);
        close(b.point("A′"), -1.0, 1.0);
        close(b.point("B′"), -4.0, 1.0);
        assert_eq!(b.count("polygon"), 2);
        // The image follows, and can't be dragged itself.
        b.w.choose(Tool::Move);
        b.drag((4.0, 1.0), (6.0, 2.0));
        close(b.point("B′"), -6.0, 2.0);
        assert!(!b.drag((-1.0, 1.0), (-2.0, 2.0)));

        // A turn around a corner, which stays.
        b.w.choose(Tool::Rotate);
        b.w.tap(&mut b.g, Board::touch(2.0, 1.5)).unwrap();
        let amount = b.w.tap(&mut b.g, Board::touch(1.0, 1.0)).unwrap().unwrap();
        assert_eq!((amount.kind, amount.value), ("angle", 90.0));
        close(b.point("B″"), 0.0, 6.0);
        b.w.set_amount(&mut b.g, amount.id, 180.0).unwrap();
        close(b.point("B″"), -4.0, 0.0);
        assert!(b.w.set_amount(&mut b.g, amount.id, f64::NAN).is_err());
        b.w.undo(&mut b.g);
        close(b.point("B″"), 0.0, 6.0);

        // The last factor is offered again.
        let mut b = Board::new();
        b.tap(Tool::Circle, &[(1.0, 0.0), (2.0, 0.0)]).tap(Tool::Point, &[(-3.0, 0.0)]);
        b.w.choose(Tool::Scale);
        b.w.tap(&mut b.g, Board::touch(1.0, 1.0)).unwrap();
        let amount = b.w.tap(&mut b.g, Board::touch(-3.0, 0.0)).unwrap().unwrap();
        assert_eq!((amount.kind, amount.value), ("factor", 2.0));
        let circle = |b: &Board| b.w.drawn(&b.g).into_iter().filter(|d| d.kind == "circle").map(|d| (d.points[0], d.radius)).last().unwrap();
        assert_eq!(circle(&b), (P::new(5.0, 0.0), 2.0));
        b.w.set_amount(&mut b.g, amount.id, -0.5).unwrap();
        assert_eq!(circle(&b), (P::new(-5.0, 0.0), 0.5));
        assert!(b.w.set_amount(&mut b.g, amount.id, 0.0).is_err(), "everything in one point");
        let image = Board::touch(-5.0, 0.5);
        assert_eq!(b.g.amount(&image).unwrap().value, -0.5);
        b.w.choose(Tool::Move);
        assert!(b.w.hint(&b.g).contains("Tap an image"));
        b.tap(Tool::Measure, &[(1.0, 1.0)]);
        b.w.choose(Tool::Move);
        assert!(b.w.hint(&b.g).contains("Tap a measurement"));
        assert!(b.g.amount(&Board::touch(1.0, 1.0)).is_none(), "the original");

        let mut b = Board::new();
        b.tap(Tool::Segment, &[(0.0, 0.0), (2.0, 0.0)]).tap(Tool::Bisector, &[(0.5, 0.0)]);
        b.tap(Tool::Translate, &[(1.0, 4.0), (0.0, 0.0), (2.0, 0.0)]);
        b.tap(Tool::Translate, &[(1.5, 0.0), (0.0, 0.0), (-3.0, -3.0)]);
        close(b.point("A′"), -3.0, -3.0);
        close(b.point("B′"), -1.0, -3.0);
        assert_eq!(b.count("line"), 4);
        b.tap(Tool::Point, &[(3.0, 7.0)]); // on the moved bisector
        close(b.point("D"), 3.0, 7.0);
        // Points on the mirror stay where they are.
        let before = b.g.objects.len();
        b.tap(Tool::Reflect, &[(0.0, 0.0), (1.5, 0.0)]);
        assert_eq!(b.g.objects.len(), before);
        // Saved and opened again.
        let saved = serde_json::to_string(&b.g).unwrap();
        let mut again: Geometry = serde_json::from_str(&saved).unwrap();
        again.repair();
        assert_eq!(again, b.g);
    }

    #[test]
    fn paths() {
        // The middle between a point on a circle and a fixed point draws a
        // circle of half the size.
        let mut b = Board::new();
        b.tap(Tool::Circle, &[(0.0, 0.0), (4.0, 0.0)]).tap(Tool::Point, &[(0.0, 4.0), (8.0, 0.0)]); // C on it, D
        b.tap(Tool::Midpoint, &[(0.0, 4.0), (8.0, 0.0)]); // E
        b.tap(Tool::Locus, &[(4.0, 2.0), (0.0, 4.0)]);
        let path = |b: &Board| b.w.drawn(&b.g).into_iter().filter(|d| d.kind == "path").last().unwrap().pieces;
        let pieces = path(&b);
        assert_eq!(pieces.len(), 1);
        assert!(pieces[0].iter().all(|p| (p.minus(P::new(4.0, 0.0)).length() - 2.0).abs() < 1e-9));
        assert!(pieces[0].windows(2).all(|w| w[1].minus(w[0]).length() < 0.6), "smooth");
        assert!((60..600).contains(&pieces[0].len()), "{}", pieces[0].len());

        // A parabola: as far from the line y = −2 as from the point (0, 2).
        let mut b = Board::new();
        b.tap(Tool::Line, &[(-6.0, -2.0), (6.0, -2.0)]).tap(Tool::Point, &[(0.0, 2.0), (3.0, -2.0)]); // C, D on the line
        b.tap(Tool::Bisector, &[(0.0, 2.0), (3.0, -2.0)]).tap(Tool::Perpendicular, &[(5.0, -2.0), (3.0, -2.0)]);
        b.tap(Tool::Point, &[(3.0, 9.0 / 8.0)]); // E at the crossing
        b.tap(Tool::Locus, &[(3.0, 9.0 / 8.0), (3.0, -2.0)]);
        let pieces = path(&b);
        let all: Vec<P> = pieces.concat();
        assert!(all.iter().all(|p| (p.y - p.x * p.x / 8.0).abs() < 1e-6 * (1.0 + p.y)));
        assert!(all.iter().any(|p| p.x < -8.0) && all.iter().any(|p| p.x > 8.0));
        // It moves with the point.
        b.w.choose(Tool::Move);
        b.drag((0.0, 2.0), (0.0, 4.0));
        assert!(path(&b).concat().iter().all(|p| (p.y - (p.x * p.x / 12.0 + 1.0)).abs() < 1e-6 * (1.0 + p.y)));

        b.w.choose(Tool::Locus);
        for (first, second) in [((3.0, -2.0), (0.0, 4.0)), ((0.0, 4.0), (3.0, -2.0)), ((9.0, 9.0), (3.0, -2.0))] {
            let tapped = b.w.tap(&mut b.g, Board::touch(first.0, first.1)).and_then(|_| b.w.tap(&mut b.g, Board::touch(second.0, second.1)));
            assert!(tapped.is_err(), "{first:?} {second:?}");
            b.w.choose(Tool::Locus);
        }
        // Deleting the driver takes the path along.
        b.tap(Tool::Delete, &[(3.0, -2.0)]);
        assert_eq!(b.count("path"), 0);

        // A gap where the point doesn't exist: a line through a circle.
        let mut b = Board::new();
        b.tap(Tool::Circle, &[(0.0, 0.0), (0.0, 3.0)]).tap(Tool::Line, &[(-9.0, 0.0), (9.0, 0.0)]);
        b.tap(Tool::Point, &[(1.0, 0.0)]).tap(Tool::Perpendicular, &[(5.0, 0.0), (1.0, 0.0)]);
        let y = 8f64.sqrt();
        b.tap(Tool::Point, &[(1.0, y)]).tap(Tool::Locus, &[(1.0, y), (1.0, 0.0)]);
        let pieces = path(&b);
        assert_eq!(pieces.len(), 1, "{:?}", pieces.iter().map(Vec::len).collect::<Vec<_>>());
        assert!(pieces[0].first().unwrap().y < 0.2 && pieces[0].last().unwrap().y < 0.2, "down to the edge");
    }

    #[test]
    fn measurements() {
        let mut b = Board::new();
        b.tap(Tool::Polygon, &[(0.0, 0.0), (4.0, 0.0), (0.0, 3.0), (0.0, 0.0)]);
        assert_eq!(b.count("polygon"), 1);
        b.tap(Tool::Measure, &[(1.0, 1.0)]);
        assert_eq!(b.texts(), ["area = 6\nperimeter = 12"]);
        b.tap(Tool::Measure, &[(4.0, 0.0), (0.0, 3.0)]);
        b.tap(Tool::Angle, &[(4.0, 0.0), (0.0, 0.0), (0.0, 3.0)]);
        assert!(b.texts().contains(&"5".into()) && b.texts().contains(&"90°".into()), "{:?}", b.texts());
        assert!(b.drag((0.0, 3.0), (0.0, 6.0)));
        assert!(b.texts().iter().any(|t| t.starts_with("area = 12")), "{:?}", b.texts());
        b.tap(Tool::Circle, &[(-5.0, -5.0), (-5.0, -3.0)]).tap(Tool::Measure, &[(-7.0, -5.0)]);
        assert!(b.texts().contains(&"r = 2\narea = 12.566".into()));
    }

    /// An angle in a semicircle is a right angle, wherever its corner is.
    #[test]
    fn thales() {
        let mut b = Board::new();
        b.tap(Tool::Segment, &[(-3.0, 0.0), (3.0, 0.0)]); // A, B
        b.tap(Tool::Midpoint, &[(1.5, 0.0)]); // C
        b.tap(Tool::Circle, &[(0.0, 0.0), (3.0, 0.0)]);
        b.tap(Tool::Point, &[(0.0, 3.1)]); // D slides on the circle
        b.tap(Tool::Angle, &[(-3.0, 0.0), (0.0, 3.0), (3.0, 0.0)]);
        assert_eq!(b.texts(), ["90°"]);
        assert!(b.drag((0.0, 3.0), (5.0, 5.0)));
        let d = b.point("D").unwrap();
        assert!((d.length() - 3.0).abs() < 1e-12, "stays on the circle");
        assert_eq!(b.texts(), ["90°"]);
        // The construction follows when the segment grows.
        assert!(b.drag((3.0, 0.0), (7.0, 0.0)));
        close(b.point("C"), 2.0, 0.0);
        assert_eq!(b.texts(), ["90°"]);
        assert!(!b.drag((2.0, 0.0), (4.0, 4.0)), "a midpoint can't be dragged");
    }

    /// The perpendicular bisectors of a triangle meet in the centre of the
    /// circle through its corners.
    #[test]
    fn circumcircle() {
        let mut b = Board::new();
        let corners = [(-4.0, -2.0), (5.0, -3.0), (1.0, 6.0)];
        b.tap(Tool::Segment, &[corners[0], corners[1], corners[1], corners[2], corners[2], corners[0]]);
        b.tap(Tool::Bisector, &[(0.5, -2.5), (3.0, 1.5)]);
        let lines: Vec<Id> =
            b.g.objects.iter().filter(|o| matches!(o.shape, Shape::Bisector { .. })).map(|o| o.id).collect();
        assert_eq!(lines.len(), 2);
        let v = b.g.values();
        let m = crossings(&v[&lines[0]], &v[&lines[1]])[0].unwrap();
        b.tap(Tool::Circle, &[(m.x + 0.1, m.y), corners[0]]); // D at the crossing
        for to in [(1.0, 6.0), (-3.0, 5.0), (2.0, 9.0)] {
            let c = b.point("C").unwrap();
            assert!(b.drag((c.x, c.y), to));
            let d = b.point("D").unwrap();
            let r: Vec<f64> = ["A", "B", "C"].iter().map(|n| b.point(n).unwrap().minus(d).length()).collect();
            assert!((r[0] - r[1]).abs() < 1e-9 && (r[0] - r[2]).abs() < 1e-9, "{r:?}");
        }
    }

    #[test]
    fn parallels_and_perpendiculars_in_any_order() {
        let mut b = Board::new();
        b.tap(Tool::Line, &[(0.0, 0.0), (4.0, 2.0)]);
        b.tap(Tool::Perpendicular, &[(2.0, 1.0), (1.0, 5.0)]); // line, then point
        b.tap(Tool::Parallel, &[(1.0, 5.0), (2.0, 1.0)]); // point, then line
        assert_eq!(b.count("line"), 3);
        let v = b.g.values();
        let directions: Vec<P> = v
            .values()
            .filter_map(|v| match v {
                Value::Straight { a, b, .. } => Some(b.minus(*a)),
                _ => None,
            })
            .collect();
        assert!(directions[0].dot(directions[1]).abs() < 1e-12);
        assert!(directions[0].cross(directions[2]).abs() < 1e-12);
    }

    #[test]
    fn crossings_keep_their_side_and_come_back() {
        let mut b = Board::new();
        b.tap(Tool::Circle, &[(0.0, 0.0), (0.0, -3.0)]); // A, B
        b.tap(Tool::Line, &[(-6.0, 1.0), (6.0, 1.0)]); // C, D
        let x = 8f64.sqrt();
        b.tap(Tool::Point, &[(x, 1.0), (-x, 1.0)]); // E right, F left
        close(b.point("E"), x, 1.0);
        close(b.point("F"), -x, 1.0);
        let line = (3.5, 1.0);
        assert!(b.drag(line, (3.5, 5.0)));
        assert_eq!(b.point("E"), None, "the line misses the circle");
        assert!(b.drag((3.5, 5.0), (3.5, -1.0)));
        close(b.point("E"), x, -1.0);
        close(b.point("F"), -x, -1.0);
        // Two circles.
        b.tap(Tool::Circle, &[(4.0, 0.0), (4.0, 4.0)]);
        let v = b.g.values();
        let circles: Vec<&Value> = v.values().filter(|v| matches!(v, Value::Circle { .. })).collect();
        for p in crossings(circles[0], circles[1]).into_iter().flatten() {
            assert!((p.length() - 3.0).abs() < 1e-9 && (p.minus(P::new(4.0, 0.0)).length() - 4.0).abs() < 1e-9);
        }
    }

    #[test]
    fn segments_end_where_they_end() {
        let mut b = Board::new();
        b.tap(Tool::Segment, &[(0.0, 0.0), (2.0, 0.0), (5.0, -3.0), (5.0, 3.0)]);
        let v = b.g.values();
        let s: Vec<&Value> = v.values().filter(|v| matches!(v, Value::Straight { .. })).collect();
        assert_eq!(crossings(s[0], s[1]), [None, None]);
        b.tap(Tool::Point, &[(1.0, 0.2)]);
        assert!(b.drag((1.0, 0.0), (9.0, 9.0)));
        close(b.point("E"), 2.0, 0.0);
    }

    #[test]
    fn deleting_takes_what_depends_on_it() {
        let mut b = Board::new();
        b.tap(Tool::Segment, &[(0.0, 0.0), (4.0, 0.0)]).tap(Tool::Midpoint, &[(1.0, 0.0)]);
        b.tap(Tool::Measure, &[(3.0, 0.0)]);
        let before = b.g.objects.len();
        b.tap(Tool::Delete, &[(4.0, 0.0)]);
        assert_eq!(b.g.objects.len(), 1, "only A is left");
        b.w.undo(&mut b.g);
        assert_eq!(b.g.objects.len(), before);
        b.tap(Tool::Delete, &[(9.0, 9.0)]);
        assert_eq!(b.g.objects.len(), before, "nothing there");
        b.w.clear(&mut b.g);
        assert!(b.g.objects.is_empty());
        b.w.undo(&mut b.g);
        assert_eq!(b.g.objects.len(), before);
        // Names are reused, so A to Z last longer.
        b.tap(Tool::Delete, &[(0.0, 0.0)]).tap(Tool::Point, &[(7.0, 7.0)]);
        assert!(b.point("A").is_some());
    }

    #[test]
    fn undone_steps_can_come_back() {
        let mut b = Board::new();
        b.tap(Tool::Segment, &[(0.0, 0.0), (4.0, 0.0)]).tap(Tool::Point, &[(1.0, 3.0)]);
        let states = |b: &Board| b.g.objects.clone();
        let all = states(&b);
        while b.w.can_undo() {
            b.w.undo(&mut b.g);
        }
        assert!(b.g.objects.is_empty() && b.w.can_redo());
        b.w.redo(&mut b.g);
        b.w.undo(&mut b.g);
        while b.w.can_redo() {
            b.w.redo(&mut b.g);
        }
        assert_eq!(states(&b), all);
        // Touching a point without moving it is no change.
        b.w.undo(&mut b.g);
        b.w.choose(Tool::Move);
        assert!(b.w.grab(&b.g, Board::touch(4.0, 0.0)).is_some());
        assert!(b.w.can_redo());
        assert!(b.drag((4.0, 0.0), (5.0, 1.0)));
        assert!(!b.w.can_redo(), "it doesn't fit any more");
        b.w.undo(&mut b.g);
        close(b.point("B"), 4.0, 0.0);
        b.w.redo(&mut b.g);
        close(b.point("B"), 5.0, 1.0);
    }

    #[test]
    fn mistakes_are_harmless() {
        let mut b = Board::new();
        b.w.choose(Tool::Segment);
        b.w.tap(&mut b.g, Board::touch(1.0, 1.0)).unwrap();
        assert!(b.w.tap(&mut b.g, Board::touch(1.1, 1.0)).is_err(), "the same point twice");
        assert_eq!(b.w.hint(&b.g), "Tap the second point", "still waiting for it");
        b.w.choose(Tool::Parallel);
        b.w.tap(&mut b.g, Board::touch(1.0, 1.0)).unwrap();
        assert_eq!(b.w.hint(&b.g), "Now tap a line");
        assert!(b.w.tap(&mut b.g, Board::touch(5.0, 5.0)).is_err());
        assert_eq!(b.g.objects.len(), 1);
        // Two points on top of each other: nothing breaks, and it recovers.
        b.tap(Tool::Line, &[(1.0, 1.0), (3.0, 1.0)]).tap(Tool::Angle, &[(1.0, 1.0), (3.0, 1.0), (3.0, 5.0)]);
        assert!(b.drag((3.0, 1.0), (1.0, 1.0)));
        assert_eq!((b.count("line"), b.count("angle")), (0, 0));
        b.w.undo(&mut b.g);
        assert_eq!((b.count("line"), b.count("angle")), (1, 1));
    }

    #[test]
    fn points_snap_to_the_grid() {
        let mut b = Board::new();
        b.w.choose(Tool::Point);
        for (x, y) in [(2.1, 2.95), (5.4, 5.4)] {
            b.w.tap(&mut b.g, Touch { x, y, reach: 0.5, grid: 1.0 }).unwrap();
        }
        close(b.point("A"), 2.0, 3.0);
        close(b.point("B"), 5.4, 5.4);
    }

    /// A label can be moved out of the way. It stays with its object, and
    /// tapping it removes the measurement.
    #[test]
    fn labels_can_be_dragged_and_deleted() {
        let mut b = Board::new();
        b.tap(Tool::Polygon, &[(0.0, 0.0), (6.0, 0.0), (0.0, 6.0), (0.0, 0.0)]);
        b.tap(Tool::Angle, &[(6.0, 0.0), (0.0, 0.0), (0.0, 6.0)]);
        let label = |b: &Board| b.w.drawn(&b.g).into_iter().find_map(|d| d.label).unwrap();
        let first = label(&b);
        assert!(first.x > 0.5 && (first.x - first.y).abs() < 1e-12, "{first:?}");
        assert!(b.drag((first.x, first.y), (first.x - 4.0, first.y)));
        let moved = label(&b);
        assert!((moved.x - first.x + 4.0).abs() < 1e-12 && moved.y == first.y);
        close(b.point("A"), 0.0, 0.0);
        assert!(b.drag((2.5, 2.5), (3.5, 2.5)), "the polygon");
        assert!((label(&b).x - moved.x - 1.0).abs() < 1e-12, "the label comes along");
        let at = label(&b);
        b.tap(Tool::Delete, &[(at.x, at.y)]);
        assert_eq!((b.count("angle"), b.count("polygon")), (0, 1));
        // A fixed point next to a label doesn't get in the way.
        b.tap(Tool::Segment, &[(-9.0, 5.0), (-5.0, 5.0)]).tap(Tool::Midpoint, &[(-8.0, 5.0)]);
        b.tap(Tool::Measure, &[(-6.0, 5.0)]);
        let at = label(&b);
        let middle = b.point("F").unwrap();
        assert!(b.drag(((at.x + middle.x) / 2.0, middle.y - 0.3), (at.x, at.y - 4.0)));
        assert!(label(&b).y < at.y - 3.0);
        b.tap(Tool::Delete, &[(label(&b).x, label(&b).y)]);
        // A straight angle has no inside; its label still has a place.
        b.tap(Tool::Angle, &[(-8.0, -8.0), (0.0, -8.0), (8.0, -8.0)]);
        assert_eq!(b.texts(), ["180°"]);
        assert!(label(&b).x.abs() < 1e-9 && label(&b).y.is_finite());
    }

    #[test]
    fn shapes_move_as_a_whole() {
        let mut b = Board::new();
        b.tap(Tool::Polygon, &[(0.0, 0.0), (4.0, 0.0), (0.0, 3.0), (0.0, 0.0)]);
        assert!(b.drag((1.0, 1.0), (3.0, 2.0)));
        close(b.point("A"), 2.0, 1.0);
        close(b.point("C"), 2.0, 4.0);
        // With a corner that depends on something else, it stays put.
        b.tap(Tool::Segment, &[(-5.0, -5.0), (-5.0, 5.0)]).tap(Tool::Point, &[(-5.0, 0.0)]);
        b.tap(Tool::Segment, &[(-5.0, 0.0), (-8.0, 0.0)]);
        assert!(!b.drag((-6.5, 0.0), (-6.5, 3.0)));
    }
}
