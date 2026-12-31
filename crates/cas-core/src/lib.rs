//! Engine-neutral CAS interface. Nothing here knows about Giac, so another
//! engine can replace it by implementing [`CasEngine`].

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// As the first line of `setup`: angles are in degrees, in the definitions, the
/// input and the result.
pub const DEGREES: &str = "angle_radian:=0";

/// As lines of `setup`: equations are solved and polynomials factored with
/// complex numbers, and these are shown as `a+b*i` or as `r*e^(i*t)`.
pub const COMPLEX: &str = "complex_form:=1";
pub const POLAR: &str = "complex_form:=2";

/// Longest accepted expression, in bytes.
pub const MAX_INPUT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    /// Exact result in the engine's text syntax.
    pub exact: String,
    /// Decimal form, when it exists and differs from `exact`.
    pub approx: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum CasError {
    /// Rejected before reaching the engine.
    InvalidInput(String),
    /// The engine could not parse the expression.
    Syntax(String),
    /// The engine parsed the expression but could not evaluate it.
    Evaluation(String),
    /// Time limit reached.
    Timeout,
    /// The engine process died.
    Crashed,
}

impl std::fmt::Display for CasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(m) => write!(f, "invalid input: {m}"),
            Self::Syntax(m) => write!(f, "syntax error: {m}"),
            Self::Evaluation(m) => write!(f, "evaluation error: {m}"),
            Self::Timeout => write!(f, "time limit reached"),
            Self::Crashed => write!(f, "the CAS engine stopped unexpectedly"),
        }
    }
}

impl std::error::Error for CasError {}

pub trait CasEngine {
    /// Evaluates one expression after running the `setup` definitions, such
    /// as `a:=3`. Nothing persists between calls: the document owns the
    /// variables. `limit` is a request: an engine may overrun it, so callers
    /// needing a guarantee must isolate it in a process.
    fn evaluate(&mut self, setup: &[String], input: &str, limit: Duration) -> Result<Evaluation, CasError>;
}

/// Checks common to all engines. Returns the trimmed expression.
pub fn validate(input: &str) -> Result<&str, CasError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(CasError::InvalidInput("empty expression".into()));
    }
    if s.len() > MAX_INPUT_BYTES {
        return Err(CasError::InvalidInput("expression too long".into()));
    }
    if s.contains('\0') {
        return Err(CasError::InvalidInput("contains a NUL character".into()));
    }
    check_brackets(s)?;
    Ok(s)
}

/// Giac accepts unfinished input such as `sin(` and returns nonsense, so
/// unbalanced brackets are rejected here. Brackets inside strings are ignored.
fn check_brackets(s: &str) -> Result<(), CasError> {
    let mut expected = Vec::new();
    let mut in_string = false;
    for c in s.chars() {
        match c {
            '"' => in_string = !in_string,
            _ if in_string => {}
            '(' => expected.push(')'),
            '[' => expected.push(']'),
            '{' => expected.push('}'),
            ')' | ']' | '}' if expected.pop() != Some(c) => {
                return Err(CasError::Syntax(format!("unexpected '{c}'")));
            }
            _ => {}
        }
    }
    match expected.pop() {
        _ if in_string => Err(CasError::Syntax("missing '\"'".into())),
        Some(c) => Err(CasError::Syntax(format!("missing '{c}'"))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation() {
        assert_eq!(validate("  1+1 "), Ok("1+1"));
        for ok in ["[1,(2+3)]", "\"(\"", "f(x):={x}"] {
            assert_eq!(validate(ok), Ok(ok));
        }
        for bad in ["sin(", "1)", "(1]", "\"abc"] {
            assert!(matches!(validate(bad), Err(CasError::Syntax(_))), "{bad}");
        }
        assert!(validate("   ").is_err());
        assert!(validate("1\0+1").is_err());
        assert!(validate(&"1".repeat(MAX_INPUT_BYTES + 1)).is_err());
    }
}
