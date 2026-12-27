//! Zeros, extrema and intersections inside the visible range.

use crate::eval::{Curve, Difference, Function};
use crate::plot::{is_continuous, View};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Zero,
    Minimum,
    Maximum,
    Intersection,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Feature {
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
}

const STEPS: usize = 2000;
/// More than this many is noise on a phone screen.
pub const MAX_FEATURES: usize = 50;

/// Pairs of neighbouring samples, unevenly spaced so that round numbers don't
/// fall exactly on them.
fn intervals(view: View) -> impl Iterator<Item = (f64, f64)> {
    let at = move |i: usize| {
        let shift = if i == 0 || i == STEPS { 0.0 } else { 0.3 * ((i as f64 * 0.618_034).fract() - 0.5) };
        view.xmin + (i as f64 + shift) / STEPS as f64 * (view.xmax - view.xmin)
    };
    (0..STEPS).map(move |i| (at(i), at(i + 1)))
}

/// Narrows a sign change of `g` down to neighbouring floating-point numbers.
fn bisect(g: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let left = g(a);
    for _ in 0..200 {
        let m = a + (b - a) / 2.0;
        if m <= a || m >= b {
            break;
        }
        let y = g(m);
        if y == 0.0 {
            return m;
        }
        if (y > 0.0) == (left > 0.0) {
            a = m;
        } else {
            b = m;
        }
    }
    if g(a).abs() <= g(b).abs() { a } else { b }
}

/// Places where the derivative changes sign and the curve is continuous.
fn turning_points(c: &impl Curve, view: View) -> Vec<(f64, bool)> {
    let mut found = Vec::new();
    // Direction and position of the last sample that was not level.
    let mut last: Option<(f64, f64)> = None;
    for (a, b) in intervals(view) {
        for x in [a, b] {
            let p = c.dual(x);
            if !p.v.is_finite() || p.d.is_nan() {
                last = None;
                continue;
            }
            if p.d == 0.0 {
                continue;
            }
            if let Some((x0, d0)) = last {
                // A long level stretch is a plateau, not a turning point.
                let close = x - x0 < 3.0 * (b - a);
                if (d0 > 0.0) != (p.d > 0.0) && close {
                    let m = bisect(|x| c.dual(x).d, x0, x);
                    let y = c.value(m);
                    let near = c.value(x0).abs() + p.v.abs() + (view.ymax - view.ymin);
                    if y.is_finite() && y.abs() < 100.0 * near && is_continuous(c, x0, x) {
                        found.push((m, d0 > 0.0));
                    }
                }
            }
            last = Some((x, p.d));
        }
    }
    found
}

pub fn extrema(f: &Function, view: View) -> Vec<Feature> {
    turning_points(f, view)
        .into_iter()
        .map(|(x, rising_first)| Feature {
            kind: if rising_first { Kind::Maximum } else { Kind::Minimum },
            x: tidy(x, view),
            y: f.value(x),
        })
        .take(MAX_FEATURES)
        .collect()
}

fn roots(c: &impl Curve, view: View) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    let mut level = 0;
    for (a, b) in intervals(view) {
        let (fa, fb) = (c.value(a), c.value(b));
        level += usize::from(fa == 0.0 && fb == 0.0);
        if !fa.is_finite() || !fb.is_finite() {
            continue;
        }
        if fa == 0.0 && fb != 0.0 || fb == 0.0 && fa != 0.0 {
            found.push(if fa == 0.0 { a } else { b });
        } else if fa * fb < 0.0 && is_continuous(c, a, b) {
            found.push(bisect(|x| c.value(x), a, b));
        }
    }
    if level > 0 {
        // Zero over a whole stretch, such as x-x: there is nothing to list.
        return Vec::new();
    }
    // Where the curve touches the axis without crossing it, such as x^2.
    let step = (view.xmax - view.xmin) / STEPS as f64;
    for (x, _) in turning_points(c, view) {
        let around = c.value(x - step).abs().max(c.value(x + step).abs());
        if c.value(x).abs() <= 1e-10 * around {
            found.push(x);
        }
    }
    found.sort_by(f64::total_cmp);
    found.dedup_by(|b, a| *b - *a < step * 1e-3);
    found
}

pub fn zeros(f: &Function, view: View) -> Vec<Feature> {
    roots(f, view)
        .into_iter()
        .map(|x| Feature { kind: Kind::Zero, x: tidy(x, view), y: 0.0 })
        .take(MAX_FEATURES)
        .collect()
}

pub fn intersections(f: &Function, g: &Function, view: View) -> Vec<Feature> {
    roots(&Difference(f, g), view)
        .into_iter()
        .map(|x| Feature { kind: Kind::Intersection, x: tidy(x, view), y: f.value(x) })
        .take(MAX_FEATURES)
        .collect()
}

/// Shows 0 rather than 1e-17.
fn tidy(x: f64, view: View) -> f64 {
    if x.abs() < 1e-13 * (view.xmax - view.xmin) { 0.0 } else { x }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{compile, Definitions};
    use std::f64::consts::PI;

    const V: View = View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 };

    fn f(text: &str) -> Function {
        compile(text, &Definitions::new()).unwrap()
    }

    fn check(name: &str, found: Vec<Feature>, expected: &[(f64, f64)]) {
        let got: Vec<_> = found.iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(got.len(), expected.len(), "{name}: {got:?}");
        for (g, e) in got.iter().zip(expected) {
            assert!((g.0 - e.0).abs() < 1e-9 && (g.1 - e.1).abs() < 1e-9, "{name}: {g:?} vs {e:?}");
        }
    }

    #[test]
    fn finds_zeros() {
        let r2 = 2f64.sqrt();
        check("x^2-2", zeros(&f("x^2-2"), V), &[(-r2, 0.0), (r2, 0.0)]);
        check("x", zeros(&f("x"), V), &[(0.0, 0.0)]);
        check("x^2", zeros(&f("x^2"), V), &[(0.0, 0.0)]);
        check("(x-1)^4", zeros(&f("(x-1)^4"), V), &[(1.0, 0.0)]);
        check("abs(x-2)", zeros(&f("abs(x-2)"), V), &[(2.0, 0.0)]);
        check("ln(x)", zeros(&f("ln(x)"), V), &[(1.0, 0.0)]);
        check("(x-1)^2*(x+3)", zeros(&f("(x-1)^2*(x+3)"), V), &[(-3.0, 0.0), (1.0, 0.0)]);
        let tan: Vec<_> = (-3..=3).map(|k| (k as f64 * PI, 0.0)).collect();
        check("tan(x)", zeros(&f("tan(x)"), V), &tan);
    }

    #[test]
    fn reports_no_false_zeros() {
        for text in ["1/x", "x^2+0.000001", "exp(x)", "x-x", "sign(x)+0.5*sign(x)", "1/(x-0.3)", "floor(x)+0.5", "cos(x)/cos(x)"] {
            check(text, zeros(&f(text), V), &[]);
        }
    }

    #[test]
    fn finds_extrema() {
        let e = extrema(&f("x^3-3x"), V);
        assert_eq!((e[0].kind, e[1].kind), (Kind::Maximum, Kind::Minimum));
        check("x^3-3x", e, &[(-1.0, 2.0), (1.0, -2.0)]);
        check("abs(x)", extrema(&f("abs(x)"), V), &[(0.0, 0.0)]);
        check("x*exp(-x)", extrema(&f("x*exp(-x)"), V), &[(1.0, (-1f64).exp())]);
        for text in ["x^3", "1/x^2", "tan(x)", "5", "floor(x)", "1/x", "ln(x)", "x"] {
            check(text, extrema(&f(text), V), &[]);
        }
    }

    #[test]
    fn finds_intersections() {
        check("x^2 = x+2", intersections(&f("x^2"), &f("x+2"), V), &[(-1.0, 1.0), (2.0, 4.0)]);
        check("tangent", intersections(&f("x^2"), &f("2x-1"), V), &[(1.0, 1.0)]);
        check("same", intersections(&f("x"), &f("x"), V), &[]);
        check("1/x = x", intersections(&f("1/x"), &f("x"), V), &[(-1.0, -1.0), (1.0, 1.0)]);
    }
}
