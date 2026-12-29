//! Probability distributions.

use libm::lgamma;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Normal,
    Student,
    ChiSquare,
    F,
    Exponential,
    Binomial,
    Poisson,
    Geometric,
}

/// A distribution with sensible parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Distribution {
    pub family: Family,
    a: f64,
    b: f64,
}

/// The probabilities of at most and of more than a value. Both are kept,
/// because `1 - p` loses everything that matters when `p` is close to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tails {
    pub left: f64,
    pub right: f64,
}

impl Tails {
    fn left(p: f64) -> Self {
        Self { left: p, right: 1.0 - p }
    }
    fn right(q: f64) -> Self {
        Self { left: 1.0 - q, right: q }
    }
    fn swap(self) -> Self {
        Self { left: self.right, right: self.left }
    }
}

/// Regularized incomplete gamma function of `a` at `x`.
fn gamma_tails(a: f64, x: f64) -> Tails {
    if x <= 0.0 {
        return Tails::left(0.0);
    }
    if x.is_infinite() {
        return Tails::right(0.0);
    }
    let factor = (a * x.ln() - x - lgamma(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut sum, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..100_000 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term < sum * 1e-17 {
                break;
            }
        }
        return Tails::left((sum * factor).min(1.0));
    }
    // Lentz's method for the continued fraction.
    let tiny = 1e-300;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / tiny;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..100_000 {
        let i = i as f64;
        let an = -i * (i - a);
        b += 2.0;
        d = an * d + b;
        d = 1.0 / if d.abs() < tiny { tiny } else { d };
        c = b + an / c;
        c = if c.abs() < tiny { tiny } else { c };
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-16 {
            break;
        }
    }
    Tails::right((h * factor).min(1.0))
}

/// Regularized incomplete beta function of `a`, `b` at `x`; `y` is `1 - x`.
fn beta_tails(a: f64, b: f64, x: f64, y: f64) -> Tails {
    if x <= 0.0 {
        return Tails::left(0.0);
    }
    if y <= 0.0 {
        return Tails::right(0.0);
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return beta_tails(b, a, y, x).swap();
    }
    let factor = (lgamma(a + b) - lgamma(a) - lgamma(b) + a * x.ln() + b * y.ln()).exp();
    let tiny = 1e-300;
    let fix = |v: f64| if v.abs() < tiny { tiny } else { v };
    let mut c = 1.0;
    let mut d = 1.0 / fix(1.0 - (a + b) * x / (a + 1.0));
    let mut h = d;
    for m in 1..100_000 {
        let m = m as f64;
        let even = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / fix(1.0 + even * d);
        c = fix(1.0 + even / c);
        h *= d * c;
        let odd = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / fix(1.0 + odd * d);
        c = fix(1.0 + odd / c);
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-16 {
            break;
        }
    }
    Tails::left((factor * h / a).min(1.0))
}

impl Family {
    pub fn parameters(self) -> &'static [&'static str] {
        match self {
            Self::Normal => &["μ", "σ"],
            Self::Student | Self::ChiSquare => &["df"],
            Self::F => &["df₁", "df₂"],
            Self::Exponential | Self::Poisson => &["λ"],
            Self::Binomial => &["n", "p"],
            Self::Geometric => &["p"],
        }
    }

    /// Only whole numbers happen.
    pub fn is_discrete(self) -> bool {
        matches!(self, Self::Binomial | Self::Poisson | Self::Geometric)
    }
}

impl Distribution {
    pub fn new(family: Family, parameters: &[f64]) -> Result<Self, String> {
        let names = family.parameters();
        if parameters.len() != names.len() || parameters.iter().any(|p| !p.is_finite()) {
            return Err(format!("This distribution needs {}", names.join(" and ")));
        }
        let (a, b) = (parameters[0], parameters.get(1).copied().unwrap_or(0.0));
        let large = 1e9;
        let positive = |v: f64, name: &str| {
            if v > 0.0 && v <= large { Ok(()) } else { Err(format!("{name} has to be more than 0, and at most 10⁹")) }
        };
        match family {
            Family::Normal => {
                if !(b > 0.0) {
                    return Err("σ has to be more than 0".into());
                }
            }
            Family::Student | Family::ChiSquare => positive(a, "df")?,
            Family::F => {
                positive(a, "df₁")?;
                positive(b, "df₂")?;
            }
            Family::Exponential | Family::Poisson => positive(a, "λ")?,
            Family::Binomial => {
                if a.fract() != 0.0 || !(1.0..=large).contains(&a) {
                    return Err("n has to be a whole number from 1 to 10⁹".into());
                }
                if !(0.0..=1.0).contains(&b) {
                    return Err("p has to be from 0 to 1".into());
                }
            }
            Family::Geometric => {
                if !(a > 0.0 && a <= 1.0) {
                    return Err("p has to be more than 0, and at most 1".into());
                }
            }
        }
        Ok(Self { family, a, b })
    }

    /// P(X ≤ x) and P(X > x).
    pub fn tails(&self, x: f64) -> Tails {
        let (a, b) = (self.a, self.b);
        match self.family {
            Family::Normal => {
                let z = (x - a) / b / std::f64::consts::SQRT_2;
                Tails { left: libm::erfc(-z) / 2.0, right: libm::erfc(z) / 2.0 }
            }
            Family::Student => {
                if x.is_infinite() {
                    return Tails::left(if x > 0.0 { 1.0 } else { 0.0 });
                }
                let square = x * x;
                let far = beta_tails(a / 2.0, 0.5, a / (a + square), square / (a + square)).left / 2.0;
                if x > 0.0 { Tails::right(far) } else { Tails::left(far) }
            }
            Family::ChiSquare => gamma_tails(a / 2.0, x / 2.0),
            Family::F => {
                if x <= 0.0 {
                    return Tails::left(0.0);
                }
                if x.is_infinite() {
                    return Tails::right(0.0);
                }
                let all = a * x + b;
                beta_tails(a / 2.0, b / 2.0, a * x / all, b / all)
            }
            Family::Exponential => {
                let x = x.max(0.0);
                Tails { left: -(-a * x).exp_m1(), right: (-a * x).exp() }
            }
            Family::Binomial => {
                let k = x.floor();
                if k < 0.0 {
                    Tails::left(0.0)
                } else if k >= a {
                    Tails::right(0.0)
                } else {
                    beta_tails(k + 1.0, a - k, b, 1.0 - b).swap()
                }
            }
            Family::Poisson => {
                let k = x.floor();
                if k < 0.0 { Tails::left(0.0) } else { gamma_tails(k + 1.0, a).swap() }
            }
            Family::Geometric => {
                let k = x.floor().max(0.0);
                if a == 1.0 {
                    return Tails::left(if k >= 1.0 { 1.0 } else { 0.0 });
                }
                let log = k * (-a).ln_1p();
                Tails { left: -log.exp_m1(), right: log.exp() }
            }
        }
    }

    /// The density, or the probability of a whole number.
    pub fn density(&self, x: f64) -> f64 {
        let (a, b) = (self.a, self.b);
        let choose = |n: f64, k: f64| lgamma(n + 1.0) - lgamma(k + 1.0) - lgamma(n - k + 1.0);
        // x ln y, where nothing happens for x = 0.
        let xln = |x: f64, y: f64| if x == 0.0 { 0.0 } else { x * y.ln() };
        if self.family.is_discrete() && x.fract() != 0.0 {
            return 0.0;
        }
        match self.family {
            Family::Normal => (-((x - a) / b).powi(2) / 2.0).exp() / (b * std::f64::consts::TAU.sqrt()),
            Family::Student => {
                let front = lgamma((a + 1.0) / 2.0) - lgamma(a / 2.0) - (a * std::f64::consts::PI).ln() / 2.0;
                (front - (a + 1.0) / 2.0 * (x * x / a).ln_1p()).exp()
            }
            _ if x < 0.0 => 0.0,
            Family::ChiSquare => {
                let k = a / 2.0;
                (xln(k - 1.0, x) - x / 2.0 - k * 2f64.ln() - lgamma(k)).exp()
            }
            Family::F => {
                let (p, q) = (a / 2.0, b / 2.0);
                let front = lgamma(p + q) - lgamma(p) - lgamma(q) + p * (a / b).ln();
                (front + xln(p - 1.0, x) - (p + q) * (a * x / b).ln_1p()).exp()
            }
            Family::Exponential => a * (-a * x).exp(),
            Family::Binomial if x > a => 0.0,
            Family::Binomial => (choose(a, x) + xln(x, b) + xln(a - x, 1.0 - b)).exp(),
            Family::Poisson => (xln(x, a) - a - lgamma(x + 1.0)).exp(),
            Family::Geometric if x < 1.0 => 0.0,
            Family::Geometric => (a.ln() + xln(x - 1.0, 1.0 - a)).exp(),
        }
    }

    /// P(from ≤ X ≤ to); infinite ends are fine.
    pub fn between(&self, from: f64, to: f64) -> f64 {
        if from > to {
            return 0.0;
        }
        let low = if self.family.is_discrete() { self.tails(from.ceil() - 1.0) } else { self.tails(from) };
        let high = self.tails(to);
        // On the right side, the right tails are the small, exact ones.
        let p = if low.left > 0.5 { low.right - high.right } else { high.left - low.left };
        p.clamp(0.0, 1.0)
    }

    /// The value with this probability to its left. For whole numbers, the
    /// smallest one with at least that.
    pub fn quantile(&self, wanted: Tails) -> f64 {
        let enough = |x: f64| {
            let t = self.tails(x);
            if wanted.left <= 0.5 { t.left >= wanted.left } else { t.right <= wanted.right }
        };
        let step = if self.family == Family::Normal { self.b } else { 1.0 };
        let start = if self.family == Family::Normal { self.a } else { 0.0 };
        let (mut low, mut high) = (start - step, start + step);
        let lowest = match self.family {
            Family::Normal | Family::Student => f64::NEG_INFINITY,
            Family::Geometric => 1.0,
            _ => 0.0,
        };
        if wanted.left <= 0.0 {
            return lowest;
        }
        if wanted.right <= 0.0 {
            return if self.family == Family::Binomial { self.a } else { f64::INFINITY };
        }
        let mut size = step;
        for _ in 0..1100 {
            if enough(high) {
                break;
            }
            size *= 2.0;
            low = high;
            high += size;
        }
        size = step;
        for _ in 0..1100 {
            if low < lowest || !enough(low) {
                break;
            }
            size *= 2.0;
            high = low;
            low -= size;
        }
        for _ in 0..200 {
            let m = low + (high - low) / 2.0;
            if m <= low || m >= high {
                break;
            }
            if enough(m) { high = m } else { low = m }
        }
        if self.family.is_discrete() {
            let k = high.round().max(lowest);
            return if enough(k) { k } else { k + 1.0 };
        }
        high.max(lowest)
    }

    pub fn mean(&self) -> Option<f64> {
        let (a, b) = (self.a, self.b);
        match self.family {
            Family::Normal | Family::ChiSquare | Family::Poisson => Some(a),
            Family::Student => (a > 1.0).then_some(0.0),
            Family::F => (b > 2.0).then(|| b / (b - 2.0)),
            Family::Exponential | Family::Geometric => Some(1.0 / a),
            Family::Binomial => Some(a * b),
        }
    }

    pub fn sd(&self) -> Option<f64> {
        let (a, b) = (self.a, self.b);
        match self.family {
            Family::Normal => Some(b),
            Family::ChiSquare => Some((2.0 * a).sqrt()),
            Family::Poisson => Some(a.sqrt()),
            Family::Student => (a > 2.0).then(|| (a / (a - 2.0)).sqrt()),
            Family::F => (b > 4.0).then(|| {
                b / (b - 2.0) * (2.0 * (a + b - 2.0) / (a * (b - 4.0))).sqrt()
            }),
            Family::Exponential => Some(1.0 / a),
            Family::Geometric => Some((1.0 - a).sqrt() / a),
            Family::Binomial => Some((a * b * (1.0 - b)).sqrt()),
        }
    }

    /// What to draw: from where to where, the points, and how high.
    pub fn picture(&self) -> Picture {
        let edge = if self.family == Family::F { 0.01 } else { 0.0005 };
        let low = self.quantile(Tails::left(edge));
        let high = self.quantile(Tails::right(edge));
        let points: Vec<(f64, f64)> = if self.family.is_discrete() {
            // Very wide ones are drawn like curves.
            let step = ((high - low) / 400.0).ceil().max(1.0);
            let n = ((high - low) / step) as usize;
            (0..=n).map(|i| low + step * i as f64).map(|k| (k, self.density(k))).collect()
        } else {
            let starts = !matches!(self.family, Family::Normal | Family::Student);
            let low = if starts { 0.0 } else { low };
            (0..=300).map(|i| low + (high - low) * i as f64 / 300.0).map(|x| (x, self.density(x))).collect()
        };
        // Some densities are infinite at 0.
        let usual = self.quantile(Tails::left(0.05));
        let top = points.iter().filter(|p| p.0 >= usual).map(|p| p.1).fold(self.density(usual), f64::max);
        Picture { from: points[0].0, to: points[points.len() - 1].0, top, points }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picture {
    pub from: f64,
    pub to: f64,
    pub top: f64,
    pub points: Vec<(f64, f64)>,
}

/// Which way results count as extreme.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Both,
    Less,
    Greater,
}

/// One end each; `None` is infinity.
pub type Area = (Option<f64>, Option<f64>);

impl Side {
    /// The p-value of a statistic, and the areas it consists of.
    pub fn p_value(self, d: &Distribution, statistic: f64) -> (f64, Vec<Area>) {
        let t = d.tails(statistic);
        match self {
            Self::Less => (t.left, vec![(None, Some(statistic))]),
            Self::Greater => (t.right, vec![(Some(statistic), None)]),
            // Only for symmetric distributions.
            Self::Both => {
                let far = statistic.abs();
                ((2.0 * t.left.min(t.right)).min(1.0), vec![(None, Some(-far)), (Some(far), None)])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(f: Family, p: &[f64]) -> Distribution {
        Distribution::new(f, p).unwrap()
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 2e-10 * b.abs().max(1e-300), "{a} is not {b}");
    }

    include!("chance_reference.rs");

    #[test]
    fn agrees_with_scipy() {
        for &(family, a, b, x, left, right, density) in REFERENCE {
            let all = [a, b];
            let d = d(family, &all[..family.parameters().len()]);
            let t = d.tails(x);
            close(t.left, left);
            close(t.right, right);
            close(d.density(x), density);
        }
    }

    #[test]
    fn quantiles_turn_around() {
        for &(family, a, b, x, ..) in REFERENCE {
            let all = [a, b];
            let d = d(family, &all[..family.parameters().len()]);
            let t = d.tails(x);
            if t.left < 1e-9 || t.right < 1e-9 {
                continue;
            }
            let back = d.quantile(t);
            assert!((back - x).abs() < 1e-6 * x.abs().max(1.0), "{family:?} {a} {b}: {back} is not {x}");
        }
        assert_eq!(d(Family::Binomial, &[10.0, 0.5]).quantile(Tails::left(0.5)), 5.0);
        assert_eq!(d(Family::Poisson, &[3.0]).quantile(Tails::left(0.01)), 0.0);
    }

    #[test]
    fn whole_numbers_include_both_ends() {
        let dice = d(Family::Binomial, &[10.0, 1.0 / 6.0]);
        close(dice.between(2.0, 2.0), dice.density(2.0));
        close(dice.between(1.5, 3.9), dice.density(2.0) + dice.density(3.0));
        close(dice.between(f64::NEG_INFINITY, f64::INFINITY), 1.0);
        assert_eq!(dice.between(3.0, 2.0), 0.0);
        let far = d(Family::Normal, &[0.0, 1.0]).between(10.0, 11.0);
        close(far, 7.619853024160525e-24 - 1.910659574498664e-28);
        close(d(Family::Binomial, &[5.0, 0.0]).density(0.0), 1.0);
        close(d(Family::Binomial, &[5.0, 1.0]).between(5.0, 5.0), 1.0);
    }

    #[test]
    fn pictures_are_finite() {
        for (f, p) in [
            (Family::Normal, vec![5.0, 0.1]),
            (Family::Student, vec![1.0]),
            (Family::ChiSquare, vec![1.0]),
            (Family::F, vec![1.0, 1.0]),
            (Family::Exponential, vec![0.001]),
            (Family::Binomial, vec![1e6, 0.5]),
            (Family::Poisson, vec![0.1]),
            (Family::Geometric, vec![1.0]),
        ] {
            let p = d(f, &p).picture();
            assert!(p.top.is_finite() && p.top > 0.0 && p.from.is_finite() && p.to.is_finite(), "{f:?} {p:?}");
            assert!(p.points.len() < 500);
        }
        for bad in [[0.0, 0.0], [0.0, -1.0], [f64::NAN, 1.0]] {
            assert!(Distribution::new(Family::Normal, &bad).is_err());
        }
        assert!(Distribution::new(Family::Binomial, &[2.5, 0.5]).is_err());
    }
}
