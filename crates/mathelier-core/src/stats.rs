//! Descriptive statistics, regressions and the numbers behind the charts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub n: usize,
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

/// The quartiles are the medians of the lower and upper half, without the
/// middle value when n is odd. This is the method on TI calculators.
pub fn summary(v: &[f64]) -> Option<Summary> {
    if v.is_empty() {
        return None;
    }
    let s = sorted(v);
    let n = s.len();
    let half = n / 2;
    let (q1, q3) = if n == 1 { (s[0], s[0]) } else { (middle(&s[..half]), middle(&s[n - half..])) };
    Some(Summary {
        n,
        sum: v.iter().sum(),
        mean: mean(v),
        sample_sd: variance(v, 1).map(f64::sqrt),
        population_sd: variance(v, 0).expect("not empty").sqrt(),
        min: s[0],
        q1,
        median: middle(&s),
        q3,
        max: s[n - 1],
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoxPlot {
    /// Furthest values within 1.5 times the box length from the box.
    pub low: f64,
    pub high: f64,
    pub outliers: Vec<f64>,
}

pub fn box_plot(v: &[f64], s: &Summary) -> BoxPlot {
    let reach = 1.5 * (s.q3 - s.q1);
    let inside = |x: &f64| *x >= s.q1 - reach && *x <= s.q3 + reach;
    let within = || v.iter().copied().filter(inside);
    BoxPlot {
        low: within().fold(s.q1, f64::min),
        high: within().fold(s.q3, f64::max),
        outliers: sorted(v).into_iter().filter(|x| !inside(x)).collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Histogram {
    pub start: f64,
    pub width: f64,
    pub counts: Vec<usize>,
}

/// Bars with round limits, about as many as Sturges' rule suggests. A value on
/// a limit counts in the bar to its right.
pub fn histogram(v: &[f64], s: &Summary) -> Histogram {
    let range = s.max - s.min;
    if range <= 1e-12 * s.max.abs().max(s.min.abs()) {
        let width = 1.0;
        return Histogram { start: s.min - width / 2.0, width, counts: vec![v.len()] };
    }
    let bars = (s.n as f64).log2().ceil() + 1.0;
    let rough = range / bars;
    let power = 10f64.powf(rough.log10().floor());
    let lead = rough / power;
    let width = power * if lead <= 1.0 { 1.0 } else if lead <= 2.0 { 2.0 } else if lead <= 5.0 { 5.0 } else { 10.0 };
    // A little tolerance, so 0.3 falls in the bar that starts at 0.3.
    let slot = |x: f64| (x / width + 1e-9).floor();
    let first = slot(s.min);
    let mut counts = vec![0; (slot(s.max) - first) as usize + 1];
    for x in v {
        counts[(slot(*x) - first) as usize] += 1;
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
}

/// Coefficients of the least-squares polynomial, constant first.
fn polynomial(x: &[f64], y: &[f64], degree: usize) -> Result<Vec<f64>, String> {
    let mut distinct = sorted(x);
    distinct.dedup();
    if distinct.len() <= degree {
        return Err(format!("Needs at least {} different x values", degree + 1));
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
            return Err("The data doesn't determine this curve".into());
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
        return Err(format!("Needs {axis} values above 0"));
    }
    Ok(v.iter().map(|v| v.ln()).collect())
}

pub fn fit(x: &[f64], y: &[f64], model: Model) -> Result<Fit, String> {
    let line = |x: &[f64], y: &[f64]| -> Result<(f64, f64, Option<f64>), String> {
        let c = polynomial(x, y, 1)?;
        let r2 = r_squared(x, y, |x| c[0] + c[1] * x);
        Ok((c[0], c[1], r2))
    };
    let degree = match model {
        Model::Linear => 1,
        Model::Quadratic => 2,
        Model::Cubic => 3,
        Model::Exponential => {
            let (a, b, r2) = line(x, &logs(y, "y")?)?;
            let [expr, short] = DIGITS.map(|n| format!("{}*{}^x", number(a.exp(), n), number(b.exp(), n)));
            return Ok(Fit { expr, short, r2, r: None });
        }
        Model::Logarithmic => {
            let (a, b, r2) = line(&logs(x, "x")?, y)?;
            let sign = if b < 0.0 { "-" } else { "+" };
            let [expr, short] = DIGITS.map(|n| format!("{}{sign}{}*ln(x)", number(a, n), number(b.abs(), n)));
            return Ok(Fit { expr, short, r2, r: None });
        }
        Model::Power => {
            let (a, b, r2) = line(&logs(x, "x")?, &logs(y, "y")?)?;
            let [expr, short] = DIGITS.map(|n| format!("{}*x^({})", number(a.exp(), n), number(b, n)));
            return Ok(Fit { expr, short, r2, r: None });
        }
    };
    let c = polynomial(x, y, degree)?;
    let r2 = r_squared(x, y, |x| c.iter().rev().fold(0.0, |sum, c| sum * x + c));
    let r = (degree == 1).then(|| r2.map(|v| v.sqrt().copysign(c[1]))).flatten();
    let [expr, short] = DIGITS.map(|n| polynomial_text(&c, n));
    Ok(Fit { expr, short, r2, r })
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let b = box_plot(&v, &summary(&v).unwrap());
        assert_eq!((b.low, b.high, b.outliers), (1.0, 7.0, vec![30.0]));
    }

    #[test]
    fn histograms_count_every_value_once() {
        let v: Vec<f64> = (0..=10).map(|i| i as f64 / 10.0).collect();
        let h = histogram(&v, &summary(&v).unwrap());
        assert_eq!((h.start, h.width), (0.0, 0.2));
        assert_eq!(h.counts, [2, 2, 2, 2, 2, 1]);
        for v in [vec![5.0; 4], vec![-3.0, 1e6], vec![0.001, 0.0011, 0.0019], vec![-1.5, -0.2, 0.0, 7.0]] {
            let h = histogram(&v, &summary(&v).unwrap());
            assert_eq!(h.counts.iter().sum::<usize>(), v.len(), "{v:?}");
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
