//! Descriptive statistics, regressions and the numbers behind the charts.

use crate::curved;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub n: u64,
    pub sum: f64,
    pub mean: f64,
    /// Divides by n-1; needs two values.
    pub sample_sd: Option<f64>,
    /// Divides by n.
    pub population_sd: f64,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
}

pub fn mean(v: &[f64]) -> f64 {
    let rough = v.iter().sum::<f64>() / v.len() as f64;
    // A second pass removes most of the rounding error.
    rough + v.iter().map(|x| x - rough).sum::<f64>() / v.len() as f64
}

fn squares(v: &[f64]) -> f64 {
    let m = mean(v);
    v.iter().map(|x| (x - m).powi(2)).sum()
}

/// Divides by `n - less`.
pub fn variance(v: &[f64], less: usize) -> Option<f64> {
    (v.len() > less).then(|| squares(v) / (v.len() - less) as f64)
}

fn sorted(v: &[f64]) -> Vec<f64> {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s
}

fn middle(s: &[f64]) -> f64 {
    let n = s.len();
    if n % 2 == 1 { s[n / 2] } else { (s[n / 2 - 1] + s[n / 2]) / 2.0 }
}

pub fn median(v: &[f64]) -> f64 {
    middle(&sorted(v))
}

/// Different values from small to large, and how often each of them occurs.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    values: Vec<(f64, u64)>,
    n: u64,
}

impl Sample {
    /// `None` without values.
    pub fn new(pairs: impl IntoIterator<Item = (f64, u64)>) -> Option<Self> {
        let mut all: Vec<(f64, u64)> = pairs.into_iter().filter(|p| p.1 > 0).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut values: Vec<(f64, u64)> = Vec::with_capacity(all.len());
        for (v, k) in all {
            match values.last_mut() {
                Some(last) if last.0 == v => last.1 += k,
                _ => values.push((v, k)),
            }
        }
        let n = values.iter().map(|p| p.1).sum();
        (n > 0).then_some(Self { values, n })
    }

    pub fn of(v: &[f64]) -> Option<Self> {
        Self::new(v.iter().map(|x| (*x, 1)))
    }

    /// The value at a place from 0 to n-1.
    fn at(&self, place: u64) -> f64 {
        let mut before = 0;
        for (v, k) in &self.values {
            before += k;
            if place < before {
                return *v;
            }
        }
        self.values[self.values.len() - 1].0
    }

    /// The median of `count` values from the place `from` on.
    fn middle(&self, from: u64, count: u64) -> f64 {
        let half = from + count / 2;
        if count % 2 == 1 { self.at(half) } else { (self.at(half - 1) + self.at(half)) / 2.0 }
    }

    fn total(&self, f: impl Fn(f64) -> f64) -> f64 {
        self.values.iter().map(|(v, k)| f(*v) * *k as f64).sum()
    }

    /// The quartiles are the medians of the lower and upper half, without the
    /// middle value when n is odd. This is the method on TI calculators.
    pub fn summary(&self) -> Summary {
        let n = self.n;
        let count = n as f64;
        let half = n / 2;
        let (q1, q3) = if n == 1 { (self.at(0), self.at(0)) } else { (self.middle(0, half), self.middle(n - half, half)) };
        let rough = self.total(|v| v) / count;
        // A second pass removes most of the rounding error.
        let mean = rough + self.total(|v| v - rough) / count;
        let squares = self.total(|v| (v - mean).powi(2));
        Summary {
            n,
            sum: self.total(|v| v),
            mean,
            sample_sd: (n > 1).then(|| (squares / (count - 1.0)).sqrt()),
            population_sd: (squares / count).sqrt(),
            min: self.at(0),
            q1,
            median: self.middle(0, n),
            q3,
            max: self.at(n - 1),
        }
    }

    /// How dense the values are between the smallest and the largest, as a
    /// share of the highest density: the half width of a violin. Only with
    /// enough values, because the smooth shape is a guess.
    pub fn violin(&self, s: &Summary) -> Option<Vec<[f64; 2]>> {
        const POINTS: usize = 96;
        // Silverman's rule; without a box, the deviation has to do.
        let box_width = (s.q3 - s.q1) / 1.34;
        let spread = if box_width > 0.0 { box_width.min(s.sample_sd?) } else { s.sample_sd? };
        let reach = 0.9 * spread * (self.n as f64).powf(-0.2);
        if self.n < MIN_VIOLIN || reach.is_nan() || reach <= 1e-9 * (s.max - s.min) {
            return None;
        }
        let density = |x: f64| self.total(|v| (-0.5 * ((x - v) / reach).powi(2)).exp());
        let points: Vec<[f64; 2]> = (0..=POINTS)
            .map(|k| s.min + (s.max - s.min) * k as f64 / POINTS as f64)
            .map(|x| [x, density(x)])
            .collect();
        let most = points.iter().map(|p| p[1]).fold(0.0, f64::max);
        Some(points.into_iter().map(|[x, y]| [x, y / most]).collect())
    }
}

/// With fewer values, a violin shows more than is known.
pub const MIN_VIOLIN: u64 = 20;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoxPlot {
    /// Furthest values within 1.5 times the box length from the box.
    pub low: f64,
    pub high: f64,
    pub outliers: Vec<f64>,
}

pub fn box_plot(v: &Sample, s: &Summary) -> BoxPlot {
    let reach = 1.5 * (s.q3 - s.q1);
    let inside = |x: f64| x >= s.q1 - reach && x <= s.q3 + reach;
    let all = || v.values.iter().map(|p| p.0);
    BoxPlot {
        low: all().filter(|x| inside(*x)).fold(s.q1, f64::min),
        high: all().filter(|x| inside(*x)).fold(s.q3, f64::max),
        outliers: all().filter(|x| !inside(*x)).collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Histogram {
    pub start: f64,
    pub width: f64,
    pub counts: Vec<u64>,
}

/// Bars with round limits, about as many as Sturges' rule suggests. A value on
/// a limit counts in the bar to its right.
pub fn histogram(v: &Sample, s: &Summary) -> Histogram {
    bars(v, s, round_width(s))
}

/// More bars than this are not readable on a screen.
pub const MAX_BARS: f64 = 200.0;

/// With bars of this width, one of which starts at 0.
pub fn histogram_of(v: &Sample, s: &Summary, width: f64) -> Result<Histogram, String> {
    if width.is_nan() || width <= 0.0 {
        return Err(tr!("The bar width has to be above 0"));
    }
    if (s.max - s.min) / width >= MAX_BARS || s.max.abs().max(s.min.abs()) / width > 1e9 {
        return Err(tr!("That would be too many bars: choose a wider one"));
    }
    Ok(bars(v, s, Some(width)))
}

fn round_width(s: &Summary) -> Option<f64> {
    let range = s.max - s.min;
    if range <= 1e-12 * s.max.abs().max(s.min.abs()) {
        return None;
    }
    let bars = (s.n as f64).log2().ceil() + 1.0;
    let rough = range / bars;
    let power = 10f64.powf(rough.log10().floor());
    let lead = rough / power;
    let width = power * if lead <= 1.0 { 1.0 } else if lead <= 2.0 { 2.0 } else if lead <= 5.0 { 5.0 } else { 10.0 };
    Some(width)
}

/// Without a width, one bar around the only value.
fn bars(v: &Sample, s: &Summary, width: Option<f64>) -> Histogram {
    let Some(width) = width else {
        return Histogram { start: s.min - 0.5, width: 1.0, counts: vec![v.n] };
    };
    // A little tolerance, so 0.3 falls in the bar that starts at 0.3.
    let slot = |x: f64| (x / width + 1e-9).floor();
    let first = slot(s.min);
    let mut counts = vec![0; (slot(s.max) - first) as usize + 1];
    for (x, k) in &v.values {
        counts[(slot(*x) - first) as usize] += k;
    }
    Histogram { start: first * width, width, counts }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Linear,
    Quadratic,
    Cubic,
    Exponential,
    Logarithmic,
    Power,
    Sine,
    Logistic,
}

/// A curve by its parameters, more exactly than its text.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Constant first.
    Polynomial(Vec<f64>),
    /// `a*b^x`
    Exponential(f64, f64),
    /// `a+b*ln(x)`
    Logarithmic(f64, f64),
    /// `a*x^b`
    Power(f64, f64),
    /// `a*sin(b*x+c)+d`
    Sine([f64; 4]),
    /// `c/(1+e^(-b*(x-m)))`
    Logistic([f64; 3]),
}

impl Shape {
    pub fn value(&self, x: f64) -> f64 {
        match self {
            Self::Polynomial(c) => c.iter().rev().fold(0.0, |sum, c| sum * x + c),
            Self::Exponential(a, b) => a * b.powf(x),
            Self::Logarithmic(a, b) => a + b * x.ln(),
            Self::Power(a, b) => a * x.powf(*b),
            Self::Sine([a, b, c, d]) => a * (b * x + c).sin() + d,
            Self::Logistic([c, b, m]) => c / (1.0 + (-b * (x - m)).exp()),
        }
    }

    /// `turn` is the angle of a radian.
    fn text(&self, digits: usize, turn: f64) -> String {
        let n = |v: f64| number(v, digits);
        // With its sign, to follow something.
        let more = |v: f64| if v < 0.0 { format!("-{}", n(-v)) } else { format!("+{}", n(v)) };
        match self {
            Self::Polynomial(c) => polynomial_text(c, digits),
            Self::Exponential(a, b) => format!("{}*{}^x", n(*a), n(*b)),
            Self::Logarithmic(a, b) => format!("{}{}*ln(x)", n(*a), more(*b)),
            Self::Power(a, b) => format!("{}*x^({})", n(*a), n(*b)),
            Self::Sine([a, b, c, d]) => format!("{}*sin({}*x{}){}", n(*a), n(b * turn), more(c * turn), more(*d)),
            Self::Logistic([c, b, m]) => format!("{}/(1+e^({}*(x{})))", n(*c), n(-b), more(-m)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fit {
    /// The curve as an expression in `x`.
    pub expr: String,
    /// The same with fewer digits, for reading.
    pub short: String,
    /// Share of the variation explained. As on TI calculators, exponential
    /// and power fits measure it on the logarithms they are fitted to.
    pub r2: Option<f64>,
    /// Correlation; linear fits only.
    pub r: Option<f64>,
    #[serde(skip)]
    pub shape: Shape,
}

/// Coefficients of the least-squares polynomial, constant first.
fn polynomial(x: &[f64], y: &[f64], degree: usize) -> Result<Vec<f64>, String> {
    let mut distinct = sorted(x);
    distinct.dedup();
    if distinct.len() <= degree {
        return Err(tr!("Needs at least {0} different x values", degree + 1));
    }
    // Centred and scaled, so years such as 2026^3 cause no rounding trouble.
    let center = mean(x);
    let scale = x.iter().map(|v| (v - center).abs()).fold(0.0, f64::max);
    let columns = degree + 1;
    let mut a: Vec<Vec<f64>> = x
        .iter()
        .zip(y)
        .map(|(x, y)| {
            let t = (x - center) / scale;
            (0..columns).map(|p| t.powi(p as i32)).chain([*y]).collect()
        })
        .collect();
    // Householder QR on the matrix with y as an extra column.
    for c in 0..columns {
        let norm = a[c..].iter().map(|r| r[c] * r[c]).sum::<f64>().sqrt();
        if norm < 1e-13 {
            return Err(curved::unclear());
        }
        let alpha = if a[c][c] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = a[c..].iter().map(|r| r[c]).collect();
        v[0] -= alpha;
        let length = v.iter().map(|e| e * e).sum::<f64>();
        for k in c..=columns {
            let dot: f64 = v.iter().zip(&a[c..]).map(|(e, r)| e * r[k]).sum();
            for (e, r) in v.iter().zip(&mut a[c..]) {
                r[k] -= 2.0 * dot / length * e;
            }
        }
    }
    let mut scaled = vec![0.0; columns];
    for c in (0..columns).rev() {
        let known: f64 = (c + 1..columns).map(|k| a[c][k] * scaled[k]).sum();
        scaled[c] = (a[c][columns] - known) / a[c][c];
    }
    // Back from t = (x - center) / scale to x, by Horner's rule.
    let mut result = vec![0.0; columns];
    for c in (0..columns).rev() {
        let mut next = vec![0.0; columns];
        for k in 0..columns {
            next[k] -= result[k] * center / scale;
            if k + 1 < columns {
                next[k + 1] += result[k] / scale;
            }
        }
        next[0] += scaled[c];
        result = next;
    }
    Ok(result)
}

fn r_squared(x: &[f64], y: &[f64], f: impl Fn(f64) -> f64) -> Option<f64> {
    let total = squares(y);
    let left: f64 = x.iter().zip(y).map(|(x, y)| (y - f(*x)).powi(2)).sum();
    let size: f64 = y.iter().map(|y| y * y).sum();
    (total > 1e-24 * size).then(|| (1.0 - left / total).max(0.0))
}

/// Significant digits for calculating and for reading.
const DIGITS: [usize; 2] = [12, 6];

fn number(v: f64, digits: usize) -> String {
    crate::document::format_number(v, digits)
}

/// `2*x^2-3*x+1` from the coefficients, constant first.
fn polynomial_text(c: &[f64], digits: usize) -> String {
    let largest = c.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut out = String::new();
    for (power, value) in c.iter().enumerate().rev() {
        if *value == 0.0 || (value.abs() < 1e-14 * largest && power == 0) {
            continue;
        }
        if !out.is_empty() && *value > 0.0 {
            out.push('+');
        }
        out.push_str(&number(*value, digits));
        match power {
            0 => {}
            1 => out.push_str("*x"),
            p => out.push_str(&format!("*x^{p}")),
        }
    }
    if out.is_empty() { "0".into() } else { out }
}

fn logs(v: &[f64], axis: &str) -> Result<Vec<f64>, String> {
    if v.iter().any(|v| *v <= 0.0) {
        return Err(tr!("Needs {0} values above 0", axis));
    }
    Ok(v.iter().map(|v| v.ln()).collect())
}

pub fn fit(x: &[f64], y: &[f64], model: Model) -> Result<Fit, String> {
    fit_in(x, y, model, false)
}

/// A curve that takes a search. The last ones are kept, because moving a graph
/// asks for the same ones with every frame.
fn searched(x: &[f64], y: &[f64], model: Model) -> Result<Shape, String> {
    type Known = (Model, Vec<f64>, Vec<f64>, Shape);
    thread_local!(static KNOWN: std::cell::RefCell<Vec<Known>> = const { std::cell::RefCell::new(Vec::new()) });
    let known = KNOWN.with_borrow(|all| all.iter().find(|k| k.0 == model && k.1 == x && k.2 == y).map(|k| k.3.clone()));
    if let Some(shape) = known {
        return Ok(shape);
    }
    let mut all = sorted(x);
    all.dedup();
    let least = if model == Model::Sine { 4 } else { 3 };
    if all.len() < least {
        return Err(tr!("Needs at least {0} different x values", least));
    }
    let shape = match model {
        Model::Sine => Shape::Sine(curved::sine(x, y, all.len())?),
        _ => Shape::Logistic(curved::logistic(x, y)?),
    };
    KNOWN.with_borrow_mut(|all| {
        if all.len() >= 8 {
            all.remove(0);
        }
        all.push((model, x.to_vec(), y.to_vec(), shape.clone()));
    });
    Ok(shape)
}

/// Like [`fit`], with the angles of its text in degrees if wanted.
pub fn fit_in(x: &[f64], y: &[f64], model: Model, degrees: bool) -> Result<Fit, String> {
    let line = |x: &[f64], y: &[f64]| -> Result<(f64, f64, Option<f64>), String> {
        let c = polynomial(x, y, 1)?;
        let r2 = r_squared(x, y, |x| c[0] + c[1] * x);
        Ok((c[0], c[1], r2))
    };
    let measured = |shape: Shape| {
        let r2 = r_squared(x, y, |x| shape.value(x));
        (shape, r2)
    };
    let (shape, r2) = match model {
        Model::Linear => measured(Shape::Polynomial(polynomial(x, y, 1)?)),
        Model::Quadratic => measured(Shape::Polynomial(polynomial(x, y, 2)?)),
        Model::Cubic => measured(Shape::Polynomial(polynomial(x, y, 3)?)),
        Model::Exponential => {
            let (a, b, r2) = line(x, &logs(y, "y")?)?;
            (Shape::Exponential(a.exp(), b.exp()), r2)
        }
        Model::Logarithmic => {
            let (a, b, r2) = line(&logs(x, "x")?, y)?;
            (Shape::Logarithmic(a, b), r2)
        }
        Model::Power => {
            let (a, b, r2) = line(&logs(x, "x")?, &logs(y, "y")?)?;
            (Shape::Power(a.exp(), b), r2)
        }
        Model::Sine | Model::Logistic => measured(searched(x, y, model)?),
    };
    let r = match &shape {
        Shape::Polynomial(c) if model == Model::Linear => r2.map(|v| v.sqrt().copysign(c[1])),
        _ => None,
    };
    let turn = if degrees { 1f64.to_degrees() } else { 1.0 };
    let [expr, short] = DIGITS.map(|n| shape.text(n, turn));
    Ok(Fit { expr, short, r2, r, shape })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(v: &[f64]) -> Option<Summary> {
        Sample::of(v).map(|s| s.summary())
    }

    const REFERENCE: [(usize, f64); 6] = [(0, 0.765407506121), (13, 1.000000000000), (31, 0.702583883671), (48, 0.513753981209), (70, 0.945063914235), (96, 0.602737559586)];

    /// Values with counts are the same as writing each of them so often.
    #[test]
    fn counted_values() {
        let mut seed = 5u64;
        let mut random = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        for _ in 0..2_000 {
            let pairs: Vec<(f64, u64)> = (0..1 + random(9)).map(|_| (random(12) as f64 / 4.0, random(7))).collect();
            let long: Vec<f64> = pairs.iter().flat_map(|(v, k)| vec![*v; *k as usize]).collect();
            let (Some(short), false) = (Sample::new(pairs.clone()), long.is_empty()) else {
                assert!(long.is_empty() && Sample::new(pairs).is_none());
                continue;
            };
            let s = short.summary();
            // By the definitions, from the sorted list.
            let mut all = long.clone();
            all.sort_by(f64::total_cmp);
            let n = all.len();
            assert_eq!((s.n, s.min, s.max), (n as u64, all[0], all[n - 1]));
            assert_eq!(s.median, median(&all));
            if n > 1 {
                assert_eq!((s.q1, s.q3), (median(&all[..n / 2]), median(&all[n - n / 2..])));
                let sd = variance(&all, 1).unwrap().sqrt();
                assert!((s.sample_sd.unwrap() - sd).abs() < 1e-12);
            }
            assert!((s.mean - mean(&all)).abs() < 1e-12);
            assert_eq!(histogram(&short, &s).counts.iter().sum::<u64>(), n as u64);
        }
        // Far too many to write down.
        let many = Sample::new([(1.0, 1_000_000_000_000), (2.0, 1_000_000_000_000), (9.0, 1)]).unwrap();
        let s = many.summary();
        assert_eq!((s.median, s.q1, s.q3), (1.0 + 1.0, 1.0, 2.0));
        assert_eq!(box_plot(&many, &s).outliers, [9.0]);
    }

    #[test]
    fn violins() {
        let few: Vec<f64> = (0..19).map(f64::from).collect();
        let shape = |v: &[f64]| {
            let s = Sample::of(v).unwrap();
            s.violin(&s.summary())
        };
        assert_eq!(shape(&few), None);
        assert_eq!(shape(&[3.0; 50]), None, "no width");
        // The same numbers as scipy's gaussian_kde with this bandwidth.
        let v: Vec<f64> = (0..40).map(|k| f64::from((k * k) % 23) + if k % 2 == 0 { 0.0 } else { 30.0 }).collect();
        let violin = shape(&v).unwrap();
        assert!(violin.iter().all(|p| (0.0..=1.0).contains(&p[1])));
        assert_eq!(violin.iter().filter(|p| p[1] == 1.0).count(), 1);
        for (k, expected) in REFERENCE {
            assert!((violin[k][1] - expected).abs() < 1e-9, "{k}: {} {expected}", violin[k][1]);
        }
        // Most equal, so that the box has no width.
        let mut flat = vec![5.0; 30];
        flat.extend([1.0, 9.0]);
        assert!(shape(&flat).is_some());
    }
    use crate::eval::{compile, Curve, Definitions};

    #[test]
    fn quartiles_follow_the_ti_method() {
        let q = |v: &[f64]| summary(v).map(|s| (s.q1, s.median, s.q3)).unwrap();
        assert_eq!(q(&[1.0, 2.0, 3.0, 4.0]), (1.5, 2.5, 3.5));
        assert_eq!(q(&[5.0, 1.0, 4.0, 2.0, 3.0]), (1.5, 3.0, 4.5));
        assert_eq!(q(&[7.0]), (7.0, 7.0, 7.0));
        assert_eq!(q(&[1.0, 3.0]), (1.0, 2.0, 3.0));
        assert!(summary(&[]).is_none());
        assert_eq!(summary(&[4.0]).unwrap().sample_sd, None);
    }

    #[test]
    fn deviations_survive_large_values() {
        let v = [1e9 + 4.0, 1e9 + 7.0, 1e9 + 13.0, 1e9 + 16.0];
        assert!((variance(&v, 1).unwrap() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn box_plots_separate_outliers() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 30.0];
        let b = box_plot(&Sample::of(&v).unwrap(), &summary(&v).unwrap());
        assert_eq!((b.low, b.high, b.outliers), (1.0, 7.0, vec![30.0]));
    }

    #[test]
    fn histograms_count_every_value_once() {
        let v: Vec<f64> = (0..=10).map(|i| i as f64 / 10.0).collect();
        let h = histogram(&Sample::of(&v).unwrap(), &summary(&v).unwrap());
        assert_eq!((h.start, h.width), (0.0, 0.2));
        assert_eq!(h.counts, [2, 2, 2, 2, 2, 1]);
        for v in [vec![5.0; 4], vec![-3.0, 1e6], vec![0.001, 0.0011, 0.0019], vec![-1.5, -0.2, 0.0, 7.0]] {
            let h = histogram(&Sample::of(&v).unwrap(), &summary(&v).unwrap());
            assert_eq!(h.counts.iter().sum::<u64>(), v.len() as u64, "{v:?}");
            assert!(h.counts.len() < 20, "{v:?}: {h:?}");
        }
    }

    #[test]
    fn fits_recover_their_own_curves() {
        let years: Vec<f64> = (0..12).map(|i| 2015.0 + i as f64).collect();
        let small: Vec<f64> = (1..12).map(|i| i as f64 / 2.0).collect();
        for (model, x, curve) in [
            (Model::Linear, &years, "3*x-6000"),
            (Model::Quadratic, &years, "0.5*x^2-2000*x+12"),
            (Model::Cubic, &small, "x^3-2*x^2+0.5*x-7"),
            (Model::Exponential, &small, "3*1.7^x"),
            (Model::Logarithmic, &small, "2-5*ln(x)"),
            (Model::Power, &small, "4*x^(-1.5)"),
            (Model::Linear, &small, "5"),
            (Model::Sine, &small, "3*sin(1.3*x-2)+10"),
            (Model::Sine, &years, "40*sin(0.9*x+1)-7"),
            (Model::Logistic, &small, "50/(1+e^(-1.4*(x-2)))"),
            (Model::Logistic, &years, "8000/(1+e^(0.6*(x-2021)))"),
        ] {
            let f = compile(curve, &Definitions::new()).unwrap();
            let y: Vec<f64> = x.iter().map(|x| f.value(*x)).collect();
            let found = fit(x, &y, model).unwrap();
            let g = compile(&found.expr, &Definitions::new()).unwrap();
            for (x, y) in x.iter().zip(&y) {
                let error = (g.value(*x) - y).abs();
                assert!(error < 1e-6 * (1.0 + y.abs()), "{curve} -> {} at {x}: {error}", found.expr);
            }
            assert!(found.r2.is_none_or(|r| r > 1.0 - 1e-9), "{curve}: {:?}", found.r2);
        }
    }

    #[test]
    fn impossible_fits_explain_why() {
        assert!(fit(&[1.0, 1.0], &[2.0, 3.0], Model::Linear).is_err());
        assert!(fit(&[1.0, 2.0], &[2.0, 3.0], Model::Quadratic).is_err());
        assert!(fit(&[1.0, 2.0], &[-2.0, 3.0], Model::Exponential).unwrap_err().contains('y'));
        assert!(fit(&[0.0, 2.0], &[2.0, 3.0], Model::Power).unwrap_err().contains('x'));
        assert!(fit(&[], &[], Model::Linear).is_err());
        assert_eq!(fit(&[1.0, 2.0, 3.0], &[6.0, 4.0, 2.0], Model::Linear).unwrap().r, Some(-1.0));
    }
}
