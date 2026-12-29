//! Differential equations `y'=f(x,y)`: the field of slopes, and solutions
//! through chosen points.

use crate::curves::{project, Near, Screen};
use crate::eval::{compile2, CompileError, Definitions, Function2};
use crate::plot::View;

#[derive(Debug, Clone)]
pub struct Slope(Function2);

/// Dormand and Prince's method of order 5 with an estimate of its error.
const C: [f64; 6] = [0.2, 0.3, 0.8, 8.0 / 9.0, 1.0, 1.0];
const A: [&[f64]; 6] = [
    &[0.2],
    &[3.0 / 40.0, 9.0 / 40.0],
    &[44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0],
    &[19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0],
    &[9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0],
    &[35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
];
const ERROR: [f64; 7] = [
    71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0,
];
const MAX_STEPS: usize = 6_000;

impl Slope {
    pub fn compile(text: &str, d: &Definitions) -> Result<Self, CompileError> {
        compile2(text.trim_start_matches("y'="), d).map(Self)
    }

    /// One step: the new value, and how wrong it may be.
    fn step(&self, x: f64, y: f64, h: f64) -> (f64, f64) {
        let mut k = [0.0; 7];
        k[0] = self.0.value(x, y);
        let mut next = y;
        for i in 0..6 {
            next = y + h * A[i].iter().zip(&k).map(|(a, k)| a * k).sum::<f64>();
            k[i + 1] = self.0.value(x + C[i] * h, next);
        }
        let error = h * ERROR.iter().zip(&k).map(|(e, k)| e * k).sum::<f64>();
        (next, error.abs())
    }

    /// Points of the solution through `start`, up to the edge of the view or
    /// where it ends.
    fn solve(&self, s: &Screen, start: (f64, f64), end: f64) -> Vec<(f64, f64)> {
        let (width, height) = (s.view.xmax - s.view.xmin, s.view.ymax - s.view.ymin);
        let tolerance = 1e-8 * height;
        let way = if end > start.0 { 1.0 } else { -1.0 };
        // Far outside, solutions rarely come back; near the edge they may.
        let gone = |y: f64| y > s.view.ymax + 5.0 * height || y < s.view.ymin - 5.0 * height;
        let seen = |x: f64, y: f64| {
            (s.view.xmin..=s.view.xmax).contains(&x) && (s.view.ymin - height..=s.view.ymax + height).contains(&y)
        };
        let mut points = vec![start];
        let (mut x, mut y) = start;
        let mut h = width / 1000.0;
        for _ in 0..MAX_STEPS {
            if (end - x) * way <= 0.0 || !self.0.value(x, y).is_finite() || gone(y) {
                break;
            }
            // At most a few pixels, so the drawn line stays smooth.
            let slope = self.0.value(x, y) * width / height * s.height / s.width;
            let longest = if seen(x, y) { 0.006 * width / (1.0 + slope * slope).sqrt() } else { 0.05 * width };
            h = h.min(longest).min((end - x).abs());
            let (next, error) = self.step(x, y, way * h);
            if !next.is_finite() || !error.is_finite() || error > tolerance {
                h *= if error.is_finite() { (0.9 * (tolerance / error).powf(0.2)).clamp(0.1, 0.9) } else { 0.25 };
                if h < 1e-12 * width.max(x.abs()) {
                    break;
                }
                continue;
            }
            x += way * h;
            y = next;
            points.push((x, y));
            h *= (0.9 * (tolerance / error.max(1e-300)).powf(0.2)).clamp(0.2, 4.0);
        }
        points
    }

    /// The whole solution from left to right.
    pub fn solution(&self, view: View, width: f64, height: f64, start: (f64, f64)) -> Vec<(f64, f64)> {
        let Some(s) = Screen::new(view, width, height) else { return Vec::new() };
        let mut points = self.solve(&s, start, view.xmin.min(start.0));
        points.reverse();
        points.extend(self.solve(&s, start, view.xmax.max(start.0)).into_iter().skip(1));
        points
    }

    /// Solutions as pixel pairs, with NaN pairs in between.
    pub fn draw(&self, view: View, width: f64, height: f64, starts: &[(f64, f64)]) -> Vec<f32> {
        let Some(s) = Screen::new(view, width, height) else { return Vec::new() };
        let mut out = Vec::new();
        for start in starts {
            for (x, y) in self.solution(view, width, height, *start) {
                let py = s.py(y).clamp(-9.0 * height, 10.0 * height);
                out.extend([s.px(x) as f32, py as f32]);
            }
            out.extend([f32::NAN; 2]);
        }
        out
    }

    /// Short lines with the slope at their middle: two ends each.
    pub fn field(&self, view: View, width: f64, height: f64) -> Vec<f32> {
        let Some(s) = Screen::new(view, width, height) else { return Vec::new() };
        let gap = (width / 20.0).max(16.0);
        let half = 0.33 * gap;
        let mut out = Vec::new();
        // The lines stay in place while the graph moves under the finger.
        let (dx, dy) = (gap / s.width * (view.xmax - view.xmin), gap / s.height * (view.ymax - view.ymin));
        let (first, last) = ((view.xmin / dx).floor() as i64, (view.xmax / dx).ceil() as i64);
        let (low, high) = ((view.ymin / dy).floor() as i64, (view.ymax / dy).ceil() as i64);
        for i in first..=last {
            for j in low..=high {
                let (x, y) = ((i as f64 + 0.5) * dx, (j as f64 + 0.5) * dy);
                let slope = self.0.value(x, y);
                if slope.is_nan() {
                    continue;
                }
                // Pixels go down. An infinite slope is a vertical line.
                let angle = (-slope * dx / dy).atan();
                let (sin, cos) = angle.sin_cos();
                let (px, py) = (s.px(x), s.py(y));
                out.extend([px - half * cos, py - half * sin, px + half * cos, py + half * sin].map(|v| v as f32));
            }
        }
        out
    }

    pub fn nearest(&self, view: View, width: f64, height: f64, starts: &[(f64, f64)], x: f64, y: f64) -> Option<Near> {
        let s = Screen::new(view, width, height)?;
        let target = (s.px(x), s.py(y));
        let mut best: Option<Near> = None;
        for start in starts {
            for pair in self.solution(view, width, height, *start).windows(2) {
                let ends = [pair[0], pair[1]].map(|(x, y)| (s.px(x), s.py(y)));
                let part = project(target, ends[0], ends[1]);
                let at = |a: f64, b: f64| a + (b - a) * part;
                let distance = (at(ends[0].0, ends[1].0) - target.0).hypot(at(ends[0].1, ends[1].1) - target.1);
                if best.is_none_or(|b| distance < b.distance) {
                    best = Some(Near { x: at(pair[0].0, pair[1].0), y: at(pair[0].1, pair[1].1), t: None, distance });
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: View = View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 };

    fn slope(text: &str) -> Slope {
        Slope::compile(text, &Definitions::new()).unwrap()
    }

    /// The largest error of a solution, near the view.
    fn compare(text: &str, start: (f64, f64), exact: impl Fn(f64) -> f64) -> (f64, Vec<(f64, f64)>) {
        let points = slope(text).solution(V, 1000.0, 1000.0, start);
        let visible = points.iter().filter(|p| p.1.abs() < 20.0);
        (visible.map(|(x, y)| (exact(*x) - y).abs()).fold(0.0, f64::max), points)
    }

    #[test]
    fn solutions_are_accurate() {
        let (e, p) = compare("y'=y", (0.0, 1.0), f64::exp);
        assert!(e < 1e-4, "{e}");
        assert_eq!(p[0].0, -10.0);
        assert!(p.last().unwrap().1 > 50.0, "leaves at the top");
        let (e, p) = compare("y'=x-y", (0.0, 2.0), |x| 3.0 * (-x).exp() + x - 1.0);
        assert!(e < 1e-4, "{e}");
        assert_eq!(p.last().unwrap().0, 10.0);
        assert!(compare("y'=-2*x*y", (0.0, 1.0), |x| (-x * x).exp()).0 < 1e-5);
        assert!(compare("y'=cos(x)", (1.0, 0.0), |x| x.sin() - 1f64.sin()).0 < 1e-6);
        // Stiff: the solution follows cos x closely.
        let (_, p) = compare("y'=-200*(y-cos(x))", (0.0, 0.0), f64::cos);
        assert_eq!(p.last().unwrap().0, 10.0);
        assert!(p.iter().filter(|p| p.0 > 0.2).all(|(x, y)| (y - x.cos()).abs() < 0.01));
    }

    #[test]
    fn solutions_end_where_they_have_to() {
        // tan(x) goes to infinity on both sides.
        let (e, p) = compare("y'=1+y^2", (0.0, 0.0), f64::tan);
        assert!(e < 1e-3, "{e}");
        assert!(p[0].0 > -1.5708 && p.last().unwrap().0 < 1.5708);
        // A circle: y' = -x/y ends on the axis.
        let points = slope("y'=-x/y").solution(V, 1000.0, 1000.0, (0.0, 3.0));
        assert!(points.iter().all(|(x, y)| (x.hypot(*y) - 3.0).abs() < 0.01), "{:?}", points.last());
        assert!((points.last().unwrap().0 - 3.0).abs() < 0.01);
        let undefined = slope("y'=ln(x)").solution(V, 1000.0, 1000.0, (-1.0, 1.0));
        assert_eq!(undefined.len(), 1);
    }

    #[test]
    fn field_and_nearest() {
        let s = slope("y'=x");
        let field = s.field(V, 1000.0, 1000.0);
        assert!(field.len() / 4 > 400);
        for l in field.chunks(4) {
            let (x, k) = ((l[0] + l[2]) as f64 / 100.0 - 10.0, -((l[3] - l[1]) / (l[2] - l[0])) as f64);
            assert!((k - x).abs() < 1e-3 * (1.0 + x * x), "{k} is not {x}");
        }
        let near = s.nearest(V, 1000.0, 1000.0, &[(0.0, 0.0)], 2.0, 2.1).unwrap();
        assert!((near.y - near.x * near.x / 2.0).abs() < 1e-3, "{near:?}");
        assert!(s.nearest(V, 1000.0, 1000.0, &[], 2.0, 2.1).is_none());
        let start = std::time::Instant::now();
        let many: Vec<(f64, f64)> = (0..12).map(|i| (0.0, i as f64 - 6.0)).collect();
        for text in ["y'=sin(x*y)", "y'=-200*(y-cos(x))", "y'=y^2-x"] {
            slope(text).draw(V, 1080.0, 1600.0, &many);
        }
        println!("12 solutions: {:?}", start.elapsed() / 3);
    }
}
