//! Loans, savings, interest rates and cash flows.
//!
//! Amounts are what people say: a loan, a payment and what is left to pay are
//! all positive, and so are deposits and savings.

use serde::Deserialize;

/// More payments than this can be calculated with, but not listed.
pub const MAX_ROWS: usize = 6_000;
const MAX_COUNT: f64 = 1e6;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// The balance is what is still owed.
    Loan,
    /// The balance is what has been saved.
    Savings,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unknown {
    /// The loan, or the savings at the start.
    Amount,
    Rate,
    Count,
    Payment,
    /// What is left to pay, or what has been saved in the end.
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub purpose: Purpose,
    pub amount: f64,
    /// Percent per year.
    pub rate: f64,
    pub count: f64,
    pub payment: f64,
    pub end: f64,
    /// Payments per year.
    pub per_year: f64,
    /// How often a year interest is added.
    pub compounds: f64,
    /// Payments at the start of each period instead of its end.
    pub early: bool,
}

/// One payment, or a year of them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Line {
    pub number: usize,
    pub payment: f64,
    pub interest: f64,
    pub balance: f64,
}

impl Plan {
    /// The interest of one payment period, from the yearly rate in percent.
    fn period_rate(&self, rate: f64) -> f64 {
        (self.compounds / self.per_year * (rate / 100.0 / self.compounds).ln_1p()).exp_m1()
    }

    fn yearly_rate(&self, period: f64) -> f64 {
        100.0 * self.compounds * (self.per_year / self.compounds * period.ln_1p()).exp_m1()
    }

    /// The balance after `n` payments is `amount*growth + sign*payment*sum`.
    fn sign(&self) -> f64 {
        if self.purpose == Purpose::Loan { -1.0 } else { 1.0 }
    }

    /// Growth over all periods, and what payments of 1 grow to.
    fn factors(&self, i: f64) -> (f64, f64) {
        let growth = self.count * i.ln_1p();
        let sum = if i == 0.0 { self.count } else { growth.exp_m1() / i };
        (growth.exp(), sum * if self.early { 1.0 + i } else { 1.0 })
    }

    /// Replaces the unknown by its value, and returns that.
    pub fn solve(&mut self, unknown: Unknown) -> Result<f64, String> {
        self.check(unknown)?;
        let s = self.sign();
        let i = self.period_rate(self.rate);
        let (growth, sum) = self.factors(i);
        let found = match unknown {
            Unknown::Amount => {
                self.amount = (self.end - s * self.payment * sum) / growth;
                self.amount
            }
            Unknown::Payment => {
                self.payment = s * (self.end - self.amount * growth) / sum;
                self.payment
            }
            Unknown::End => {
                self.end = self.amount * growth + s * self.payment * sum;
                self.end
            }
            Unknown::Count => {
                self.count = self.find_count(i)?;
                self.count
            }
            Unknown::Rate => {
                self.rate = self.find_rate()?;
                self.rate
            }
        };
        if found.is_finite() { Ok(found) } else { Err(tr!("These numbers are too large")) }
    }

    fn check(&self, unknown: Unknown) -> Result<(), String> {
        if unknown != Unknown::Count && !(self.count >= 1.0 && self.count.fract() == 0.0 && self.count <= MAX_COUNT) {
            return Err(tr!("The number of payments has to be a whole number of at least 1"));
        }
        if unknown != Unknown::Rate && !(self.rate / self.compounds > -100.0 && self.rate <= 100_000.0) {
            return Err(tr!("This interest rate isn't possible"));
        }
        for (this, value) in [
            (Unknown::Amount, self.amount),
            (Unknown::Payment, self.payment),
            (Unknown::End, self.end),
        ] {
            if this != unknown && value < 0.0 {
                return Err(tr!("Amounts can't be negative"));
            }
        }
        Ok(())
    }

    fn find_count(&self, i: f64) -> Result<f64, String> {
        let never = || match self.purpose {
            Purpose::Loan => tr!("With this payment the loan is never paid back"),
            Purpose::Savings => tr!("This amount is never reached"),
        };
        let s = self.sign();
        let n = if i == 0.0 {
            s * (self.end - self.amount) / self.payment
        } else {
            // What the balance would have to be to stay the same for ever.
            let still = -s * self.payment * if self.early { 1.0 + i } else { 1.0 } / i;
            ((self.end - still) / (self.amount - still)).ln() / i.ln_1p()
        };
        if n.is_finite() && n > 0.0 && n <= MAX_COUNT {
            // 240.00000000001 payments are 240.
            Ok(if (n - n.round()).abs() < 1e-7 * n.max(1.0) { n.round() } else { n })
        } else {
            Err(never())
        }
    }

    fn find_rate(&self) -> Result<f64, String> {
        // Divided by the growth, so that it stays small for high rates.
        let off = |i: f64| {
            let (growth, sum) = self.factors(i);
            if growth.is_infinite() {
                // The limit: payments for ever.
                let all = if self.early { 1.0 + i } else { 1.0 } / i;
                return self.amount + self.sign() * self.payment * all;
            }
            self.amount + (self.sign() * self.payment * sum - self.end) / growth
        };
        // From -20 % to 1000 % per period, closely around zero.
        let mut grid: Vec<f64> = (0..=400).map(|k| 1e-9 * 1e10f64.powf(k as f64 / 400.0)).collect();
        let below: Vec<f64> = grid.iter().rev().filter(|i| **i < 0.2).map(|i| -i).collect();
        grid = [below, vec![0.0], grid].concat();
        let size = self.amount.abs().max(self.payment.abs()).max(self.end.abs());
        let mut best: Option<f64> = None;
        for w in grid.windows(2) {
            let (mut a, mut b) = (w[0], w[1]);
            let (fa, fb) = (off(a), off(b));
            if !(fa.is_finite() && fb.is_finite()) || fa.signum() == fb.signum() && fa != 0.0 && fb != 0.0 {
                continue;
            }
            for _ in 0..200 {
                let middle = (a + b) / 2.0;
                if off(middle).signum() == fa.signum() { a = middle } else { b = middle }
            }
            let i = if fa.abs() <= 1e-12 * size { w[0] } else { (a + b) / 2.0 };
            if best.is_none_or(|old| i.abs() < old.abs()) {
                best = Some(i);
            }
        }
        let i = best.ok_or_else(|| tr!("No interest rate fits these numbers"))?;
        // Zero, but for rounding.
        Ok(if i.abs() < 2e-9 { 0.0 } else { self.yearly_rate(i) })
    }

    /// Every payment. A plan of 170.5 payments gets a smaller last one.
    pub fn lines(&self) -> Vec<Line> {
        let i = self.period_rate(self.rate);
        let s = self.sign();
        let count = (self.count.ceil() as usize).min(MAX_ROWS);
        let mut balance = self.amount;
        (1..=count)
            .map(|number| {
                let last = number as f64 >= self.count && self.count.fract() != 0.0;
                let payment = if last {
                    let growth = 1.0 + i;
                    let needed = if self.early { self.end / growth - balance } else { self.end - balance * growth };
                    (s * needed).max(0.0)
                } else {
                    self.payment
                };
                let earning = if self.early { balance + s * payment } else { balance };
                let interest = earning * i;
                balance += interest + s * payment;
                // Rounding leaves something like 1e-9.
                if balance.abs() < 1e-9 * self.amount.abs().max(self.payment.abs() * self.count) {
                    balance = 0.0;
                }
                Line { number, payment, interest, balance }
            })
            .collect()
    }

    /// Every payment of a loan if `extra` comes on top of each, and `once` on
    /// top of payment number `at`. Payments stay as they were, so that it ends
    /// earlier; the last one is only what is missing.
    pub fn lines_with(&self, extra: f64, once: f64, at: usize) -> Vec<Line> {
        let i = self.period_rate(self.rate);
        let growth = 1.0 + i;
        let count = (self.count.ceil() as usize).min(MAX_ROWS);
        let mut balance = self.amount;
        let mut lines = Vec::new();
        for number in 1..=count {
            let missing = if self.early { balance - self.end / growth } else { balance * growth - self.end };
            let payment = self.payment + extra + if number == at { once } else { 0.0 };
            let last = payment >= missing * (1.0 - 1e-12) || number == count;
            let payment = if last { missing.max(0.0) } else { payment };
            let interest = if self.early { balance - payment } else { balance } * i;
            balance = if last { self.end } else { balance + interest - payment };
            lines.push(Line { number, payment, interest, balance });
            if last {
                break;
            }
        }
        lines
    }

    pub fn effective(&self) -> f64 {
        effective(self.rate, self.compounds)
    }
}

/// The lines of each year in one.
pub fn by_year(lines: &[Line], per_year: usize) -> Vec<Line> {
    let year = |(k, all): (usize, &[Line])| Line {
        number: k + 1,
        payment: all.iter().map(|l| l.payment).sum(),
        interest: all.iter().map(|l| l.interest).sum(),
        balance: all.last().expect("chunks aren't empty").balance,
    };
    lines.chunks(per_year.max(1)).enumerate().map(year).collect()
}

/// What `rate` percent per year become if interest is added several times.
pub fn effective(rate: f64, compounds: f64) -> f64 {
    100.0 * (compounds * (rate / 100.0 / compounds).ln_1p()).exp_m1()
}

/// The reverse of [`effective`].
pub fn nominal(effective: f64, compounds: f64) -> f64 {
    100.0 * compounds * ((effective / 100.0).ln_1p() / compounds).exp_m1()
}

/// What cash flows are worth now; the first one is not discounted.
pub fn present_value(rate: f64, flows: &[f64]) -> f64 {
    let v = 1.0 / (1.0 + rate / 100.0);
    flows.iter().rev().fold(0.0, |sum, f| sum * v + f)
}

/// All rates in percent, from -99 to 100,000, that make the present value zero.
pub fn internal_rates(flows: &[f64]) -> Vec<f64> {
    // In v = 1/(1+rate) this is an ordinary polynomial.
    let f = |v: f64| flows.iter().rev().fold(0.0, |sum, c| sum * v + c);
    let steps = 20_000;
    let at = |k: usize| (1e-3f64.ln() + (100f64.ln() - 1e-3f64.ln()) * k as f64 / steps as f64).exp();
    let mut rates = Vec::new();
    for k in 0..steps {
        let (mut a, mut b) = (at(k), at(k + 1));
        let (fa, fb) = (f(a), f(b));
        if !(fa.is_finite() && fb.is_finite()) || fa == 0.0 || fa.signum() == fb.signum() && fb != 0.0 {
            continue;
        }
        for _ in 0..100 {
            let middle = (a + b) / 2.0;
            if f(middle).signum() == fa.signum() { a = middle } else { b = middle }
        }
        let rate = 100.0 * (2.0 / (a + b) - 1.0);
        rates.push(if rate.abs() < 1e-9 { 0.0 } else { rate });
    }
    rates.reverse();
    rates
}

/// When the money is back, in periods; straight between two of them.
pub fn payback(flows: &[f64]) -> Option<f64> {
    let mut sum = *flows.first()?;
    if sum >= 0.0 {
        return None;
    }
    let mut back = None;
    for (k, f) in flows.iter().enumerate().skip(1) {
        if sum < 0.0 && sum + f >= 0.0 {
            back = Some(k as f64 - 1.0 - sum / f);
        }
        sum += f;
    }
    // It has to stay back.
    back.filter(|_| sum >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOAN: Plan = Plan {
        purpose: Purpose::Loan, amount: 200_000.0, rate: 3.6, count: 240.0, payment: 0.0, end: 0.0,
        per_year: 12.0, compounds: 12.0, early: false,
    };
    const SAVINGS: Plan = Plan {
        purpose: Purpose::Savings, amount: 1000.0, rate: 5.0, count: 120.0, payment: 200.0, end: 0.0,
        per_year: 12.0, compounds: 12.0, early: true,
    };

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6 * (1.0 + b.abs()), "{a} is not {b}");
    }

    /// The numbers are from numpy-financial.
    #[test]
    fn agrees_with_others() {
        near(LOAN.clone().solve(Unknown::Payment).unwrap(), 1170.2229336940593);
        near(Plan { early: true, ..LOAN }.solve(Unknown::Payment).unwrap(), 1166.722765397866);
        near(Plan { payment: 1500.0, ..LOAN }.solve(Unknown::Count).unwrap(), 170.5304932186765);
        near(Plan { payment: 1200.0, ..LOAN }.solve(Unknown::Rate).unwrap(), 3.8861873639775477);
        near(Plan { payment: 1000.0, ..LOAN }.solve(Unknown::Amount).unwrap(), 170907.6059282629);
        near(Plan { amount: 20_000.0, count: 60.0, end: 5000.0, ..LOAN }.solve(Unknown::Payment).unwrap(), 288.5484397145699);
        near(SAVINGS.clone().solve(Unknown::End).unwrap(), 32832.86728636178);
        // Canadian loans add interest twice a year.
        near(
            Plan { amount: 250_000.0, rate: 4.5, count: 300.0, compounds: 2.0, ..LOAN }.solve(Unknown::Payment).unwrap(),
            1383.6823857137213,
        );
        let flows = [-1000.0, 300.0, 420.0, 0.0, 680.0];
        near(present_value(8.0, &flows), 137.68038220611498);
        let rates = internal_rates(&flows);
        assert_eq!(rates.len(), 1);
        near(rates[0], 13.504589416729873);
    }

    #[test]
    fn every_unknown_leads_back() {
        for purpose in [Purpose::Loan, Purpose::Savings] {
            for early in [false, true] {
                for (rate, compounds) in [(3.6, 12.0), (0.0, 12.0), (12.0, 1.0), (7.0, 365.0), (-0.5, 12.0), (0.01, 4.0)] {
                    for (count, per_year) in [(1.0, 1.0), (24.0, 12.0), (360.0, 12.0), (520.0, 52.0)] {
                        let mut full = Plan {
                            purpose, amount: 50_000.0, rate, count, payment: 0.0, end: 60_000.0, per_year, compounds, early,
                        };
                        if purpose == Purpose::Loan {
                            full.end = 10_000.0;
                        }
                        full.solve(Unknown::Payment).unwrap();
                        if full.payment < 0.0 {
                            continue;
                        }
                        for unknown in [Unknown::Amount, Unknown::Rate, Unknown::Count, Unknown::End] {
                            let mut p = full;
                            let was = match unknown {
                                Unknown::Amount => std::mem::replace(&mut p.amount, 0.0),
                                Unknown::Rate => std::mem::replace(&mut p.rate, 99.0),
                                Unknown::Count => std::mem::replace(&mut p.count, 0.0),
                                _ => std::mem::replace(&mut p.end, 0.0),
                            };
                            let found = p.solve(unknown).unwrap_or_else(|m| panic!("{full:?} {unknown:?}: {m}"));
                            assert!((found - was).abs() < 1e-5 * (1.0 + was.abs()), "{full:?} {unknown:?}: {found}");
                        }
                        let lines = full.lines();
                        near(lines.last().unwrap().balance, full.end);
                    }
                }
            }
        }
    }

    #[test]
    fn the_last_payment_is_smaller() {
        for early in [false, true] {
            let mut p = Plan { payment: 1500.0, early, ..LOAN };
            p.solve(Unknown::Count).unwrap();
            let lines = p.lines();
            assert_eq!(lines.len(), if early { 170 } else { 171 });
            let last = lines[lines.len() - 1];
            assert!(last.payment > 0.0 && last.payment < 1500.0 && last.balance == 0.0, "{last:?}");
            // What is paid is the loan and its interest.
            let paid: f64 = lines.iter().map(|l| l.payment).sum();
            let interest: f64 = lines.iter().map(|l| l.interest).sum();
            near(paid, 200_000.0 + interest);
            let years = by_year(&lines, 12);
            assert_eq!(years.len(), 15);
            near(years.iter().map(|l| l.payment).sum(), paid);
        }
        // The first month: 0.3 % of 200,000.
        let mut p = LOAN;
        p.solve(Unknown::Payment).unwrap();
        near(p.lines()[0].interest, 600.0);
        assert_eq!(p.lines()[239].balance, 0.0);
    }

    #[test]
    fn impossible_plans() {
        // The payment doesn't even cover the interest of 600.
        for payment in [0.0, 500.0, 600.0] {
            assert!(Plan { payment, ..LOAN }.solve(Unknown::Count).is_err(), "{payment}");
        }
        assert!(Plan { payment: 0.0, amount: 0.0, end: 100.0, ..SAVINGS }.solve(Unknown::Count).is_err());
        assert!(Plan { payment: 0.0, amount: 0.0, end: 100.0, ..SAVINGS }.solve(Unknown::Rate).is_err());
        assert!(Plan { payment: 0.0, ..LOAN }.solve(Unknown::Rate).is_err());
        assert!(Plan { count: 2.5, ..LOAN }.solve(Unknown::Payment).is_err());
        assert!(Plan { count: 0.0, ..LOAN }.solve(Unknown::Payment).is_err());
        assert!(Plan { count: 1e6, rate: 5000.0, ..LOAN }.solve(Unknown::End).is_err());
        assert!(Plan { amount: -5.0, ..LOAN }.solve(Unknown::Payment).is_err());
        assert!(Plan { rate: -2000.0, ..LOAN }.solve(Unknown::Payment).is_err());
        // Less comes back than was lent: a negative rate.
        let rate = Plan { payment: 800.0, ..LOAN }.solve(Unknown::Rate).unwrap();
        assert!(rate < 0.0 && rate > -1.0, "{rate}");
        assert_eq!(Plan { amount: 2400.0, payment: 10.0, ..LOAN }.solve(Unknown::Rate).unwrap(), 0.0);
    }

    #[test]
    fn extra_repayments() {
        for early in [false, true] {
            for (count, end) in [(240.0, 0.0), (240.0, 20_000.0), (1.0, 0.0)] {
                let mut p = Plan { early, count, end, ..LOAN };
                p.solve(Unknown::Payment).unwrap();
                // Nothing extra changes nothing.
                let (usual, same) = (p.lines(), p.lines_with(0.0, 0.0, 1));
                assert_eq!(usual.len(), same.len());
                for (a, b) in usual.iter().zip(&same) {
                    assert!((a.balance - b.balance).abs() < 1e-4 && (a.payment - b.payment).abs() < 1e-4, "{a:?} {b:?}");
                }
                for (extra, once, at) in [(100.0, 0.0, 1), (0.0, 5000.0, 12), (250.0, 10_000.0, 60), (0.0, 1e9, 1), (0.0, 10.0, 240)] {
                    let lines = p.lines_with(extra, once, at);
                    let paid: f64 = lines.iter().map(|l| l.payment).sum();
                    let interest: f64 = lines.iter().map(|l| l.interest).sum();
                    near(paid + end, p.amount + interest);
                    assert_eq!(lines.last().unwrap().balance, end);
                    assert!(lines.len() <= usual.len());
                    let before: f64 = usual.iter().map(|l| l.interest).sum();
                    assert!(interest <= before + 1e-6, "{interest} {before}");
                }
            }
        }
        // The same as a loan with that payment from the start.
        let mut p = LOAN;
        p.solve(Unknown::Payment).unwrap();
        let mut higher = Plan { payment: p.payment + 100.0, ..LOAN };
        higher.solve(Unknown::Count).unwrap();
        let (a, b) = (p.lines_with(100.0, 0.0, 1), higher.lines());
        assert_eq!(a.len(), b.len());
        near(a.last().unwrap().payment, b.last().unwrap().payment);
    }

    #[test]
    fn rates() {
        near(effective(12.0, 12.0), 12.682503013196972);
        near(nominal(effective(12.0, 12.0), 12.0), 12.0);
        near(effective(5.0, 1.0), 5.0);
        // Two rates, a well-known trap: 10 % and 20 %.
        let two = internal_rates(&[-1000.0, 2300.0, -1320.0]);
        assert_eq!(two.len(), 2);
        near(two[0], 10.0);
        near(two[1], 20.0);
        assert!(internal_rates(&[100.0, 200.0]).is_empty());
        near(internal_rates(&[-100.0, 0.0, 0.0, 50.0])[0], 100.0 * (0.5f64.cbrt() - 1.0));
        near(payback(&[-1000.0, 300.0, 420.0, 0.0, 680.0]).unwrap(), 3.0 + 280.0 / 680.0);
        assert_eq!(payback(&[-1000.0, 300.0]), None);
        assert_eq!(payback(&[-100.0, 200.0, -150.0]), None);
    }
}
