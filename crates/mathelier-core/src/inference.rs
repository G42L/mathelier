//! Hypothesis tests with their confidence intervals.

use crate::words::word;
use crate::chance::{Area, Distribution, Family, Side, Tails};
use crate::document::format_number;
use crate::stats::{mean, variance};

/// What a test needs to know about measured values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub n: f64,
    pub mean: f64,
    pub sd: f64,
}

impl Sample {
    pub fn of(v: &[f64]) -> Result<Self, String> {
        let square = variance(v, 1).ok_or_else(|| tr!("A sample needs at least two numbers"))?;
        Ok(Self { n: v.len() as f64, mean: mean(v), sd: square.sqrt() })
    }

    pub fn checked(self) -> Result<Self, String> {
        if self.n.fract() != 0.0 || !(self.n >= 2.0) {
            return Err(tr!("n has to be a whole number of at least 2"));
        }
        if !(self.sd >= 0.0 && self.sd.is_finite() && self.mean.is_finite()) {
            return Err(tr!("The standard deviation can't be negative"));
        }
        Ok(self)
    }
}

/// How often something happened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Count {
    pub hits: f64,
    pub n: f64,
}

impl Count {
    pub fn checked(self) -> Result<Self, String> {
        let whole = |v: f64| v.fract() == 0.0 && v >= 0.0;
        if !whole(self.hits) || !whole(self.n) || self.n < 1.0 || self.hits > self.n {
            return Err(tr!("Successes and trials have to be whole numbers, with at most as many successes as trials"));
        }
        Ok(self)
    }
    fn part(self) -> f64 {
        self.hits / self.n
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    /// Names and values to read.
    pub lines: Vec<(String, f64)>,
    /// What the interval is about, and its ends.
    pub interval: Option<(String, f64, f64)>,
    pub distribution: Distribution,
    pub statistic: f64,
    pub p: f64,
    pub areas: Vec<Area>,
    /// What people should know before they trust this.
    pub warning: Option<String>,
}

const SAME: &str = word("All values are the same, so there is nothing to test");

/// A statistic that measures an estimate in standard errors.
struct Measured {
    symbol: &'static str,
    about: &'static str,
    estimate: f64,
    supposed: f64,
    /// Assuming the hypothesis; and for the interval, without it.
    errors: (f64, f64),
    distribution: Distribution,
}

fn judge(m: Measured, side: Side, level: f64) -> Result<Findings, String> {
    if !(level > 0.0 && level < 1.0) {
        return Err(tr!("The confidence level has to be between 0 and 100 %"));
    }
    if !(m.errors.0 > 0.0) {
        return Err(tr!(SAME));
    }
    let statistic = (m.estimate - m.supposed) / m.errors.0;
    let (p, areas) = side.p_value(&m.distribution, statistic);
    let tail = (1.0 - level) / 2.0;
    let wide = m.distribution.quantile(Tails { left: 1.0 - tail, right: tail }) * m.errors.1;
    Ok(Findings {
        lines: vec![(tr!(m.about), m.estimate), (m.symbol.into(), statistic)],
        interval: Some((tr!(m.about), m.estimate - wide, m.estimate + wide)),
        distribution: m.distribution,
        statistic,
        p,
        areas,
        warning: None,
    })
}

fn student(df: f64) -> Result<Distribution, String> {
    Distribution::new(Family::Student, &[df])
}

fn normal() -> Distribution {
    Distribution::new(Family::Normal, &[0.0, 1.0]).expect("valid")
}

/// Whether the mean is `supposed`. With a known `sigma`, a z-test.
pub fn one_mean(s: Sample, supposed: f64, sigma: Option<f64>, side: Side, level: f64) -> Result<Findings, String> {
    let error = sigma.unwrap_or(s.sd) / s.n.sqrt();
    if sigma.is_some_and(|v| !(v > 0.0)) {
        return Err(tr!("σ has to be more than 0"));
    }
    let distribution = if sigma.is_some() { normal() } else { student(s.n - 1.0)? };
    let symbol = if sigma.is_some() { "z" } else { "t" };
    let mut f = judge(
        Measured { symbol, about: word("Mean"), estimate: s.mean, supposed, errors: (error, error), distribution },
        side,
        level,
    )?;
    f.lines.insert(1, (tr!("Standard error"), error));
    if sigma.is_none() {
        f.lines.push((tr!("Degrees of freedom"), s.n - 1.0));
    }
    Ok(f)
}

/// Whether two means differ; the spreads may differ too (Welch).
pub fn two_means(a: Sample, b: Sample, supposed: f64, side: Side, level: f64) -> Result<Findings, String> {
    let (va, vb) = (a.sd * a.sd / a.n, b.sd * b.sd / b.n);
    let error = (va + vb).sqrt();
    if !(error > 0.0) {
        return Err(tr!(SAME));
    }
    let df = (va + vb).powi(2) / (va * va / (a.n - 1.0) + vb * vb / (b.n - 1.0));
    let mut f = judge(
        Measured {
            symbol: "t",
            about: word("Difference of the means"),
            estimate: a.mean - b.mean,
            supposed,
            errors: (error, error),
            distribution: student(df)?,
        },
        side,
        level,
    )?;
    f.lines.insert(1, (tr!("Standard error"), error));
    f.lines.push((tr!("Degrees of freedom"), df));
    Ok(f)
}

/// The same people or things measured twice.
pub fn paired(pairs: &[(f64, f64)], supposed: f64, side: Side, level: f64) -> Result<Findings, String> {
    let differences: Vec<f64> = pairs.iter().map(|(a, b)| a - b).collect();
    let mut f = one_mean(Sample::of(&differences)?, supposed, None, side, level)?;
    f.lines[0].0 = tr!("Mean difference");
    if let Some(i) = &mut f.interval {
        i.0 = tr!("Mean difference");
    }
    Ok(f)
}

fn few(counts: &[f64]) -> Option<String> {
    counts.iter().any(|c| *c < 5.0).then(|| tr!("Fewer than 5 of a kind are expected, so this is only a rough estimate."))
}

pub fn one_proportion(c: Count, supposed: f64, side: Side, level: f64) -> Result<Findings, String> {
    if !(supposed > 0.0 && supposed < 1.0) {
        return Err(tr!("The supposed proportion has to be between 0 and 1"));
    }
    let p = c.part();
    let error = |p: f64| (p * (1.0 - p) / c.n).sqrt();
    let mut f = judge(
        Measured {
            symbol: "z", about: word("Proportion"), estimate: p, supposed,
            errors: (error(supposed), 0.0), distribution: normal(),
        },
        side,
        level,
    )?;
    // Wilson's interval stays between 0 and 1 and also works for small n.
    let z = normal().quantile(Tails { left: (1.0 + level) / 2.0, right: (1.0 - level) / 2.0 });
    let zz = z * z / c.n;
    let middle = (p + zz / 2.0) / (1.0 + zz);
    let wide = z / (1.0 + zz) * (p * (1.0 - p) / c.n + zz / (4.0 * c.n)).sqrt();
    f.interval = Some((tr!("Proportion"), (middle - wide).max(0.0), (middle + wide).min(1.0)));
    f.warning = few(&[c.n * supposed, c.n * (1.0 - supposed)]);
    Ok(f)
}

pub fn two_proportions(a: Count, b: Count, side: Side, level: f64) -> Result<Findings, String> {
    let (p, q) = (a.part(), b.part());
    let both = (a.hits + b.hits) / (a.n + b.n);
    let pooled = (both * (1.0 - both) * (1.0 / a.n + 1.0 / b.n)).sqrt();
    let apart = (p * (1.0 - p) / a.n + q * (1.0 - q) / b.n).sqrt();
    let mut f = judge(
        Measured {
            symbol: "z", about: word("Difference of the proportions"), estimate: p - q, supposed: 0.0,
            errors: (pooled, apart), distribution: normal(),
        },
        side,
        level,
    )?;
    f.warning = few(&[a.n * both, a.n * (1.0 - both), b.n * both, b.n * (1.0 - both)]);
    Ok(f)
}

fn chi_square(cells: impl Iterator<Item = (f64, f64)>, df: f64) -> Result<Findings, String> {
    let cells: Vec<(f64, f64)> = cells.collect();
    if cells.iter().any(|(seen, expected)| !(*seen >= 0.0) || !(*expected > 0.0)) {
        return Err(tr!("Counts can't be negative, and every expected count has to be more than 0"));
    }
    if df < 1.0 {
        return Err(tr!("This test needs at least two rows"));
    }
    let statistic = cells.iter().map(|(seen, expected)| (seen - expected).powi(2) / expected).sum();
    let distribution = Distribution::new(Family::ChiSquare, &[df])?;
    let (p, areas) = Side::Greater.p_value(&distribution, statistic);
    let expected: Vec<f64> = cells.iter().map(|c| c.1).collect();
    Ok(Findings {
        lines: vec![("χ²".into(), statistic), (tr!("Degrees of freedom"), df)],
        interval: None,
        distribution,
        statistic,
        p,
        areas,
        warning: few(&expected),
    })
}

/// Whether rows and columns of a table of counts have to do with each other.
pub fn independence(columns: &[Vec<f64>]) -> Result<Findings, String> {
    let rows = columns.first().map_or(0, Vec::len);
    if columns.len() < 2 || rows < 2 || columns.iter().any(|c| c.len() != rows) {
        return Err(tr!("Choose at least two columns with the same number of rows, and at least two rows"));
    }
    let all: f64 = columns.iter().flatten().sum();
    let by_row: Vec<f64> = (0..rows).map(|r| columns.iter().map(|c| c[r]).sum()).collect();
    let cells = columns.iter().flat_map(|c| {
        let total: f64 = c.iter().sum();
        c.iter().zip(&by_row).map(move |(seen, row)| (*seen, total * row / all))
    });
    chi_square(cells, (rows as f64 - 1.0) * (columns.len() as f64 - 1.0))
}

/// Whether counts fit expected ones, which may also be proportions.
pub fn goodness(pairs: &[(f64, f64)]) -> Result<Findings, String> {
    let (seen, expected) = pairs.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    if !(expected > 0.0) {
        return Err(tr!("Choose a column with the counts and one with the expected counts or proportions"));
    }
    chi_square(pairs.iter().map(|(s, e)| (*s, e * seen / expected)), pairs.len() as f64 - 1.0)
}

/// Whether two columns have a linear relationship.
pub fn correlation(pairs: &[(f64, f64)], side: Side, level: f64) -> Result<Findings, String> {
    let n = pairs.len() as f64;
    if n < 4.0 {
        return Err(tr!("This test needs at least four pairs of numbers"));
    }
    let (x, y): (Vec<f64>, Vec<f64>) = pairs.iter().copied().unzip();
    let (mx, my) = (mean(&x), mean(&y));
    let sum = |f: &dyn Fn(f64, f64) -> f64| pairs.iter().map(|(x, y)| f(x - mx, y - my)).sum::<f64>();
    let r = sum(&|x, y| x * y) / (sum(&|x, _| x * x) * sum(&|_, y| y * y)).sqrt();
    if r.is_nan() {
        return Err(tr!(SAME));
    }
    let r = r.clamp(-1.0, 1.0);
    let statistic = r * ((n - 2.0) / ((1.0 - r) * (1.0 + r))).sqrt();
    let distribution = student(n - 2.0)?;
    let (p, areas) = side.p_value(&distribution, statistic);
    // Fisher's transformation.
    let z = normal().quantile(Tails { left: (1.0 + level) / 2.0, right: (1.0 - level) / 2.0 });
    let wide = z / (n - 3.0).sqrt();
    Ok(Findings {
        lines: vec![(tr!("Correlation r"), r), ("t".into(), statistic), (tr!("Degrees of freedom"), n - 2.0)],
        interval: Some((tr!("Correlation"), (r.atanh() - wide).tanh(), (r.atanh() + wide).tanh())),
        distribution,
        statistic,
        p,
        areas,
        warning: None,
    })
}

/// `0.0321`, or `less than 0.0001`.
pub fn p_label(p: f64) -> String {
    if p < 1e-4 { "< 0.0001".into() } else { format!("= {}", format_number(p, 4)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * b.abs().max(1e-3), "{a} is not {b}");
    }

    fn check(f: Findings, statistic: f64, p: f64, interval: Option<(f64, f64)>) {
        close(f.statistic, statistic);
        close(f.p, p);
        if let Some((low, high)) = interval {
            let i = f.interval.unwrap();
            close(i.1, low);
            close(i.2, high);
        }
    }

    const A: [f64; 8] = [5.1, 4.9, 6.2, 5.8, 5.5, 5.0, 6.1, 5.7];
    const B: [f64; 8] = [4.8, 5.0, 5.1, 5.6, 5.2, 4.7, 5.3, 5.9];

    include!("inference_reference.rs");

    #[test]
    fn impossible_input_is_explained() {
        let s = Sample::of(&[2.0, 2.0, 2.0]).unwrap();
        assert_eq!(one_mean(s, 1.0, None, Side::Both, 0.95), Err(tr!(SAME)));
        assert!(Sample::of(&[1.0]).is_err());
        assert!(Count { hits: 5.0, n: 4.0 }.checked().is_err());
        assert!(independence(&[vec![1.0, 2.0]]).is_err());
        assert!(goodness(&[(1.0, 0.0), (2.0, 1.0)]).is_err());
        assert!(one_mean(Sample::of(&A).unwrap(), 5.0, None, Side::Both, 1.0).is_err());
        assert!(one_proportion(Count { hits: 1.0, n: 6.0 }, 0.5, Side::Both, 0.95).unwrap().warning.is_some());
        let line: Vec<(f64, f64)> = (0..5).map(|i| (i as f64, 2.0 * i as f64)).collect();
        assert_eq!(correlation(&line, Side::Both, 0.95).unwrap().p, 0.0);
    }
}
