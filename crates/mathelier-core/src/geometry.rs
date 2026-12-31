//! Constructions: objects that depend on earlier ones and follow when a point
//! is dragged.

use crate::words::word;
use crate::document::format_number;
use crate::plot::View;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_OBJECTS: usize = 400;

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
        }
    }

    fn is_point(&self) -> bool {
        matches!(self, Shape::Free { .. } | Shape::On { .. } | Shape::Crossing { .. } | Shape::Midpoint { .. })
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
    Delete,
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
        self.objects.retain(|o| {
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
            }
        }
        v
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
        let name = if shape.is_point() { self.free_name() } else { String::new() };
        let id = self.next_id;
        self.next_id += 1;
        self.objects.push(Object { id, name, shape, shift: P::default(), links: Vec::new() });
        Ok(id)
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
        }
    }

    /// The object at a position: points first, then lines, then areas.
    fn find(&self, v: &Values, touch: &Touch, accept: impl Fn(&Value) -> bool) -> Option<Id> {
        let rank = |value: &Value| match value {
            Value::Point(_) => 0,
            Value::Text { .. } => 1,
            Value::Straight { .. } | Value::Circle { .. } => 2,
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
            _ => String::new(),
        }
    }

    fn drawn(&self, chosen: &[Id]) -> Vec<Drawn> {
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
                };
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
            "line" | "circle" => 2,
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
}

impl Default for Workshop {
    fn default() -> Self {
        Self { tool: Tool::Move, chosen: Vec::new(), undo: Vec::new(), redo: Vec::new(), grabbed: None }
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
        let hint = match (self.tool, n) {
            (Tool::Move, _) if g.objects.is_empty() => word("Choose a tool to start drawing"),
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

    pub fn tap(&mut self, g: &mut Geometry, touch: Touch) -> Result<(), String> {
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

    fn apply(&mut self, g: &mut Geometry, touch: &Touch) -> Result<(), String> {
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
