//! Turns a function into polylines for the screen: more points where the
//! curve bends, and a break wherever the function jumps or is undefined.

use crate::eval::Curve;
use serde::{Deserialize, Serialize};

/// The visible part of the plane.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub xmin: f64,
    pub xmax: f64,
    pub ymin: f64,
    pub ymax: f64,
}

impl View {
    pub fn is_valid(&self) -> bool {
        let ok = |lo: f64, hi: f64| {
            let size = hi - lo;
            let far = lo.abs().max(hi.abs());
            size.is_finite() && size > 1e-9 * far && size > 1e-12 && far < 1e12
        };
        ok(self.xmin, self.xmax) && ok(self.ymin, self.ymax)
    }
}

const MAX_SPLITS: u32 = 7;
const MAX_POINTS: usize = 15_000;
/// Largest distance, in pixels, between the curve and its polyline.
const TOLERANCE: f64 = 0.2;

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

struct Sampler<'a, C: Curve> {
    curve: &'a C,
    view: View,
    width: f64,
    height: f64,
    /// Pixel pairs; a NaN pair ends a polyline.
    out: Vec<f32>,
}

/// Samples `curve` for a drawing area of `width` x `height` pixels. Returns
/// x,y pairs in pixels, with a NaN pair between separate pieces.
pub fn sample(curve: &impl Curve, view: View, width: f64, height: f64) -> Vec<f32> {
    if !view.is_valid() || !(width >= 1.0 && height >= 1.0) {
        return Vec::new();
    }
    let mut s = Sampler { curve, view, width, height, out: Vec::new() };
    let n = (width / 2.0).clamp(50.0, 1500.0) as usize;
    let mut previous = s.at(view.xmin);
    s.start(previous);
    for i in 1..=n {
        // Uneven steps, so a periodic function cannot hide between samples.
        let shift = if i == n { 0.0 } else { 0.37 * ((i as f64 * 0.618_034).fract() - 0.5) };
        let t = (i as f64 + shift) / n as f64;
        let next = s.at(view.xmin + t * (view.xmax - view.xmin));
        s.segment(previous, next, 0);
        previous = next;
    }
    s.out
}

impl<C: Curve> Sampler<'_, C> {
    fn at(&self, x: f64) -> Point {
        let y = self.curve.value(x);
        if y.is_nan() {
            // Fill a single missing point, such as sin(x)/x at 0.
            let h = (self.view.xmax - self.view.xmin) * 1e-7;
            let (a, b) = (self.curve.value(x - h), self.curve.value(x + h));
            if ((a - b) * self.y_scale()).abs() < 0.01 {
                return Point { x, y: (a + b) / 2.0 };
            }
        }
        Point { x, y }
    }

    fn y_scale(&self) -> f64 {
        self.height / (self.view.ymax - self.view.ymin)
    }

    /// Vertical pixel position, kept close to the screen so that huge values
    /// stay drawable.
    fn py(&self, y: f64) -> f64 {
        ((self.view.ymax - y) * self.y_scale()).clamp(-2.0 * self.height, 3.0 * self.height)
    }

    fn px(&self, x: f64) -> f64 {
        (x - self.view.xmin) / (self.view.xmax - self.view.xmin) * self.width
    }

    fn start(&mut self, p: Point) {
        if !p.y.is_nan() {
            self.push(p);
        }
    }

    fn push(&mut self, p: Point) {
        self.out.push(self.px(p.x) as f32);
        self.out.push(self.py(p.y) as f32);
    }

    fn lift(&mut self) {
        if self.out.last().is_some_and(|v| !v.is_nan()) {
            self.out.extend([f32::NAN, f32::NAN]);
        }
    }

    /// Draws from `a`, already in the output, to `b`.
    fn segment(&mut self, a: Point, b: Point, splits: u32) {
        match (a.y.is_nan(), b.y.is_nan()) {
            (true, true) => {}
            (false, true) => {
                let edge = self.domain_edge(a, b);
                self.connect(a, edge, splits);
                self.lift();
            }
            (true, false) => {
                let edge = self.domain_edge(b, a);
                self.lift();
                self.push(edge);
                self.connect(edge, b, splits);
            }
            (false, false) => self.connect(a, b, splits),
        }
    }

    fn connect(&mut self, a: Point, b: Point, splits: u32) {
        let m = self.at(a.x + (b.x - a.x) / 2.0);
        let full = self.out.len() / 2 >= MAX_POINTS;
        if m.y.is_nan() && splits < MAX_SPLITS && !full {
            self.segment(a, m, splits + 1);
            self.segment(m, b, splits + 1);
            return;
        }
        let (pa, pm, pb) = (self.py(a.y), self.py(m.y), self.py(b.y));
        let flat = (pm - (pa + pb) / 2.0).abs() <= TOLERANCE;
        if !flat && splits < MAX_SPLITS && !full {
            self.connect(a, m, splits + 1);
            self.connect(m, b, splits + 1);
            return;
        }
        if (pa - pb).abs() > 2.0 {
            if full {
                // Too dense to resolve; a gap is better than a false line.
                self.lift();
            } else if let Some((left, right)) = jump(self.curve, a.x, b.x) {
                self.push(left);
                self.lift();
                self.push(right);
            }
        }
        self.push(b);
    }

    /// Last defined point when going from `inside` towards `outside`.
    fn domain_edge(&self, inside: Point, outside: Point) -> Point {
        let (mut known, mut out) = (inside, outside.x);
        for _ in 0..60 {
            let x = known.x + (out - known.x) / 2.0;
            if x == known.x || x == out {
                break;
            }
            let y = self.curve.value(x);
            if y.is_nan() {
                out = x;
            } else {
                known = Point { x, y };
            }
        }
        known
    }
}

/// Looks for a discontinuity between `a` and `b` by zooming in on the steepest
/// half. Over a continuous stretch the change in height shrinks away; at a
/// jump or a pole it does not. Returns the points on either side of it.
fn jump(curve: &impl Curve, a: f64, b: f64) -> Option<(Point, Point)> {
    let mut l = Point { x: a, y: curve.value(a) };
    let mut r = Point { x: b, y: curve.value(b) };
    let initial = (r.y - l.y).abs();
    for _ in 0..80 {
        let x = l.x + (r.x - l.x) / 2.0;
        if x <= l.x || x >= r.x {
            break;
        }
        let m = Point { x, y: curve.value(x) };
        if m.y.is_nan() {
            break;
        }
        if (m.y - l.y).abs() > (r.y - m.y).abs() {
            r = m;
        } else {
            l = m;
        }
    }
    // `!(<)` also catches infinities.
    let still_apart = !((r.y - l.y).abs() < 0.25 * initial);
    still_apart.then_some((l, r))
}

/// Whether the curve is continuous between two close points.
pub(crate) fn is_continuous(curve: &impl Curve, a: f64, b: f64) -> bool {
    curve.value(a) == curve.value(b) || jump(curve, a, b).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{compile, Definitions};

    const V: View = View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 };
    const W: f64 = 1000.0;
    const H: f64 = 1000.0;

    fn pieces(text: &str, view: View) -> Vec<Vec<(f64, f64)>> {
        let f = compile(text, &Definitions::new()).unwrap();
        let raw = sample(&f, view, W, H);
        let mut all = vec![Vec::new()];
        for p in raw.chunks(2) {
            if p[0].is_nan() {
                all.push(Vec::new());
            } else {
                let x = view.xmin + p[0] as f64 / W * (view.xmax - view.xmin);
                let y = view.ymax - p[1] as f64 / H * (view.ymax - view.ymin);
                all.last_mut().unwrap().push((x, y));
            }
        }
        all.retain(|p| !p.is_empty());
        all
    }

    #[test]
    fn continuous_curves_stay_in_one_piece() {
        for text in ["x^2", "sin(x)", "atan(1000000*x)", "abs(x)", "surd(x,3)", "surd(x,9)", "exp(x)",
                     "sin(x)/x", "1/x^2", "x^7", "tanh(500*x)*9", "sqrt(abs(x))"] {
            assert_eq!(pieces(text, V).len(), 1, "{text}");
        }
    }

    #[test]
    fn breaks_are_found() {
        for (text, count) in [
            ("1/x", 2), ("tan(x)", 7), ("floor(x)", 21), ("sign(x)", 2), ("1/(x-0.3)", 2),
            ("when(x<1,x,x+3)", 2), ("exp(1/x)", 2), ("1/(x^2-1)", 3), ("0.01/(x-pi)", 2),
            ("atan(1/x)", 2),
        ] {
            assert_eq!(pieces(text, V).len(), count, "{text}");
        }
    }

    #[test]
    fn no_line_crosses_a_pole() {
        for text in ["tan(x)", "1/x", "1/(x-1)^3", "1/sin(x)"] {
            let f = compile(text, &Definitions::new()).unwrap();
            for piece in pieces(text, V) {
                for w in piece.windows(2) {
                    let m = f.value((w[0].0 + w[1].0) / 2.0);
                    let (lo, hi) = (w[0].1.min(w[1].1), w[0].1.max(w[1].1));
                    if lo > -10.0 && hi < 10.0 {
                        assert!(m > lo - 0.1 && m < hi + 0.1, "{text} near {}", w[0].0);
                    }
                }
            }
        }
    }

    #[test]
    fn domain_edges_are_exact() {
        for (text, edge) in [("sqrt(x)", 0.0), ("sqrt(x-0.123)", 0.123), ("asin(x-2)", 1.0)] {
            let start = pieces(text, V)[0][0].0;
            assert!((start - edge).abs() < 1e-3, "{text} starts at {start}");
        }
        assert!(pieces("sqrt(-1-x^2)", V).is_empty());
        let ln = &pieces("ln(x)", V)[0];
        assert!(ln[0].1 < -10.0, "ln must leave through the bottom");
    }

    #[test]
    fn polylines_follow_the_curve_within_a_pixel() {
        for text in ["sin(x)", "x^3-3x", "exp(-x^2)*9", "sin(5*x)*8", "ln(x)", "sqrt(x)"] {
            let f = compile(text, &Definitions::new()).unwrap();
            for piece in pieces(text, V) {
                for w in piece.windows(2) {
                    for t in [0.25, 0.5, 0.75] {
                        let x = w[0].0 + t * (w[1].0 - w[0].0);
                        let line = w[0].1 + t * (w[1].1 - w[0].1);
                        let y = f.value(x);
                        if y.abs() < 10.0 && w[1].0 - w[0].0 > 1e-3 {
                            assert!((y - line).abs() * 50.0 < 1.0, "{text} at {x}: {y} vs {line}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn difficult_functions_stay_within_budget() {
        for text in ["sin(1/x)", "sin(10000*x)", "tan(x^3)", "1/sin(100*x)", "x*sin(1/x^2)", "floor(500*x)"] {
            let f = compile(text, &Definitions::new()).unwrap();
            let n = sample(&f, V, 1440.0, 2000.0).len() / 2;
            assert!(n < 2 * MAX_POINTS, "{text}: {n}");
        }
    }

    #[test]
    fn bad_views_give_nothing() {
        let f = compile("x", &Definitions::new()).unwrap();
        for v in [View { xmin: 1.0, xmax: 1.0, ..V }, View { xmax: f64::NAN, ..V }, View { ymin: 11.0, ..V }] {
            assert!(sample(&f, v, W, H).is_empty());
        }
        assert!(sample(&f, V, 0.0, H).is_empty());
    }
}
