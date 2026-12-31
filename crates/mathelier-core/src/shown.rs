//! How results are shown: the number of decimals, and powers of ten. Only for
//! the eye: what is copied or calculated with keeps all digits.

use crate::math::is_word;
use crate::parse::number_length;
use serde::Deserialize;

/// Giac writes 12 digits. Zeros after them would pretend to know more.
const KNOWN: usize = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notation {
    #[default]
    Normal,
    /// `1.2e4`
    Scientific,
    /// `12e3`: powers of a thousand.
    Engineering,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct Format {
    /// As many as there are, if absent.
    pub decimals: Option<usize>,
    pub notation: Notation,
}

/// The digits of a positive number without zeros around them, and how many of
/// them are before the point: `0.05` is 5 and -1.
fn digits(text: &str) -> Option<(Vec<u8>, i32)> {
    let (number, power) = match text.split_once(['e', 'E']) {
        Some((n, p)) => (n, p.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (whole, part) = number.split_once('.').unwrap_or((number, ""));
    let all: Vec<u8> = whole.bytes().chain(part.bytes()).map(|b| b - b'0').collect();
    let zeros = all.iter().take_while(|d| **d == 0).count();
    let mut kept = all[zeros..].to_vec();
    while kept.last() == Some(&0) {
        kept.pop();
    }
    Some((kept, whole.len() as i32 - zeros as i32 + power))
}

/// Half goes up, as on paper: 0.125 becomes 0.13.
fn round(digits: &mut Vec<u8>, point: &mut i32, keep: i32) {
    if keep < 0 {
        digits.clear();
        return;
    }
    let keep = keep as usize;
    if keep >= digits.len() {
        return;
    }
    let up = digits[keep] >= 5;
    digits.truncate(keep);
    if up {
        while digits.last() == Some(&9) {
            digits.pop();
        }
        match digits.last_mut() {
            Some(d) => *d += 1,
            None => {
                digits.push(1);
                *point += 1;
            }
        }
    }
    while digits.last() == Some(&0) {
        digits.pop();
    }
}

/// The digits with `before` of them in front of the point, and `decimals` after it.
fn write(digits: &[u8], before: i32, decimals: Option<usize>) -> String {
    let at = |i: i32| if i < 0 { b'0' } else { digits.get(i as usize).map_or(b'0', |d| d + b'0') };
    let whole: String = if before <= 0 { "0".into() } else { (0..before).map(|i| at(i) as char).collect() };
    let there = (digits.len() as i32 - before).max(0) as usize;
    let most = (KNOWN as i32 - before.max(0)).max(0) as usize;
    let count = decimals.map_or(there, |d| d.min(most.max(there)));
    if count == 0 {
        return whole;
    }
    let part: String = (0..count as i32).map(|i| at(before + i) as char).collect();
    format!("{whole}.{part}")
}

fn number(text: &str, format: Format) -> Option<String> {
    let (mut d, mut point) = digits(text)?;
    if d.is_empty() {
        return Some(write(&d, 1, format.decimals.filter(|_| format.notation == Notation::Normal)));
    }
    if format.notation == Notation::Normal {
        let Some(decimals) = format.decimals else { return Some(text.into()) };
        let (mut rounded, mut at) = (d.clone(), point);
        round(&mut rounded, &mut at, point + decimals as i32);
        // Too small to be seen, or too large to be read.
        if !rounded.is_empty() && at <= KNOWN as i32 + 3 {
            return Some(write(&rounded, at, Some(decimals)));
        }
    }
    let step = if format.notation == Notation::Engineering { 3 } else { 1 };
    let mut before = (point - 1).rem_euclid(step) + 1;
    let old = point;
    round(&mut d, &mut point, format.decimals.map_or(KNOWN as i32, |n| before + n as i32));
    if point != old {
        before = (point - 1).rem_euclid(step) + 1;
    }
    let mantissa = write(&d, before, format.decimals);
    Some(match point - before {
        0 => mantissa,
        power => format!("{mantissa}e{power}"),
    })
}

impl Format {
    /// Every decimal number in a result, which may also be a list, a complex
    /// number or have a unit. Whole numbers and fractions are exact.
    pub fn apply(&self, text: &str) -> String {
        self.numbers(text, false)
    }

    fn numbers(&self, text: &str, whole: bool) -> String {
        if *self == Format::default() {
            return text.into();
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let in_name = out.chars().next_back().is_some_and(is_word);
            let len = if !in_name && c.is_ascii_digit() { number_length(rest) } else { 0 };
            if len == 0 {
                out.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
            let found = &rest[..len];
            let decimal = whole || found.contains(['.', 'e', 'E']);
            out += &Some(found).filter(|_| decimal).and_then(|t| number(t, *self)).unwrap_or(found.into());
            rest = &rest[len..];
        }
        out
    }

    /// What to show for a result: its exact form and its decimal form.
    pub fn result(&self, exact: &str, approx: Option<&str>) -> (String, Option<String>) {
        let shown = self.apply(exact);
        let approx = match approx {
            Some(a) => Some(self.apply(a)),
            // `299792458` as a power of ten.
            None if self.notation != Notation::Normal && exact.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) => {
                Some(self.numbers(exact, true))
            }
            None => None,
        };
        let approx = approx.filter(|a| *a != shown);
        (shown, approx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(decimals: Option<usize>, notation: Notation) -> Format {
        Format { decimals, notation }
    }

    #[test]
    fn decimals() {
        for (text, n, expected) in [
            ("3.14159265359", 2, "3.14"),
            ("0.125", 2, "0.13"),
            ("1.005", 2, "1.01"),
            ("0.5", 3, "0.500"),
            ("9.999", 2, "10.00"),
            ("0.996", 2, "1.00"),
            ("0.05", 1, "0.1"),
            ("2.5", 0, "3"),
            ("0.0", 2, "0.00"),
            ("1e-05", 2, "1.00e-5"),
            ("0.0041", 2, "4.10e-3"),
            ("1e-05", 6, "0.000010"),
            ("123456.789", 10, "123456.789000"),
            ("1.5e20", 2, "1.50e20"),
            ("[1.0,-2.345,x1]", 1, "[1.0,-2.3,x1]"),
            ("0.5-0.866025403784*i", 3, "0.500-0.866*i"),
            ("4.16666666667_(m/s)", 2, "4.17_(m/s)"),
            ("25/6", 2, "25/6"),
        ] {
            assert_eq!(f(Some(n), Notation::Normal).apply(text), expected, "{text} with {n}");
        }
    }

    #[test]
    fn powers_of_ten() {
        use Notation::*;
        for (text, n, notation, expected) in [
            ("12345.678", None, Scientific, "1.2345678e4"),
            ("12345.678", Some(2), Scientific, "1.23e4"),
            ("12345.678", Some(2), Engineering, "12.35e3"),
            ("999.996", Some(2), Engineering, "1.00e3"),
            ("9.996", Some(2), Scientific, "1.00e1"),
            ("0.00047", None, Engineering, "470e-6"),
            ("0.00047", None, Scientific, "4.7e-4"),
            ("5.5", None, Scientific, "5.5"),
            ("0.0", None, Scientific, "0"),
        ] {
            assert_eq!(f(n, notation).apply(text), expected, "{text}");
        }
        assert_eq!(f(None, Scientific).result("299792458", None), ("299792458".into(), Some("2.99792458e8".into())));
        assert_eq!(f(None, Scientific).result("7", None), ("7".into(), None));
        assert_eq!(f(Some(2), Normal).result("1/3", Some("0.333333333333")), ("1/3".into(), Some("0.33".into())));
        assert_eq!(f(Some(1), Normal).result("[1/2,0.25]", None), ("[1/2,0.3]".into(), None));
        assert_eq!(Format::default().result("2.0", None), ("2.0".into(), None));
    }

    /// Never further away than half a unit of the last digit.
    #[test]
    fn close_to_the_number() {
        let mut seed = 99u64;
        for _ in 0..200_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let v = (seed % 1_000_000_007) as f64 * 10f64.powi((seed >> 40) as i32 % 24 - 18);
            let text = crate::document::format_number(v, 12);
            let v: f64 = text.parse().unwrap();
            let n = (seed >> 50) as usize % 8;
            for notation in [Notation::Normal, Notation::Scientific, Notation::Engineering] {
                let shown = f(Some(n), notation).apply(&format!("{v:e}"));
                let back: f64 = shown.parse().unwrap_or_else(|_| panic!("{text}: {shown}"));
                let power = shown.split_once('e').map_or(0, |(_, p)| p.parse().unwrap());
                let half = 0.5 * 10f64.powi(power - n as i32);
                assert!((back - v).abs() <= half * (1.0 + 1e-6) + v * 1e-11, "{text} with {n}: {shown}");
            }
        }
    }
}
