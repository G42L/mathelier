//! Sequences: `u(n)=2n+1`, or by recurrence, `u(n+1)=u(n)/2+3`.

use crate::curves::{Near, Screen};
use crate::eval::{compile_ast3, compile_with, CompileError, Curve, Definitions, Function, Function3};
use crate::parse::{names, number_length, parse, Ast, Op};
use crate::plot::{sample, View};

/// Later terms aren't calculated: each one needs all those before it.
pub const MAX_TERMS: i64 = 10_000;
/// Steps of a cobweb.
const WEB_STEPS: usize = 300;
/// How many terms before it a term can use.
const MAX_ORDER: i64 = 2;
/// The terms one and two places back, while compiling.
const BACK: [&str; 2] = ["_back1", "_back2"];

/// What a sequence's text says.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// The left side is `u(n+lead)`.
    lead: i64,
    /// How many first terms have to be given.
    pub order: usize,
    /// The right side, with the earlier terms as names.
    right: Ast,
    /// The right side as it was typed.
    pub right_text: String,
}

/// 1 for `n+1`.
fn offset(ast: &Ast) -> Option<i64> {
    let whole = |a: &Ast| match a {
        Ast::Num(v) if v.fract() == 0.0 && v.abs() < 100.0 => Some(*v as i64),
        _ => None,
    };
    match ast {
        Ast::Name(n) if n == "n" => Some(0),
        Ast::Bin(Op::Add, a, b) => match (offset(a), whole(b)) {
            (Some(a), Some(b)) => Some(a + b),
            _ => Some(whole(a)? + offset(b)?),
        },
        Ast::Bin(Op::Sub, a, b) => Some(offset(a)? - whole(b)?),
        _ => None,
    }
}

fn term(ast: &Ast) -> Option<i64> {
    match ast {
        Ast::Call(name, args) if name == "u" && args.len() == 1 => offset(&args[0]),
        _ => None,
    }
}

fn index(k: i64) -> String {
    match k {
        0 => "n".into(),
        1.. => format!("n+{k}"),
        _ => format!("n{k}"),
    }
}

/// Replaces earlier terms by names, and notes how far back they go.
fn replace(ast: Ast, lead: i64, order: &mut i64) -> Result<Ast, String> {
    let mut again = |a: Box<Ast>| replace(*a, lead, order).map(Box::new);
    Ok(match ast {
        Ast::Call(name, args) if name == "u" => {
            let k = match args.as_slice() {
                [a] => offset(a),
                _ => None,
            };
            let back = lead - k.ok_or("Write earlier terms as u(n) or u(n-1)")?;
            if !(1..=MAX_ORDER).contains(&back) {
                return Err(format!(
                    "u({}) can only use the two terms before it: u({}) and u({})",
                    index(lead), index(lead - 1), index(lead - 2),
                ));
            }
            *order = back.max(*order);
            Ast::Name(BACK[back as usize - 1].into())
        }
        Ast::Neg(a) => Ast::Neg(again(a)?),
        Ast::Not(a) => Ast::Not(again(a)?),
        Ast::Bin(op, a, b) => Ast::Bin(op, again(a)?, again(b)?),
        Ast::Call(name, args) => {
            let args = args.into_iter().map(|a| replace(a, lead, order)).collect::<Result<_, _>>()?;
            Ast::Call(name, args)
        }
        Ast::Num(_) | Ast::Name(_) => ast,
    })
}

/// Recognises `u(n+1)=...`, and tidies it. None if it is something else.
pub fn recognise(text: &str) -> Option<Result<String, String>> {
    let (left, right) = text.split_once('=')?;
    if right.starts_with('=') || !left.trim().starts_with('u') {
        return None;
    }
    let lead = term(&parse(left).ok()?)?;
    let text = format!("u({})={}", index(lead), right.trim());
    Some(match Rule::read(&text) {
        Ok(_) => Ok(text),
        // The CAS may know it.
        Err(_) if !right.contains("u(") && !right.trim().is_empty() => Ok(text),
        Err(m) => Err(m),
    })
}

impl Rule {
    pub fn read(text: &str) -> Result<Self, String> {
        let (left, right) = text.split_once('=').ok_or("A sequence needs an =")?;
        let lead = parse(left).ok().and_then(|a| term(&a)).ok_or("A sequence starts with u(n) =")?;
        let mut order = 0;
        let ast = parse(right).map_err(|e| e.0)?;
        if names(right).iter().any(|n| n == "x") {
            return Err("In a sequence the variable is n, not x".into());
        }
        let right_ast = replace(ast, lead, &mut order)?;
        Ok(Self { lead, order: order as usize, right: right_ast, right_text: right.into() })
    }

    /// Cobwebs only make sense if the next term depends on nothing but this one.
    pub fn has_web(&self) -> bool {
        fn uses_n(ast: &Ast) -> bool {
            match ast {
                Ast::Name(n) => n == "n",
                Ast::Num(_) => false,
                Ast::Neg(a) | Ast::Not(a) => uses_n(a),
                Ast::Bin(_, a, b) => uses_n(a) || uses_n(b),
                Ast::Call(_, args) => args.iter().any(uses_n),
            }
        }
        self.order == 1 && !uses_n(&self.right)
    }

    /// The question for the CAS that gives `u(n)` directly.
    pub fn formula_request(&self, begin: i64, first: &[String]) -> Option<String> {
        if self.order == 0 {
            return None;
        }
        let first: Vec<String> =
            (begin..).zip(first).take(self.order).map(|(n, v)| format!("u({n})={}", exact_decimals(v))).collect();
        Some(format!("rsolve(u({})={},u(n),{})", index(self.lead), exact_decimals(&self.right_text), first.join(",")))
    }
}

/// `0.5*x` as `(5/10)*x`: with decimals the CAS gives long, inexact answers.
fn exact_decimals(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let length = if c.is_ascii_digit() || c == '.' {
            number_length(rest)
        } else if c.is_alphabetic() || c == '_' {
            rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len())
        } else {
            c.len_utf8()
        }
        .max(1);
        let piece = &rest[..length];
        match piece.split_once('.') {
            Some((whole, part)) if part.bytes().all(|b| b.is_ascii_digit()) && !(whole.is_empty() && part.is_empty()) => {
                let digits = format!("{whole}{part}");
                let digits = digits.trim_start_matches('0');
                let digits = if digits.is_empty() { "0" } else { digits };
                out.push_str(&format!("({digits}/1{})", "0".repeat(part.len())));
            }
            _ => out.push_str(piece),
        }
        rest = &rest[length..];
    }
    out
}

#[derive(Debug, Clone)]
pub struct Sequence {
    lead: i64,
    begin: i64,
    first: Vec<f64>,
    next: Function3,
    /// The next term as a function of this one, for a cobweb.
    map: Option<Function>,
}

impl Sequence {
    /// `first` are the given terms; only as many as needed are used.
    pub fn compile(text: &str, d: &Definitions, begin: i64, first: &[f64], web: bool) -> Result<Self, CompileError> {
        let rule = Rule::read(text).map_err(CompileError::Other)?;
        let next = compile_ast3(&rule.right, d, ["n", BACK[0], BACK[1]])?;
        let map = if web && rule.has_web() { Some(compile_with(&rule.right, d, BACK[0])?) } else { None };
        let first = first.iter().copied().take(rule.order).collect::<Vec<_>>();
        if first.len() < rule.order {
            return Err(CompileError::Other("The first terms are missing".into()));
        }
        Ok(Self { lead: rule.lead, begin, first, next, map })
    }

    pub fn is_web(&self) -> bool {
        self.map.is_some()
    }

    /// The terms from `from` to `to`, at most [`MAX_TERMS`].
    pub fn terms(&self, from: i64, to: i64) -> Vec<(i64, f64)> {
        let order = self.first.len();
        let from = from.max(self.begin);
        if order == 0 {
            let to = to.min(from.saturating_add(MAX_TERMS - 1));
            return (from..=to).map(|n| (n, self.next.value((n - self.lead) as f64, 0.0, 0.0))).collect();
        }
        let to = to.min(self.begin + MAX_TERMS - 1);
        // The last two terms, the latest first.
        let mut back = [f64::NAN; 2];
        let mut terms = Vec::new();
        for n in self.begin..=to {
            let given = self.first.get((n - self.begin) as usize);
            let v = given.copied().unwrap_or_else(|| self.next.value((n - self.lead) as f64, back[0], back[1]));
            back = [v, back[0]];
            if n >= from {
                terms.push((n, v));
            }
        }
        terms
    }

    fn visible(&self, view: View) -> Vec<(i64, f64)> {
        let near = |v: f64| v.clamp(-1e15, 1e15) as i64;
        self.terms(near(view.xmin.ceil()), near(view.xmax.floor()))
            .into_iter()
            .filter(|(_, v)| v.is_finite())
            .collect()
    }

    /// The corners of the cobweb on the curve: `(u(n), u(n+1))`.
    fn corners(&self) -> Vec<(i64, f64, f64)> {
        let terms = self.terms(self.begin, self.begin + WEB_STEPS as i64);
        terms.windows(2).map(|w| (w[0].0, w[0].1, w[1].1)).take_while(|c| c.1.is_finite() && c.2.is_finite()).collect()
    }

    /// Pixels: the curve, the line `y=x`, the web as single lines, and dots.
    pub fn draw(&self, view: View, width: f64, height: f64) -> [Vec<f32>; 4] {
        let Some(s) = Screen::new(view, width, height) else { return Default::default() };
        let far = |v: f64, size: f64| v.clamp(-20.0 * size, 21.0 * size) as f32;
        let pixel = |x: f64, y: f64| [far(s.px(x), width), far(s.py(y), height)];
        let Some(map) = &self.map else {
            let dots = self.visible(view).into_iter().flat_map(|(n, v)| pixel(n as f64, v)).collect();
            return [Vec::new(), Vec::new(), Vec::new(), dots];
        };
        let (a, b) = (view.xmin.max(view.ymin), view.xmax.min(view.ymax));
        let diagonal = if a < b { [pixel(a, a), pixel(b, b)].concat() } else { Vec::new() };
        let mut web = Vec::new();
        for (i, (_, u, v)) in self.corners().into_iter().enumerate() {
            let foot = if i == 0 { 0.0 } else { u };
            web.extend([pixel(u, foot), pixel(u, v), pixel(u, v), pixel(v, v)].concat());
        }
        [sample(map, view, width, height), diagonal, web, Vec::new()]
    }

    pub fn nearest(&self, view: View, width: f64, height: f64, x: f64, y: f64) -> Option<Near> {
        let s = Screen::new(view, width, height)?;
        let points: Vec<(i64, f64, f64)> = if self.is_web() {
            self.corners()
        } else {
            self.visible(view).into_iter().map(|(n, v)| (n, n as f64, v)).collect()
        };
        points
            .into_iter()
            .map(|(n, a, b)| Near {
                x: a, y: b, t: Some(n as f64),
                distance: (s.px(a) - s.px(x)).hypot(s.py(b) - s.py(y)),
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    /// A view with equal units that shows a cobweb well.
    pub fn web_view(&self, width: f64, height: f64) -> Option<View> {
        let map = self.map.as_ref()?;
        let bounds = |count: usize| {
            let terms = self.terms(self.begin, self.begin + count as i64 - 1);
            let finite = terms.into_iter().map(|t| t.1).filter(|v| v.is_finite());
            finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
        };
        // Only the start of a sequence that runs away.
        let (all, some) = (bounds(100), bounds(5));
        let (low, high) = if all.1 - all.0 > 100.0 * (some.1 - some.0) { some } else { all };
        if !(low.is_finite() && high.is_finite()) {
            return None;
        }
        let size = if high > low { high - low } else { map.value(low).abs().max(1.0) };
        let (middle, half) = ((low + high) / 2.0, size * 0.65);
        let tall = half * height / width;
        let view = View { xmin: middle - half, xmax: middle + half, ymin: middle - tall, ymax: middle + tall };
        view.is_valid().then_some(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: View = View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 };

    fn values(text: &str, begin: i64, first: &[f64], count: i64) -> Vec<f64> {
        let text = recognise(text).expect(text).expect(text);
        let s = Sequence::compile(&text, &Definitions::new(), begin, first, false).unwrap();
        s.terms(begin, begin + count - 1).into_iter().map(|t| t.1).collect()
    }

    #[test]
    fn terms() {
        assert_eq!(values("u(n)=2n+1", 0, &[], 4), [1.0, 3.0, 5.0, 7.0]);
        assert_eq!(values("u(n+1)=2n+1", 1, &[], 3), [1.0, 3.0, 5.0]);
        assert_eq!(values("u(n+1)=u(n)/2+3", 0, &[2.0], 4), [2.0, 4.0, 5.0, 5.5]);
        assert_eq!(values("u(n)=u(n-1)/2+3", 0, &[2.0], 4), [2.0, 4.0, 5.0, 5.5]);
        assert_eq!(values("u( n + 2 ) = u(1+n)+u(n)", 0, &[1.0, 1.0], 7), [1.0, 1.0, 2.0, 3.0, 5.0, 8.0, 13.0]);
        assert_eq!(values("u(n)=u(n-1)+u(n-2)", 1, &[1.0, 1.0], 5), [1.0, 1.0, 2.0, 3.0, 5.0]);
        // Only every second term is used, but two are needed to start.
        assert_eq!(values("u(n+2)=u(n)+10", 0, &[1.0, 2.0], 5), [1.0, 2.0, 11.0, 12.0, 21.0]);
        // The same n on both sides, whatever the left side is.
        assert_eq!(values("u(n+1)=u(n)+n", 0, &[1.0], 5), [1.0, 1.0, 2.0, 4.0, 7.0]);
        assert_eq!(values("u(n)=u(n-1)+n", 0, &[1.0], 4), [1.0, 2.0, 4.0, 7.0]);
        assert_eq!(values("u(n+1)=(n+1)*u(n)", 0, &[1.0], 6), [1.0, 1.0, 2.0, 6.0, 24.0, 120.0]);
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, part) in [
            ("u(n)=u(n+1)", "before it"), ("u(n+1)=u(n+1)", "before it"), ("u(n+3)=u(n)", "before it"),
            ("u(n+1)=u(2n)", "earlier terms"), ("u(n+1)=u(n)+x", "not x"), ("u(n+1)=u(n)+", "incomplete"), ("u(n)=", ""),
        ] {
            let message = recognise(text).expect(text).expect_err(text);
            assert!(message.contains(part), "{text}: {message}");
        }
        for other in ["x=2", "u=3", "u(n)", "u(x)=x", "u(3)=2", "y=u(n)"] {
            assert_eq!(recognise(other), None, "{other}");
        }
    }

    #[test]
    fn cobwebs() {
        let web = |text: &str| Rule::read(text).unwrap().has_web();
        assert!(web("u(n+1)=cos(u(n))") && web("u(n)=u(n-1)^2"));
        assert!(!web("u(n+1)=u(n)+n") && !web("u(n)=2") && !web("u(n+2)=u(n+1)+u(n)"));

        let s = Sequence::compile("u(n+1)=cos(u(n))", &Definitions::new(), 0, &[1.0], true).unwrap();
        let v = s.web_view(1000.0, 2000.0).unwrap();
        assert!(v.xmin < 0.54 && v.xmax > 1.0 && ((v.ymax - v.ymin) / (v.xmax - v.xmin) - 2.0).abs() < 1e-9);
        let [curve, diagonal, lines, dots] = s.draw(V, 1000.0, 1000.0);
        assert!(!curve.is_empty() && diagonal.len() == 4 && lines.len() % 8 == 0 && dots.is_empty());
        // From the axis at u(0) = 1 up to the curve.
        assert_eq!(lines[..4], [550.0, 500.0, 550.0, (500.0 - 50.0 * 1f64.cos()) as f32]);
        let near = s.nearest(V, 1000.0, 1000.0, 1.0, 0.5).unwrap();
        assert_eq!((near.t, near.x), (Some(0.0), 1.0));

        // Runs away: the view shows the start.
        let s = Sequence::compile("u(n+1)=u(n)^2", &Definitions::new(), 0, &[2.0], true).unwrap();
        assert!(s.web_view(100.0, 100.0).is_some());
        assert!(s.draw(V, 100.0, 100.0).iter().flatten().all(|v| v.is_nan() || v.abs() < 3000.0));
    }

    #[test]
    fn drawing_is_limited() {
        let s = Sequence::compile("u(n)=n", &Definitions::new(), 0, &[], false).unwrap();
        let wide = View { xmin: -1e9, xmax: 1e9, ymin: -1e9, ymax: 1e9 };
        assert!(s.draw(wide, 1000.0, 1000.0)[3].len() <= 2 * MAX_TERMS as usize);
        let far = View { xmin: 1e9, xmax: 1e9 + 20.0, ymin: 0.0, ymax: 2e9 };
        assert_eq!(s.draw(far, 1000.0, 1000.0)[3].len(), 42);
        assert_eq!(s.draw(V, 1000.0, 1000.0)[3].len(), 22, "n from 0 to 10");
    }

    #[test]
    fn requests_for_the_cas() {
        let ask = |text: &str, first: &[&str]| {
            let first: Vec<String> = first.iter().map(|s| s.to_string()).collect();
            Rule::read(text).unwrap().formula_request(0, &first)
        };
        assert_eq!(ask("u(n)=n", &[]), None);
        assert_eq!(ask("u(n+1)=0.5*u(n)+3", &["1.25"]).unwrap(), "rsolve(u(n+1)=(5/10)*u(n)+3,u(n),u(0)=(125/100))");
        assert_eq!(ask("u(n)=u(n-1)+u(n-2)", &["1", "1"]).unwrap(), "rsolve(u(n)=u(n-1)+u(n-2),u(n),u(0)=1,u(1)=1)");
        assert_eq!(exact_decimals("a1.5+.5+0.05+2."), "a1(5/10)+(5/10)+(5/100)+(2/1)");
        assert_eq!(exact_decimals("1e-3+2*pi"), "1e-3+2*pi");
    }
}
