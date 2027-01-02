//! What the user's work consists of: variables, functions, calculations and
//! graphs. The CAS keeps nothing between requests; this is the only copy.

use crate::analysis::{self, Feature};
use crate::curves::{self, classify, Kind, Near, Path, Relation, PARAMETER};
use crate::eval::{compile, compile2, about_angles, change_unit, constant, is_reserved, Function2, CompileError, Curve, Definition, Definitions, Function};
use crate::geometry::Geometry;
use crate::notes::{self, Note};
use crate::parse::{names, parse};
use crate::plot::{sample, View};
use crate::sequence::{Rule, Sequence};
use crate::shapes;
use crate::slope::Slope;
use crate::sheet::{letter, Sheet, Value, Values};
use crate::stats::{self, Fit, Model};
use crate::area::{self, doubt, settle};
use crate::poles::pole;
use crate::steps::{work_out, Worked};
use crate::surface::{Rgb, Scene, View3};
use cas_core::{validate, CasError, Evaluation, COMPLEX, DEGREES, POLAR};
use crate::units;
use crate::words::word;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

const MAX_HISTORY: usize = 300;
const MAX_PLOTS: usize = 12;
const MAX_STARTS: usize = 12;
const MAX_VALUE_BYTES: usize = 8_000;
pub const COLORS: u8 = 6;
const DEFAULT_VIEW: View = View { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0 };

/// One request for the CAS: run `setup`, then evaluate `input`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CasRequest {
    pub setup: Vec<String>,
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Outcome {
    Value { exact: String, approx: Option<String> },
    /// A function was defined; `call` is how to plot it, if it has one or two
    /// parameters.
    Defined { call: Option<String> },
    Error { message: String },
    /// Not calculated yet. Only in notes.
    Pending,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Remarks {
    /// It can be shown how to get there.
    pub steps: bool,
    /// The variable of an integral that has no value, and where its pole is.
    pub pole: Option<(String, String)>,
    /// What an integral is according to a second calculation that disagrees.
    pub doubt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub input: String,
    pub outcome: Outcome,
    /// Recalculate when a definition it uses changes.
    pub live: bool,
    /// Definitions the outcome was calculated with.
    setup: Vec<String>,
    /// Only in notes: the steps are on the page too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unfolded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plot {
    pub id: u64,
    pub expr: String,
    pub color: u8,
    pub visible: bool,
    reduced: Option<Reduced>,
    /// A regression curve: `expr` follows the data.
    #[serde(default)]
    pub fit: Option<FitSource>,
    /// A surface `z = f(x, y)` instead of a curve.
    #[serde(default)]
    pub surface: bool,
    #[serde(default)]
    pub kind: Kind,
    /// Where the parameter starts and ends, if not at the usual values.
    #[serde(default)]
    range: Option<(String, String)>,
    /// Points that solutions of a differential equation go through.
    #[serde(default)]
    pub starts: Vec<(f64, f64)>,
    /// The number and the text of a sequence's first terms.
    #[serde(default)]
    pub begin: i64,
    #[serde(default)]
    first: Vec<String>,
    /// Drawn as a cobweb instead of dots.
    #[serde(default)]
    pub web: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tangent {
    pub slope: f64,
    /// The height where it touches.
    pub y: f64,
    /// For reading, and with more digits as a graph.
    pub text: String,
    pub expr: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Area {
    pub from: f64,
    pub to: f64,
    /// `None` if there is no certain number.
    pub integral: Option<String>,
    /// The same without parts that cancel out.
    pub size: Option<String>,
    /// What to ask the CAS.
    pub exact: String,
    /// x and both heights, to shade it.
    pub points: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FitSource {
    pub x: usize,
    pub y: usize,
    pub model: Model,
}

/// Points on the graph, from two columns of the table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scatter {
    pub id: u64,
    pub x: usize,
    pub y: usize,
    pub color: u8,
    pub visible: bool,
}

/// The CAS's rewriting of a plot that uses calculus, such as `diff(f(x),x)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Reduced {
    setup: Vec<String>,
    result: Result<String, String>,
}

/// A Python script. Others can import it by its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub name: String,
    pub source: String,
}

const MAX_SCRIPTS: usize = 100;
/// In bytes. A longer one couldn't be sent to the Python process.
const MAX_SCRIPT: usize = 100_000;

/// A value for a script.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Shared {
    Number(f64),
    List(Vec<f64>),
}

fn check_script_name(name: &str) -> Result<(), String> {
    let word = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !word || name.len() > 30 || name.bytes().next().is_none_or(|b| b.is_ascii_digit()) {
        return Err(tr!("A script's name is made of letters, digits and _, and doesn't start with a digit"));
    }
    Ok(())
}

/// Splits at commas outside brackets.
pub(crate) fn split_items(text: &str) -> Vec<&str> {
    let (mut items, mut depth, mut start) = (Vec::new(), 0i32, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                items.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(&text[start..]);
    items
}

/// With which numbers equations are solved, and how complex ones look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Numbers {
    #[default]
    Real,
    /// As `a+b*i`.
    Complex,
    /// As `r*e^(i*t)`.
    Polar,
}

impl Numbers {
    fn line(self) -> Option<&'static str> {
        match self {
            Numbers::Real => None,
            Numbers::Complex => Some(COMPLEX),
            Numbers::Polar => Some(POLAR),
        }
    }
}

/// Finds complex solutions and factors, too. What needs an order or is only
/// known for real numbers stays as it is.
fn with_complex(text: &str) -> String {
    const REAL_ONLY: &[&str] = &["abs", "sign", "floor", "ceil", "round", "min", "max", "piecewise", "when", "surd"];
    const COMPLEX_TOO: &[(&str, &str)] = &[("solve(", "csolve("), ("factor(", "cfactor("), ("partfrac(", "cpartfrac(")];
    if text.contains(['<', '>']) || names(text).iter().any(|n| REAL_ONLY.contains(&n.as_str())) {
        return text.into();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let inside = out.chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
        if let Some((real, complex)) = COMPLEX_TOO.iter().find(|(real, _)| !inside && rest.starts_with(real)) {
            out += complex;
            rest = &rest[real.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    version: u32,
    next_id: u64,
    pub definitions: Definitions,
    /// Copy of `definitions.degrees` for the file; see `set_degrees`.
    #[serde(default)]
    degrees: bool,
    #[serde(default)]
    pub numbers: Numbers,
    pub history: Vec<Entry>,
    pub plots: Vec<Plot>,
    pub view: View,
    // Absent in documents from before the table existed.
    #[serde(default)]
    pub sheet: Sheet,
    #[serde(default)]
    pub scatters: Vec<Scatter>,
    #[serde(default)]
    pub view3: View3,
    #[serde(default)]
    pub geometry: Geometry,
    #[serde(default)]
    pub scripts: Vec<Script>,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// The table's results; follows the sheet and the definitions.
    #[serde(skip)]
    pub values: Values,
}

#[derive(Debug)]
pub enum PlotState {
    Ready(Function),
    Surface(Function2),
    Path(Path),
    Relation(Relation),
    Slope(Slope),
    Sequence(Sequence),
    /// Ask the CAS for a form that can be drawn.
    NeedsCas,
    Undefined(Vec<String>),
    Error(String),
}

pub(crate) enum Statement<'a> {
    Define { name: &'a str, params: Option<Vec<&'a str>>, body: &'a str },
    Calculate(&'a str),
}

impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            next_id: 1,
            definitions: Definitions::new(),
            degrees: false,
            numbers: Numbers::Real,
            history: Vec::new(),
            plots: Vec::new(),
            view: DEFAULT_VIEW,
            sheet: Sheet::default(),
            scatters: Vec::new(),
            view3: View3::default(),
            geometry: Geometry::default(),
            scripts: Vec::new(),
            notes: Vec::new(),
            values: Values::new(),
        }
    }
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(crate) fn parse_statement(input: &str) -> Result<Statement<'_>, String> {
    let text = validate(input).map_err(|e| message(&e))?;
    let Some((left, body)) = text.split_once(":=") else {
        return Ok(Statement::Calculate(text));
    };
    let (left, body) = (left.trim(), body.trim());
    if body.is_empty() {
        return Err(tr!("Nothing to assign after :="));
    }
    if body.contains(":=") || body.contains(';') {
        return Err(tr!("Write one definition per line"));
    }
    let (name, params) = match left.strip_suffix(')').and_then(|l| l.split_once('(')) {
        Some((name, list)) => (name.trim(), Some(list.split(',').map(str::trim).collect::<Vec<_>>())),
        None => (left, None),
    };
    for (i, n) in [name].iter().chain(params.iter().flatten()).enumerate() {
        if !is_name(n) {
            return Err(tr!("'{0}' is not a valid name", n));
        }
        if is_reserved(n) {
            return Err(tr!("{0} is already built in", n));
        }
        if i > 0 && params.iter().flatten().filter(|p| *p == n).count() > 1 {
            return Err(tr!("{0} appears twice", n));
        }
    }
    Ok(Statement::Define { name, params, body })
}

/// The two mistakes with brackets that the app finds by itself.
fn syntax(m: &str) -> String {
    let quoted = |start: &str| m.strip_prefix(start)?.strip_suffix('\'');
    match (quoted("missing '"), quoted("unexpected '")) {
        (Some(c), _) => tr!("missing '{0}'", c),
        (_, Some(c)) => tr!("unexpected '{0}'", c),
        _ => m.into(),
    }
}

pub fn message(error: &CasError) -> String {
    match error {
        CasError::InvalidInput(m) => match m.as_str() {
            "empty expression" => tr!("The input is empty"),
            "expression too long" => tr!("The input is too long"),
            _ => m.clone(),
        },
        CasError::Evaluation(m) if m == "Stopped" => tr!("Stopped"),
        CasError::Evaluation(m) => {
            for (theirs, ours) in [
                ("Not invertible", word("This matrix has no inverse")),
                ("Not diagonalizable", word("This matrix can't be diagonalized")),
                ("Invalid dimension", word("The sizes don't fit")),
            ] {
                if m.contains(theirs) {
                    return tr!(ours);
                }
            }
            m.replace(" Error: Bad Argument Value", "").trim().into()
        }
        CasError::Syntax(m) => tr!("Syntax error: {0}", syntax(m)),
        CasError::Timeout => tr!("Stopped: time limit reached"),
        CasError::Crashed => tr!("The engine stopped unexpectedly"),
    }
}

/// `[1.0,2.05]` as `[1,2.05]`.
fn without_zeros(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(".0") {
        let (before, after) = (&rest[..at], &rest[at + 2..]);
        out.push_str(before);
        if after.starts_with(|c: char| c.is_ascii_digit() || matches!(c, 'e' | 'E')) {
            out.push_str(".0");
        }
        rest = after;
    }
    out + rest
}

/// `digits` significant digits, without trailing zeros.
pub fn format_number(v: f64, digits: usize) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if !v.is_finite() {
        return "undefined".into();
    }
    let scientific = format!("{:.*e}", digits - 1, v);
    let (mantissa, exponent) = scientific.split_once('e').expect("`e` format");
    let exponent: i32 = exponent.parse().expect("`e` format");
    let trim = |s: &str| {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
    };
    if (-5..digits as i32 + 2).contains(&exponent) {
        let decimals = (digits as i32 - 1 - exponent).max(0) as usize;
        let rounded: f64 = scientific.parse().expect("a number");
        trim(&format!("{rounded:.decimals$}"))
    } else {
        format!("{}e{exponent}", trim(mantissa))
    }
}

const NOT_A_DOCUMENT: &str = word("This file isn't a document of this app, or it is damaged");

impl Entry {
    pub fn setup(&self) -> &[String] {
        &self.setup
    }

    pub(crate) fn pending(id: u64, input: String) -> Self {
        Self { id, input, outcome: Outcome::Pending, live: false, setup: Vec::new(), unfolded: false }
    }

    /// It can't be calculated for now.
    pub(crate) fn refuse(&mut self, message: String) {
        self.outcome = Outcome::Error { message };
        // Unlike any real one, so that it is calculated again once possible.
        self.setup = vec![String::new()];
    }

    pub(crate) fn settle(&mut self, setup: Vec<String>, outcome: Outcome) {
        self.setup = setup;
        self.outcome = outcome;
    }
}

/// Giac's `infinity` has no sign, which few limits can be calculated with.
/// People mean `inf`, which the key ∞ writes.
fn signed_infinity(text: &str) -> String {
    const WORD: &str = "infinity";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(WORD) {
        let (before, after) = (&rest[..at], &rest[at + WORD.len()..]);
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let joined = part(before.chars().next_back().or(out.chars().next_back())) || part(after.chars().next());
        out.push_str(before);
        out.push_str(if joined { WORD } else { "inf" });
        rest = after;
    }
    out + rest
}

/// Giac writes the conditions of cases as `0>x`; people write `x<0`.
fn variables_first(text: &str) -> String {
    if !text.contains("piecewise(") {
        return text.into();
    }
    let edge = |c: char| matches!(c, '(' | ')' | ',' | ' ');
    let turned = |part: &str| -> Option<String> {
        let at = part.find(['<', '>'])?;
        let sign = if part[at + 1..].starts_with('=') { &part[at..at + 2] } else { &part[at..at + 1] };
        let (number, name) = (&part[..at], &part[at + sign.len()..]);
        let digits = number.strip_prefix('-').unwrap_or(number);
        let is_number = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '/');
        let other = if sign.starts_with('<') { sign.replace('<', ">") } else { sign.replace('>', "<") };
        (is_number && is_name(name)).then(|| format!("{name}{other}{number}"))
    };
    text.split_inclusive(edge)
        .map(|part| {
            let bare = part.trim_end_matches(edge);
            turned(bare).map_or_else(|| part.to_string(), |new| new + &part[bare.len()..])
        })
        .collect()
}

impl Plot {
    fn repair(&mut self) {
        self.starts.retain(|(x, y)| x.abs() < 1e12 && y.abs() < 1e12);
        self.starts.truncate(MAX_STARTS);
        self.begin = self.begin.clamp(-1_000_000, 1_000_000);
    }
}

/// A graph in the notes: a copy with its own part of the plane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub plots: Vec<Plot>,
    pub scatters: Vec<Scatter>,
    pub view: View,
    /// The height for a width of 1.
    pub ratio: f64,
    #[serde(flatten)]
    pub marks: Marks,
}

/// What Graphs shows besides the curves.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Marks {
    #[serde(default)]
    pub features: Option<FeatureSet>,
    #[serde(default)]
    pub area: Option<MarkedArea>,
    #[serde(default)]
    pub tangent: Option<MarkedTangent>,
}

/// From a graph to another one or to the x-axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkedArea {
    pub plot: u64,
    pub other: Option<u64>,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MarkedTangent {
    pub plot: u64,
    pub x: f64,
}

impl Marks {
    /// The same for copies of the graphs. What belongs to none of them is left out.
    fn moved(&self, copies: &BTreeMap<u64, u64>) -> Self {
        let to = |id: u64| copies.get(&id).copied();
        let area = self.area.clone().and_then(|a| {
            let other = match a.other {
                Some(other) => Some(to(other)?),
                None => None,
            };
            Some(MarkedArea { plot: to(a.plot)?, other, ..a })
        });
        let tangent = self.tangent.and_then(|t| Some(MarkedTangent { plot: to(t.plot)?, ..t }));
        Self { features: self.features, area, tangent }
    }
}

impl Graph {
    pub(crate) fn repair(&mut self) {
        self.plots.truncate(MAX_PLOTS);
        self.plots.iter_mut().for_each(Plot::repair);
        self.scatters.truncate(MAX_PLOTS);
        self.marks.area.take_if(|a| a.from.len().max(a.to.len()) > 1_000);
        self.marks.tangent.take_if(|t| !t.x.is_finite());
        if !self.view.is_valid() {
            self.view = DEFAULT_VIEW;
        }
    }
}

/// `width` stays and the height follows the shape, with the same middle.
pub(crate) fn heightened(view: View, factor: f64) -> View {
    let (middle, half) = ((view.ymin + view.ymax) / 2.0, (view.ymax - view.ymin) / 2.0 * factor);
    let new = View { ymin: middle - half, ymax: middle + half, ..view };
    if new.is_valid() { new } else { view }
}

impl Document {
    /// Makes the most of unusual values that a file may contain.
    fn repair(&mut self) {
        if !self.view.is_valid() {
            self.view = DEFAULT_VIEW;
        }
        self.view3 = self.view3.checked().unwrap_or_default();
        self.geometry.repair();
        self.sheet.repair();
        self.definitions.retain(|n, d| is_name(n) && !is_reserved(n) && d.params.iter().all(|p| is_name(p)));
        self.plots.truncate(MAX_PLOTS);
        self.plots.iter_mut().for_each(Plot::repair);
        self.scatters.truncate(MAX_PLOTS);
        self.scripts.retain(|s| check_script_name(&s.name).is_ok() && s.source.len() <= MAX_SCRIPT);
        self.scripts.truncate(MAX_SCRIPTS);
        let known = self.history.iter().map(|e| e.id).chain(self.plots.iter().map(|p| p.id));
        notes::repair(&mut self.notes);
        let known = known.chain(notes::ids(&self.notes));
        let last = known.chain(self.scatters.iter().map(|s| s.id)).max().unwrap_or(0);
        self.next_id = self.next_id.max(last.saturating_add(1)).min(u64::MAX / 2);
    }

    pub fn load(json: &str) -> Result<Self, String> {
        let file: serde_json::Value = serde_json::from_str(json).map_err(|_| tr!(NOT_A_DOCUMENT))?;
        match file.get("version").and_then(|v| v.as_u64()) {
            Some(1) => {}
            Some(_) => return Err(tr!("This document needs a newer version of the app")),
            None => return Err(tr!(NOT_A_DOCUMENT)),
        }
        let mut document: Self = serde_json::from_value(file).map_err(|_| tr!(NOT_A_DOCUMENT))?;
        // Files can come from anywhere, so nothing is assumed about them.
        document.repair();
        document.definitions.degrees = document.degrees;
        document.sheet_changed();
        document.follow_geometry();
        Ok(document)
    }

    pub fn save(&self) -> String {
        serde_json::to_string(self).expect("always serializes")
    }

    pub(crate) fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Definitions that `text` depends on, directly or not, sorted by name.
    pub(crate) fn dependencies(&self, text: &str) -> BTreeSet<&str> {
        let mut found = BTreeSet::new();
        let mut queue = names(text);
        while let Some(name) = queue.pop() {
            if let Some((key, d)) = self.definitions.get_key_value(&name) {
                if found.insert(key.as_str()) {
                    queue.extend(names(&d.body).into_iter().filter(|n| !d.params.contains(n)));
                }
            }
        }
        found
    }

    fn setup(&self, text: &str, variables: bool) -> Vec<String> {
        let used = self.dependencies(text);
        let mut all = names(text);
        all.extend(used.iter().flat_map(|n| names(&self.definitions[*n].body)));
        let columns: BTreeSet<String> = all.into_iter().filter(|n| self.sheet.named(n).is_some()).collect();
        let mut setup: Vec<String> = Vec::new();
        if self.degrees {
            setup.push(DEGREES.into());
        }
        setup.extend(columns.iter().map(|n| format!("{n}:={}", self.list_text(n))));
        setup.extend(used
            .into_iter()
            .map(|name| (name, &self.definitions[name]))
            .filter(|(_, d)| variables || !d.params.is_empty())
            .map(|(name, d)| {
                if d.params.is_empty() {
                    format!("{name}:=({})", d.body)
                } else {
                    format!("{name}({}):={}", d.params.join(","), d.body)
                }
            }));
        setup
    }

    /// A named column as a Giac list.
    fn list_text(&self, name: &str) -> String {
        let c = self.sheet.named(name).expect("a column name");
        let items: Vec<String> = self
            .values
            .get(c)
            .into_iter()
            .flatten()
            .map(|v| match v {
                Value::Number(v) => v.to_string(),
                _ => "undef".into(),
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    // The table

    /// Recalculates the table. Call after changing the sheet or a definition.
    pub fn sheet_changed(&mut self) {
        self.values = self.sheet.calculate(&self.definitions);
    }

    /// Numbers of a column; headings and gaps are skipped.
    pub fn numbers(&self, column: usize) -> Vec<f64> {
        self.values.get(column).into_iter().flatten().filter_map(as_number).collect()
    }

    /// Numbers of a column, and from another one how often each of them occurs.
    pub fn counted(&self, column: usize, counts: usize) -> Result<Vec<(f64, u64)>, String> {
        let cells = |c: usize| self.values.get(c).map(Vec::as_slice).unwrap_or_default();
        let numbers = cells(column).iter().enumerate().filter_map(|(row, v)| Some((row, as_number(v)?)));
        numbers
            .map(|(row, v)| match cells(counts).get(row).and_then(as_number) {
                Some(k) if k >= 0.0 && k.fract() == 0.0 && k <= 1e12 => Ok((v, k as u64)),
                _ => Err(tr!("{0} has to be a whole number: how often {1} occurs", format!("{}{}", letter(counts), row + 1), format_number(v, 8))),
            })
            .collect()
    }

    /// A column over time: gaps are zeros, and a heading is skipped.
    pub fn cash_flows(&self, column: usize) -> Result<Vec<f64>, String> {
        let cells = self.values.get(column).map(Vec::as_slice).unwrap_or_default();
        let end = cells.iter().rposition(|c| !matches!(c, Value::Empty)).map_or(0, |i| i + 1);
        let heading = matches!(cells.first(), Some(Value::Text(_)));
        let number = |(row, cell): (usize, &Value)| match cell {
            Value::Number(v) => Ok(*v),
            Value::Empty => Ok(0.0),
            _ => Err(tr!("{0} is not a number", format!("{}{}", letter(column), row + 1))),
        };
        cells[..end].iter().enumerate().skip(usize::from(heading)).map(number).collect()
    }

    /// Rows where both columns have a number.
    pub fn pairs(&self, x: usize, y: usize) -> Vec<(f64, f64)> {
        let empty = Vec::new();
        let column = |c: usize| self.values.get(c).unwrap_or(&empty);
        column(x).iter().zip(column(y)).filter_map(|(x, y)| Some((as_number(x)?, as_number(y)?))).collect()
    }

    pub fn column_title(&self, column: usize) -> String {
        match self.sheet.columns.get(column) {
            Some(c) if !c.name.is_empty() => c.name.clone(),
            _ => letter(column).to_string(),
        }
    }

    pub fn regression(&self, source: FitSource) -> Result<Fit, String> {
        let (x, y): (Vec<f64>, Vec<f64>) = self.pairs(source.x, source.y).into_iter().unzip();
        stats::fit_in(&x, &y, source.model, self.degrees)
    }

    /// The CAS decides whether a column name is usable: it has many built-in
    /// functions of its own.
    pub fn prepare_name(&self, column: usize, name: &str) -> Result<CasRequest, String> {
        let name = name.trim();
        if !is_name(name) {
            return Err(tr!("Use letters and digits, starting with a letter"));
        }
        if is_reserved(name) || name == "x" {
            return Err(tr!("{0} has another meaning: choose a longer name", name));
        }
        if name.len() == 1 && name.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(tr!("Single capitals are the columns themselves"));
        }
        if self.definitions.contains_key(name) {
            return Err(tr!("{0} is already defined in the calculator", name));
        }
        if self.sheet.named(name).is_some_and(|c| c != column) {
            return Err(tr!("Another column is called {0}", name));
        }
        Ok(CasRequest { setup: Vec::new(), input: format!("{name}:=[1,2]") })
    }

    pub fn name_column(
        &mut self,
        column: usize,
        name: &str,
        result: Option<Result<Evaluation, CasError>>,
    ) -> Result<(), String> {
        let name = name.trim();
        if !name.is_empty() {
            self.prepare_name(column, name)?;
            if !matches!(&result, Some(Ok(v)) if v.exact == "[1,2]") {
                return Err(tr!("{0} is a command in the CAS: choose another name", name));
            }
        }
        self.sheet.set_name(column, name)?;
        self.sheet_changed();
        Ok(())
    }

    /// Puts two columns on the graph, with a regression curve if wanted, and
    /// moves the view to the data.
    pub fn show_data(&mut self, x: usize, y: usize, model: Option<Model>) -> Result<(), String> {
        let points = self.pairs(x, y);
        if points.is_empty() {
            return Err(tr!("There are no pairs of numbers"));
        }
        let color = match self.scatters.iter_mut().find(|s| (s.x, s.y) == (x, y)) {
            Some(s) => {
                s.visible = true;
                s.color
            }
            None => {
                let (id, color) = (self.id(), self.free_color());
                self.scatters.push(Scatter { id, x, y, color, visible: true });
                color
            }
        };
        if let Some(model) = model {
            let source = FitSource { x, y, model };
            self.regression(source)?;
            // One curve per pair of columns: a new model replaces the old one.
            self.plots.retain(|p| !matches!(p.fit, Some(f) if (f.x, f.y) == (x, y)));
            if self.plots.len() >= MAX_PLOTS {
                return Err(tr!("At most {0} graphs", MAX_PLOTS));
            }
            let id = self.id();
            self.plots.push(Plot { id, expr: String::new(), color, visible: true, reduced: None, fit: Some(source), surface: false, kind: Kind::Function, range: None, starts: Vec::new(), begin: 0, first: Vec::new(), web: false });
        }
        let range = |v: Vec<f64>| {
            let (low, high) = v.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
            let margin = if high > low { 0.12 * (high - low) } else { 1.0 + 0.1 * high.abs() };
            (low - margin, high + margin)
        };
        let (xs, ys) = points.into_iter().unzip();
        let ((xmin, xmax), (ymin, ymax)) = (range(xs), range(ys));
        let view = View { xmin, xmax, ymin, ymax };
        if view.is_valid() {
            self.view = view;
        }
        Ok(())
    }

    fn free_color(&self) -> u8 {
        let used = |c: &u8| {
            self.plots.iter().filter(|p| p.color == *c && p.fit.is_none()).count()
                + self.scatters.iter().filter(|s| s.color == *c).count()
        };
        (0..COLORS).min_by_key(used).expect("not empty")
    }

    /// The formula of a graph; a regression is calculated from the data.
    pub fn plot_expr(&self, plot: &Plot) -> Result<String, String> {
        match plot.fit {
            Some(source) => self.regression(source).map(|f| f.expr),
            None => Ok(plot.expr.clone()),
        }
    }

    pub fn delete_definition(&mut self, name: &str) {
        self.definitions.remove(name);
        self.geometry.unlink(name);
        self.sheet_changed();
    }

    fn check_shapes(&self, text: &str) -> Result<(), String> {
        shapes::check(text, &self.definitions, &|name| self.sheet.named(name).is_some())
    }

    /// The CAS request for a line typed in the calculator.
    pub fn prepare(&self, input: &str) -> Result<CasRequest, String> {
        let mut request = self.request(input)?;
        // The definition of a function has no result yet.
        let function = matches!(parse_statement(input), Ok(Statement::Define { params: Some(_), .. }));
        if let Some(line) = self.numbers.line().filter(|_| !function) {
            request.setup.insert(usize::from(request.setup.first().is_some_and(|s| s == DEGREES)), line.into());
            request.input = with_complex(&request.input);
        }
        Ok(CasRequest { input: signed_infinity(&request.input), ..request })
    }

    fn request(&self, input: &str) -> Result<CasRequest, String> {
        Ok(match parse_statement(input)? {
            Statement::Calculate(text) => {
                self.check_shapes(text)?;
                units::request(self.setup(text, true), text, self.degrees)?
            }
            Statement::Define { params: Some(params), name, body } => {
                CasRequest { setup: Vec::new(), input: format!("{name}({}):={}", params.join(","), units::plain(body, self.degrees)?) }
            }
            Statement::Define { params: None, name, body } => {
                self.check_shapes(body)?;
                // `a:=a+1` needs the old value of `a`.
                let r = units::request(self.setup(body, true), body, self.degrees)?;
                CasRequest { input: format!("{name}:=({})", r.input), ..r }
            }
        })
    }

    /// Records a line and its result, and applies its definition.
    pub fn commit(&mut self, input: &str, result: Result<Evaluation, CasError>) -> u64 {
        let input = input.trim().to_string();
        let setup = self.prepare(&input).map(|r| r.setup).unwrap_or_default();
        let outcome = self.outcome(&input, &setup, result);
        let id = self.id();
        self.history.push(Entry { id, input, outcome, live: false, setup, unfolded: false });
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }
        id
    }

    /// What a line leads to, after applying its definition.
    pub(crate) fn outcome(&mut self, input: &str, setup: &[String], result: Result<Evaluation, CasError>) -> Outcome {
        settle(input, setup, result)
            .map_err(|e| message(&e))
            .and_then(|value| self.apply(input, value))
            .unwrap_or_else(|message| Outcome::Error { message })
    }

    /// Records a line that never reached the CAS.
    pub fn commit_error(&mut self, input: &str, message: String) -> u64 {
        let id = self.id();
        let outcome = Outcome::Error { message };
        self.history.push(Entry { id, input: input.trim().into(), outcome, live: false, setup: Vec::new(), unfolded: false });
        id
    }

    fn apply(&mut self, input: &str, value: Evaluation) -> Result<Outcome, String> {
        let (name, definition, outcome) = match parse_statement(input)? {
            Statement::Calculate(text) => {
                let value = self.with_units(text, value)?;
                return Ok(Outcome::Value { exact: variables_first(&value.exact), approx: value.approx });
            }
            Statement::Define { name, params: Some(params), body } => {
                let call = match params.len() {
                    1 => Some(format!("{name}(x)")),
                    2 => Some(format!("{name}(x,y)")),
                    _ => None,
                };
                let params = params.into_iter().map(String::from).collect();
                let definition = Definition { params, body: body.into(), approx: None };
                (name, definition, Outcome::Defined { call })
            }
            Statement::Define { name, params: None, body } => {
                let value = self.with_units(body, value)?;
                if value.exact.len() > MAX_VALUE_BYTES {
                    return Err(tr!("The value is too long to store"));
                }
                let definition = Definition {
                    params: Vec::new(),
                    body: value.exact.clone(),
                    approx: value.approx.clone(),
                };
                (name, definition, Outcome::Value { exact: value.exact, approx: value.approx })
            }
        };
        if definition.params.is_empty()
            && (names(&definition.body).iter().any(|n| n == name)
                || self.dependencies(&definition.body).contains(name))
        {
            return Err(tr!("{0} would be defined in terms of itself", name));
        }
        if self.sheet.named(name).is_some() {
            return Err(tr!("{0} is a column of the table", name));
        }
        self.definitions.insert(name.into(), definition);
        self.geometry.unlink(name);
        self.sheet_changed();
        Ok(outcome)
    }

    /// Puts the units back into a result.
    fn with_units(&self, text: &str, value: Evaluation) -> Result<Evaluation, String> {
        match units::read(text, &value.exact, self.degrees) {
            // `[[1.0,2.0]]` says nothing new about `[[1,2]]`.
            None if text.starts_with("rsolve(") => {
                // One formula doesn't need to be a list.
                let one = value.exact.strip_prefix('[').and_then(|t| t.strip_suffix(']')).filter(|t| split_items(t).len() == 1);
                Ok(Evaluation { exact: one.unwrap_or(&value.exact).into(), approx: None })
            }
            None => Ok(Evaluation { approx: value.approx.filter(|a| without_zeros(a) != value.exact), ..value }),
            Some(read) => read.map(|(exact, approx)| Evaluation { exact, approx }),
        }
    }

    /// How to get to a result, if it is one of the equations that have steps.
    pub fn steps(&self, entry: &Entry) -> Option<Worked> {
        let Outcome::Value { exact, .. } = &entry.outcome else { return None };
        let worked = work_out(&entry.input, &entry.setup, exact)?;
        // Compared with the answer that is on the screen already.
        let value = |text: &str| {
            let f = compile(text, &Definitions::new()).ok()?;
            Some(f.value(0.0)).filter(|v| v.is_finite() && *v == f.value(1.5))
        };
        let solved = ["solve(", "csolve("].iter().any(|s| entry.input.trim_start().starts_with(s));
        (!solved || worked.agrees(exact, value)).then_some(worked)
    }

    /// What to say about a result, besides itself. It is remembered, because
    /// every change of the document asks again.
    pub fn remarks(&self, entry: &Entry) -> Remarks {
        thread_local!(static SEEN: RefCell<HashMap<u64, Remarks>> = RefCell::default());
        let Outcome::Value { exact, approx } = &entry.outcome else { return Remarks::default() };
        let mut key = DefaultHasher::new();
        (&entry.input, &entry.setup, exact).hash(&mut key);
        let key = key.finish();
        if let Some(known) = SEEN.with_borrow(|s| s.get(&key).cloned()) {
            return known;
        }
        let pole = pole(&entry.input, &entry.setup, exact);
        let doubt = if pole.is_some() { None } else { doubt(&entry.input, &entry.setup, exact, approx.as_deref()) };
        let remarks = Remarks { steps: self.steps(entry).is_some(), pole, doubt };
        SEEN.with_borrow_mut(|s| {
            if s.len() > 4 * MAX_HISTORY {
                s.clear();
            }
            s.insert(key, remarks.clone());
        });
        remarks
    }

    pub fn steps_of(&self, id: u64) -> Result<(&Entry, Worked), String> {
        let entry = self.find_entry(id)?;
        let worked = self.steps(entry).ok_or_else(|| tr!("There are no steps for this"))?;
        Ok((entry, worked))
    }

    pub fn is_linked(&self, entry: &Entry) -> bool {
        matches!(parse_statement(&entry.input), Ok(Statement::Calculate(t)) if !self.setup(t, true).is_empty())
    }

    /// Live results that can't be calculated any more, such as `A+B` after `A`
    /// got another size.
    pub fn refuse_live(&mut self) {
        for i in 0..self.history.len() {
            if !self.history[i].live {
                continue;
            }
            if let Err(message) = self.prepare(&self.history[i].input) {
                self.history[i].refuse(message);
            }
        }
    }

    /// A live entry whose definitions have changed since it was calculated.
    pub fn is_stale(&self, entry: &Entry) -> bool {
        entry.live && self.prepare(&entry.input).is_ok_and(|r| r.setup != entry.setup)
    }

    /// In the history or in the notes.
    fn find_entry(&self, id: u64) -> Result<&Entry, String> {
        self.history.iter().find(|e| e.id == id).or_else(|| self.noted(id)).ok_or("no such entry".into())
    }

    fn entry(&mut self, id: u64) -> Result<&mut Entry, String> {
        self.history.iter_mut().find(|e| e.id == id).ok_or("no such entry".into())
    }

    pub fn prepare_entry(&self, id: u64) -> Result<CasRequest, String> {
        let entry = self.find_entry(id)?;
        self.prepare(&entry.input)
    }

    /// `setup` is the one the result was calculated with: definitions may have
    /// changed again in the meantime.
    pub fn update_entry(
        &mut self,
        id: u64,
        setup: Vec<String>,
        result: Result<Evaluation, CasError>,
    ) -> Result<(), String> {
        if self.noted(id).is_some() {
            self.update_noted(id, setup, result);
            return Ok(());
        }
        let input = self.entry(id)?.input.clone();
        let outcome = match settle(&input, &setup, result).map_err(|e| message(&e)).and_then(|v| self.with_units(&input, v)) {
            Ok(v) => Outcome::Value { exact: v.exact, approx: v.approx },
            Err(message) => Outcome::Error { message },
        };
        let entry = self.entry(id)?;
        entry.setup = setup;
        entry.outcome = outcome;
        Ok(())
    }

    pub fn set_live(&mut self, id: u64, live: bool) -> Result<(), String> {
        self.entry(id)?.live = live;
        Ok(())
    }

    /// Angles in degrees or radians. Variables keep their values; formulas,
    /// functions and graphs follow the unit, as on a pocket calculator.
    pub fn set_degrees(&mut self, degrees: bool) {
        if degrees == self.degrees {
            return;
        }
        self.degrees = degrees;
        self.definitions.degrees = degrees;
        for d in self.definitions.values_mut().filter(|d| d.params.is_empty()) {
            d.body = change_unit(&d.body, degrees);
        }
        if self.sheet.has_formulas() {
            self.sheet_changed();
        }
    }

    pub fn degrees(&self) -> bool {
        self.degrees
    }

    /// Whether an entry was calculated in degrees and that made a difference.
    pub fn in_degrees(&self, entry: &Entry) -> bool {
        entry.setup.first().is_some_and(|s| s == DEGREES)
            && (names(&entry.input).iter().chain(entry.setup.iter().flat_map(|s| names(s)).collect::<Vec<_>>().iter()))
                .any(|n| about_angles(n))
    }

    /// Whether a visible curve is one of angles in degrees, which needs a view
    /// that is wider than usual.
    pub fn has_wide_curves(&self) -> bool {
        self.degrees
            && self.plots.iter().filter(|p| p.visible && !p.surface && p.kind == Kind::Function).any(|p| {
                let used = self.dependencies(&p.expr);
                names(&p.expr).into_iter().chain(used.iter().flat_map(|n| names(&self.definitions[*n].body)))
                    .any(|n| about_angles(&n))
            })
    }

    pub fn set_variable(&mut self, name: &str, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err("invalid variable".into());
        }
        self.store(name, format_number(value, 10))?;
        self.geometry.unlink(name);
        Ok(())
    }

    /// Whether variables with these names can follow a measurement.
    pub fn check_links(&self, names: &[String]) -> Result<(), String> {
        let names: Vec<&str> = names.iter().map(String::as_str).filter(|n| !n.is_empty()).collect();
        for (i, name) in names.iter().enumerate() {
            self.can_store(name)?;
            if *name == "x" || *name == "y" {
                return Err(tr!("{0} is kept free for graphs and calculus; use another name", name));
            }
            if names[..i].contains(name) {
                return Err(tr!("Use a different name for each number"));
            }
        }
        Ok(())
    }

    /// Gives variables the numbers of the measurements that they follow.
    /// Answers whether something changed.
    pub fn follow_geometry(&mut self) -> bool {
        let mut changed = false;
        for (name, size) in self.geometry.linked() {
            let body = format_number(size, 10);
            if self.definitions.get(&name).is_some_and(|d| d.params.is_empty() && d.body == body) {
                continue;
            }
            match self.store(&name, body) {
                Ok(()) => changed = true,
                // A column or function has the name by now.
                Err(_) => self.geometry.unlink(&name),
            }
        }
        changed
    }

    /// After undo in the geometry: variables that were deleted or given
    /// another value since don't start to follow again.
    pub fn keep_unlinked(&mut self, before: &[(String, f64)]) {
        for (name, size) in self.geometry.linked() {
            let new = before.iter().all(|(n, _)| *n != name);
            let same = self.definitions.get(&name).is_some_and(|d| d.body == format_number(size, 10));
            if new && !same {
                self.geometry.unlink(&name);
            }
        }
    }

    /// Sets a variable from a script: a number, fraction or list of them.
    pub fn put(&mut self, name: &str, value: &str) -> Result<(), String> {
        // Scripts run elsewhere, so nothing is taken on trust.
        let is_number = |t: &str| {
            let (top, bottom) = t.split_once('/').unwrap_or((t, "1"));
            let plain = |t: &str| t.bytes().all(|b| b.is_ascii_digit() || b"+-.e".contains(&b));
            plain(top) && top.parse::<f64>().is_ok() && bottom.bytes().all(|b| b.is_ascii_digit()) && !bottom.is_empty()
        };
        let ok = match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            Some("") => true,
            Some(items) => items.split(',').all(is_number),
            None => is_number(value),
        };
        if !ok {
            return Err(tr!("{0}: only numbers and lists of numbers can be stored", name));
        }
        if name == "x" || name == "y" {
            return Err(tr!("{0} is kept free for graphs and calculus; use another name", name));
        }
        if value.len() > MAX_VALUE_BYTES {
            return Err(tr!("{0}: this list is too long to be stored", name));
        }
        self.store(name, value.into())?;
        self.geometry.unlink(name);
        Ok(())
    }

    /// The numbers and lists that scripts can read: variables, and columns by
    /// name and by letter. A variable hides a column with the same name.
    pub fn values(&self) -> BTreeMap<String, Shared> {
        let mut all = BTreeMap::new();
        for column in 0..self.sheet.columns.len() {
            let numbers = self.numbers(column);
            if !numbers.is_empty() {
                all.insert(letter(column).to_string(), Shared::List(numbers.clone()));
                all.insert(self.column_title(column), Shared::List(numbers));
            }
        }
        let number = |text: &str| parse(text).ok().and_then(|a| constant(&a, &self.definitions).ok()).filter(|v| v.is_finite());
        for (name, d) in self.definitions.iter().filter(|(_, d)| d.params.is_empty()) {
            let value = match d.body.trim().strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                Some("") => Some(Shared::List(Vec::new())),
                Some(items) => split_items(items).into_iter().map(number).collect::<Option<_>>().map(Shared::List),
                None => number(&d.body)
                    .or_else(|| d.approx.as_ref().and_then(|a| a.parse().ok()))
                    .map(Shared::Number),
            };
            match value {
                Some(value) => all.insert(name.clone(), value),
                None => all.remove(name),
            };
        }
        all
    }

    /// Changes a script, or adds it.
    pub fn set_script(&mut self, name: &str, source: &str) -> Result<(), String> {
        if source.len() > MAX_SCRIPT {
            return Err(tr!("This script is too long"));
        }
        if let Some(s) = self.scripts.iter_mut().find(|s| s.name == name) {
            s.source = source.into();
            return Ok(());
        }
        if self.scripts.len() >= MAX_SCRIPTS {
            return Err(tr!("At most {0} scripts", MAX_SCRIPTS));
        }
        check_script_name(name)?;
        self.scripts.push(Script { name: name.into(), source: source.into() });
        Ok(())
    }

    pub fn rename_script(&mut self, from: &str, to: &str) -> Result<(), String> {
        if from == to {
            return Ok(());
        }
        check_script_name(to)?;
        if self.scripts.iter().any(|s| s.name == to) {
            return Err(tr!("There is already a script {0}", to));
        }
        let script = self.scripts.iter_mut().find(|s| s.name == from).ok_or("no such script")?;
        script.name = to.into();
        Ok(())
    }

    fn can_store(&self, name: &str) -> Result<(), String> {
        if !is_name(name) || is_reserved(name) {
            return Err(tr!("{0} can't be the name of a variable", name));
        }
        if self.definitions.get(name).is_some_and(|d| !d.params.is_empty()) {
            return Err(tr!("{0} is a function", name));
        }
        if self.sheet.named(name).is_some() {
            return Err(tr!("{0} is a column of the table", name));
        }
        Ok(())
    }

    fn store(&mut self, name: &str, body: String) -> Result<(), String> {
        self.can_store(name)?;
        self.definitions.insert(name.into(), Definition { params: Vec::new(), body, approx: None });
        if self.sheet.has_formulas() {
            self.sheet_changed();
        }
        Ok(())
    }

    /// Adds a curve `y = expr`, or a surface `z = expr`.
    /// What was typed as a graph that isn't in the list yet.
    fn read_plot(&self, expr: &str, surface: bool) -> Result<Plot, String> {
        let text = validate(expr).map_err(|e| message(&e))?;
        if units::has_units(text) {
            return Err(tr!("Graphs can't have units; divide by the unit first"));
        }
        let (kind, text) = if surface {
            let right = text.strip_prefix('z').and_then(|t| t.trim_start().strip_prefix('='));
            (Kind::Function, right.unwrap_or(text).trim().to_string())
        } else {
            classify(text)?
        };
        validate(&text).map_err(|e| message(&e))?;
        let plot = Plot {
            id: 0, expr: text, color: 0, visible: true, reduced: None, fit: None, surface, kind, range: None,
            starts: Vec::new(), begin: 0, first: Vec::new(), web: false,
        };
        match self.compile_plot(&plot, &plot.expr) {
            Err(CompileError::Other(m)) => return Err(m),
            Err(CompileError::UnknownFunction(_)) if !surface => drop(curves::for_cas(kind, &plot.expr)?),
            _ => {}
        }
        Ok(plot)
    }

    pub fn add_plot(&mut self, expr: &str, surface: bool) -> Result<u64, String> {
        let plot = self.read_plot(expr, surface)?;
        if let Some(p) = self.plots.iter_mut().find(|p| p.fit.is_none() && p.surface == surface && p.expr == plot.expr) {
            p.visible = true;
            return Ok(p.id);
        }
        if self.plots.len() >= MAX_PLOTS {
            return Err(tr!("At most {0} graphs", MAX_PLOTS));
        }
        let color = self.free_color();
        let id = self.id();
        self.plots.push(Plot { id, color, ..plot });
        Ok(id)
    }

    /// Corrects a graph in its place. What belongs to it, such as the points of
    /// its solutions, stays as long as it is the same kind of curve.
    pub fn edit_plot(&mut self, id: u64, expr: &str, surface: bool) -> Result<(), String> {
        let new = self.read_plot(expr, surface)?;
        let old = self.plot(id)?.clone();
        if self.plots.iter().any(|p| p.id != id && p.fit.is_none() && p.surface == surface && p.expr == new.expr) {
            return Err(tr!("This graph is already in the list"));
        }
        let changed = if new.kind == old.kind && new.surface == old.surface {
            let web = old.web && Rule::read(&new.expr).is_ok_and(|r| r.has_web());
            Plot { expr: new.expr, reduced: None, fit: None, visible: true, web, ..old }
        } else {
            Plot { id, color: old.color, ..new }
        };
        *self.plots.iter_mut().find(|p| p.id == id).expect("found above") = changed;
        Ok(())
    }

    /// In Graphs or in the notes.
    fn plot(&self, id: u64) -> Result<&Plot, String> {
        self.plots.iter().chain(self.graphs().flat_map(|g| &g.plots)).find(|p| p.id == id).ok_or("no such graph".into())
    }

    fn view_of(&self, id: u64) -> View {
        self.graphs().find(|g| g.plots.iter().any(|p| p.id == id)).map_or(self.view, |g| g.view)
    }

    /// A copy of what Graphs shows, whose shape on the screen is `ratio`.
    pub(crate) fn copy_graph(&mut self, ratio: f64, marks: &Marks) -> Result<Graph, String> {
        let mut plots: Vec<Plot> = self.plots.iter().filter(|p| p.visible && !p.surface).cloned().collect();
        let mut scatters: Vec<Scatter> = self.scatters.iter().filter(|s| s.visible).cloned().collect();
        if plots.is_empty() && scatters.is_empty() {
            return Err(tr!("There is nothing to add yet: draw it in Graphs first"));
        }
        let mut copies = BTreeMap::new();
        for p in &mut plots {
            let id = self.id();
            copies.insert(std::mem::replace(&mut p.id, id), id);
        }
        scatters.iter_mut().for_each(|s| s.id = self.id());
        let own = (self.view.ymax - self.view.ymin) / (self.view.xmax - self.view.xmin);
        let ratio = if ratio.is_finite() && ratio > 0.0 { ratio } else { own };
        // Flatter than a phone. Circles stay round: with the same units on both
        // axes, some of the height is cut off. Otherwise all of it is squeezed.
        let flat = ratio.clamp(0.4, 0.8);
        let round = (own / ratio - 1.0).abs() < 0.02;
        let (view, ratio) = if round { self.cut(marks, flat / ratio, flat) } else { (self.view, flat) };
        Ok(Graph { plots, scatters, view, ratio, marks: marks.moved(&copies) })
    }

    /// Less of the view's height, but with everything that is marked in it, and
    /// the height for a width of 1.
    fn cut(&self, marks: &Marks, factor: f64, flat: f64) -> (View, f64) {
        let (all, cut) = (self.view, heightened(self.view, factor));
        let mut heights: Vec<f64> = Vec::new();
        if let Some(kind) = marks.features {
            heights.extend(self.features(kind).iter().map(|(_, f)| f.y));
        }
        if let Some(Ok(Some(t))) = marks.tangent.map(|t| self.tangent(t.plot, t.x)) {
            heights.push(t.y);
        }
        if let Some(Ok(a)) = marks.area.as_ref().map(|a| self.area(a.plot, a.other, &a.from, &a.to)) {
            heights.extend(a.points.iter().flat_map(|p| [p[1], p[2]]));
        }
        // What can't be seen in Graphs doesn't count.
        let seen = |y: f64| y > all.ymin && y < all.ymax;
        let low = heights.iter().copied().filter(|y| seen(*y)).fold(f64::INFINITY, f64::min);
        let high = heights.iter().copied().filter(|y| seen(*y)).fold(f64::NEG_INFINITY, f64::max);
        if low > high {
            return (cut, flat);
        }
        let space = 0.05 * (all.xmax - all.xmin);
        let (low, high) = ((low - space).max(all.ymin), (high + space).min(all.ymax));
        let height = (cut.ymax - cut.ymin).max(high - low);
        // As near to the middle as it can be. Not `clamp`, which panics if
        // rounding puts one end a little beyond the other.
        let ymin = cut.ymin.max(high - height).min(low);
        let new = View { ymin, ymax: ymin + height, ..all };
        if new.is_valid() { (new, height / (all.xmax - all.xmin)) } else { (cut, flat) }
    }

    /// Shows a graph from the notes in Graphs, instead of what was visible.
    /// Answers with what to mark there.
    pub(crate) fn open_graph(&mut self, graph: &Graph, ratio: f64) -> Result<Marks, String> {
        let mut copies = BTreeMap::new();
        let old = |all: &[Plot], p: &Plot| all.iter().position(|o| !o.surface && o.expr == p.expr && o.fit == p.fit && o.kind == p.kind);
        let mut plots = self.plots.clone();
        plots.iter_mut().filter(|p| !p.surface).for_each(|p| p.visible = false);
        for p in &graph.plots {
            let place = old(&plots, p);
            let id = place.map_or_else(|| self.id(), |i| plots[i].id);
            copies.insert(p.id, id);
            let shown = Plot { id, visible: true, ..p.clone() };
            match place {
                Some(i) => plots[i] = shown,
                None => plots.push(shown),
            }
        }
        // Hidden ones make room.
        while plots.len() > MAX_PLOTS {
            let Some(i) = plots.iter().position(|p| !p.visible && !p.surface) else {
                return Err(tr!("At most {0} graphs", MAX_PLOTS));
            };
            plots.remove(i);
        }
        self.plots = plots;
        self.scatters.iter_mut().for_each(|s| s.visible = false);
        for s in &graph.scatters {
            match self.scatters.iter_mut().find(|o| (o.x, o.y) == (s.x, s.y)) {
                Some(o) => o.visible = true,
                None => {
                    let id = self.id();
                    self.scatters.push(Scatter { id, visible: true, ..s.clone() });
                }
            }
        }
        let ratio = if ratio.is_finite() && ratio > 0.0 { ratio } else { graph.ratio };
        self.view = heightened(graph.view, ratio / graph.ratio);
        Ok(graph.marks.moved(&copies))
    }

    pub fn show_plot(&mut self, id: u64, visible: bool) -> Result<(), String> {
        let plot = self.plots.iter_mut().find(|p| p.id == id).ok_or("no such graph")?;
        plot.visible = visible;
        Ok(())
    }

    /// The value of what somebody typed into a small field, such as `1/6`.
    pub fn number(&self, name: &str, text: &str) -> Result<f64, String> {
        if text.trim().is_empty() {
            return Err(tr!("{0} is missing", name));
        }
        // Many phones offer a decimal comma.
        let text = if text.contains('(') { text.to_string() } else { text.replace(',', ".") };
        let ast = parse(&text).map_err(|e| format!("{name}: {}", e.0))?;
        let v = constant(&ast, &self.definitions).map_err(|m| format!("{name}: {m}"))?;
        if v.is_finite() { Ok(v) } else { Err(tr!("{0} isn't a number", name)) }
    }

    /// Variables stay symbolic, so moving a slider needs no new request.
    fn plot_request(&self, plot: &Plot) -> CasRequest {
        // Checked when the plot was added.
        let input = curves::for_cas(plot.kind, &plot.expr).unwrap_or_else(|_| plot.expr.clone());
        CasRequest { setup: self.setup(&plot.expr, false), input }
    }

    pub fn prepare_plot(&self, id: u64) -> Result<CasRequest, String> {
        Ok(self.plot_request(self.plot(id)?))
    }

    pub fn reduce_plot(
        &mut self,
        id: u64,
        setup: Vec<String>,
        result: Result<Evaluation, CasError>,
    ) -> Result<(), String> {
        let noted = notes::graphs_mut(&mut self.notes).flat_map(|g| &mut g.plots);
        let plot = self.plots.iter_mut().chain(noted).find(|p| p.id == id).ok_or("no such graph")?;
        let result = result.map(|v| v.exact).map_err(|e| message(&e));
        plot.reduced = Some(Reduced { setup, result });
        Ok(())
    }

    pub fn plot_state(&self, plot: &Plot) -> PlotState {
        let state = |result: Result<PlotState, CompileError>| match result {
            Ok(ready) => ready,
            Err(CompileError::Undefined(names)) => PlotState::Undefined(names),
            Err(e) => PlotState::Error(e.to_string()),
        };
        if plot.fit.is_some() {
            return match self.plot_expr(plot) {
                Ok(expr) => state(compile(&expr, &self.definitions.none()).map(PlotState::Ready)),
                Err(m) => PlotState::Error(m),
            };
        }
        match self.compile_plot(plot, &plot.expr) {
            Err(CompileError::UnknownFunction(_)) => match &plot.reduced {
                Some(r) if r.setup == self.plot_request(plot).setup => match &r.result {
                    Ok(answer) => match curves::from_cas(plot.kind, &plot.expr, answer) {
                        Some(text) => state(self.compile_plot(plot, &text)),
                        None => PlotState::Error(format!("unexpected answer: {answer}")),
                    },
                    Err(m) => PlotState::Error(m.clone()),
                },
                _ => PlotState::NeedsCas,
            },
            other => state(other),
        }
    }

    /// `text` is the plot's own or the CAS's version of it.
    fn compile_plot(&self, plot: &Plot, text: &str) -> Result<PlotState, CompileError> {
        let d = &self.definitions;
        if plot.surface {
            return compile2(text, d).map(PlotState::Surface);
        }
        match plot.kind {
            Kind::Function => compile(text, d).map(PlotState::Ready),
            Kind::Equation => Relation::compile(text, d).map(PlotState::Relation),
            Kind::Slope => Slope::compile(text, d).map(PlotState::Slope),
            Kind::Sequence => {
                let first: Result<Vec<f64>, String> =
                    self.first_terms(plot).iter().map(|t| self.number(&tr!("The first term"), t)).collect();
                let first = first.map_err(CompileError::Other)?;
                Sequence::compile(text, d, plot.begin, &first, plot.web).map(PlotState::Sequence)
            }
            Kind::Polar | Kind::Parametric => {
                let (from, to) = self.range(plot).map_err(CompileError::Other)?;
                Path::compile(plot.kind, text, d, from, to).map(PlotState::Path)
            }
        }
    }

    /// The given terms of a sequence, as text.
    pub fn first_terms(&self, plot: &Plot) -> Vec<String> {
        let order = Rule::read(&plot.expr).map_or(0, |r| r.order);
        (0..order).map(|i| plot.first.get(i).cloned().unwrap_or("1".into())).collect()
    }

    pub fn set_first(&mut self, id: u64, begin: &str, first: Vec<String>) -> Result<(), String> {
        let old = self.plot(id)?;
        let n = self.number("n", begin)?;
        if n.fract() != 0.0 || n.abs() > 1e6 {
            return Err(tr!("n has to be a whole number"));
        }
        let mut tidy = Vec::new();
        for (i, text) in first.iter().enumerate() {
            self.number(&format!("u({})", n as i64 + i as i64), text)?;
            tidy.push(if text.contains('(') { text.trim().to_string() } else { text.trim().replace(',', ".") });
        }
        let new = Plot { begin: n as i64, first: tidy, ..old.clone() };
        *self.plots.iter_mut().find(|p| p.id == id).expect("found above") = new;
        Ok(())
    }

    /// Changes between dots and a cobweb, with a view that suits it.
    pub fn set_web(&mut self, id: u64, web: bool, width: f64, height: f64) -> Result<(), String> {
        let plot = self.plots.iter_mut().find(|p| p.id == id && p.kind == Kind::Sequence).ok_or("no such sequence")?;
        plot.web = web;
        let begin = plot.begin as f64;
        if web {
            if let PlotState::Sequence(s) = self.plot_state(self.plot(id)?) {
                self.view = s.web_view(width, height).unwrap_or(self.view);
            }
        } else {
            self.view = View { xmin: begin - 2.0, xmax: begin + 18.0, ..self.view };
            self.view = self.fitted_view();
        }
        Ok(())
    }

    /// The number and value of the first `count` terms.
    pub fn terms(&self, id: u64, count: usize) -> Result<Vec<(i64, f64)>, String> {
        let plot = self.plot(id)?;
        match self.plot_state(plot) {
            PlotState::Sequence(s) => Ok(s.terms(plot.begin, plot.begin + count as i64 - 1)),
            PlotState::Error(m) => Err(m),
            _ => Err("nothing to show".into()),
        }
    }

    /// What to ask the CAS for `u(n)` without earlier terms.
    pub fn formula_request(&self, plot: &Plot) -> Option<String> {
        // The CAS would put their values into the question.
        if ["n", "u"].iter().any(|n| self.definitions.contains_key(*n)) {
            return None;
        }
        Rule::read(&plot.expr).ok()?.formula_request(plot.begin, &self.first_terms(plot))
    }

    /// Where a curve's parameter starts and ends, as text.
    pub fn range_text(&self, plot: &Plot) -> Option<(String, String)> {
        let usual = || ("0".to_string(), if self.degrees { "360" } else { "2*pi" }.to_string());
        matches!(plot.kind, Kind::Polar | Kind::Parametric).then(|| plot.range.clone().unwrap_or_else(usual))
    }

    fn range(&self, plot: &Plot) -> Result<(f64, f64), String> {
        let (from, to) = self.range_text(plot).ok_or("this graph has no parameter")?;
        let value = |text: &str| {
            let ast = parse(text).map_err(|e| e.0)?;
            constant(&ast, &self.definitions)
        };
        let (a, b) = (value(&from)?, value(&to)?);
        if !(a.is_finite() && b.is_finite() && a < b) {
            return Err(tr!("{0} has to go from a smaller to a larger number", PARAMETER));
        }
        Ok((a, b))
    }

    pub fn set_range(&mut self, id: u64, from: &str, to: &str) -> Result<(), String> {
        let old = self.plot(id)?;
        let tidy = |t: &str| validate(t).map(str::to_string).map_err(|e| message(&e));
        let new = Plot { range: Some((tidy(from)?, tidy(to)?)), ..old.clone() };
        self.range(&new)?;
        *self.plots.iter_mut().find(|p| p.id == id).expect("found above") = new;
        Ok(())
    }

    /// Moves a solution's starting point, or adds one.
    pub fn set_start(&mut self, id: u64, index: Option<usize>, x: f64, y: f64) -> Result<usize, String> {
        let plot = self.plots.iter_mut().find(|p| p.id == id && p.kind == Kind::Slope).ok_or("no such equation")?;
        if !(x.abs() < 1e12 && y.abs() < 1e12) {
            return Err(tr!("This point is too far away"));
        }
        match index {
            Some(i) => *plot.starts.get_mut(i).ok_or("no such solution")? = (x, y),
            None if plot.starts.len() >= MAX_STARTS => return Err(tr!("At most {0} solutions", MAX_STARTS)),
            None => plot.starts.push((x, y)),
        }
        Ok(index.unwrap_or(plot.starts.len() - 1))
    }

    pub fn remove_start(&mut self, id: u64, index: usize) {
        if let Some(p) = self.plots.iter_mut().find(|p| p.id == id).filter(|p| index < p.starts.len()) {
            p.starts.remove(index);
        }
    }

    /// Pixels for the screen; see [`crate::plot::sample`]. The parts of an
    /// inequality follow each other with a pair of infinities in between:
    /// lines, dashed lines, stripes of three numbers, and single short lines of
    /// four numbers for a field of slopes or a cobweb, and dots.
    pub fn curve(&self, id: u64, width: f64, height: f64) -> Vec<f32> {
        let view = self.view_of(id);
        match self.plot(id).map(|p| self.plot_state(p)) {
            Ok(PlotState::Ready(f)) => sample(&f, view, width, height),
            Ok(PlotState::Path(p)) => p.sample(view, width, height),
            Ok(PlotState::Relation(r)) => {
                let drawing = r.draw(view, width, height);
                let mut all = drawing.solid;
                for part in [drawing.dashed, drawing.stripes] {
                    all.extend([f32::INFINITY; 2]);
                    all.extend(part);
                }
                all
            }
            Ok(PlotState::Slope(s)) => {
                let starts = &self.plot(id).expect("found above").starts;
                let mut all = s.draw(view, width, height, starts);
                all.extend([f32::INFINITY; 6]);
                all.extend(s.field(view, width, height));
                all
            }
            Ok(PlotState::Sequence(s)) => {
                let [mut all, diagonal, web, dots] = s.draw(view, width, height);
                all.extend([f32::INFINITY; 2]);
                all.extend(diagonal);
                all.extend([f32::INFINITY; 4]);
                all.extend(web);
                all.extend([f32::INFINITY; 2]);
                all.extend(dots);
                all
            }
            _ => Vec::new(),
        }
    }

    /// The closest point of a curve that isn't a function of `x`.
    pub fn nearest(&self, id: u64, x: f64, y: f64, width: f64, height: f64) -> Result<(Near, String), String> {
        let plot = self.plot(id)?;
        let state = self.plot_state(plot);
        let near = match &state {
            PlotState::Path(p) => p.nearest(self.view, width, height, x, y),
            PlotState::Relation(r) => r.nearest(self.view, width, height, x, y),
            PlotState::Slope(s) => s.nearest(self.view, width, height, &plot.starts, x, y),
            PlotState::Sequence(s) => s.nearest(self.view, width, height, x, y),
            _ => None,
        };
        let mut near = near.ok_or("nothing to trace")?;
        // Zero is only found almost.
        let v = self.view;
        near.x = if near.x.abs() < 1e-6 * (v.xmax - v.xmin) { 0.0 } else { near.x };
        near.y = if near.y.abs() < 1e-6 * (v.ymax - v.ymin) { 0.0 } else { near.y };
        let number = |v| format_number(v, 5);
        let mut label = format!("({}, {})", number(near.x), number(near.y));
        if let (PlotState::Path(p), Some(t)) = (&state, near.t) {
            let radius = p.radius(t).map(|r| format!("  r = {}", number(r))).unwrap_or_default();
            label = format!("{label}  {PARAMETER} = {}{radius}", number(t));
        }
        if let (PlotState::Sequence(s), Some(n)) = (&state, near.t) {
            label = if s.is_web() {
                format!("u({n}) = {}  u({}) = {}", number(near.x), n + 1.0, number(near.y))
            } else {
                format!("u({n}) = {}", number(near.y))
            };
        }
        Ok((near, label))
    }

    /// The current view with a height that suits the visible graphs. Ignores
    /// the most extreme values, so a pole doesn't flatten everything else.
    pub fn fitted_view(&self) -> View {
        const N: usize = 1000;
        let v = self.view;
        let mut heights: Vec<f64> = Vec::new();
        for p in self.plots.iter().filter(|p| p.visible) {
            let part = |i: usize| i as f64 / N as f64;
            match self.plot_state(p) {
                PlotState::Ready(f) => heights.extend(
                    (0..=N).map(|i| f.value(v.xmin + (v.xmax - v.xmin) * part(i))).filter(|y| y.is_finite()),
                ),
                PlotState::Path(p) => heights.extend(
                    (0..=N)
                        .map(|i| p.point(p.from + (p.to - p.from) * part(i)))
                        .filter(|(x, y)| y.is_finite() && (v.xmin..=v.xmax).contains(x))
                        .map(|(_, y)| y),
                ),
                PlotState::Sequence(s) if !s.is_web() => heights.extend(
                    s.terms(v.xmin.max(-1e9) as i64, v.xmax.min(1e9) as i64).into_iter().map(|t| t.1).filter(|y| y.is_finite()),
                ),
                _ => {}
            }
        }
        if heights.is_empty() {
            return v;
        }
        heights.sort_by(f64::total_cmp);
        let (first, last) = (heights[0], heights[heights.len() - 1]);
        let (low, high) = (heights[heights.len() / 20], heights[(heights.len() - 1) * 19 / 20]);
        // Keep the full range unless the last few percent stretch it a lot.
        let calm = last - first <= 4.0 * (high - low);
        let (low, high) = if calm { (first, last) } else { (low, high) };
        let margin = if high > low { 0.1 * (high - low) } else { 1.0 };
        let fitted = View { ymin: low - margin, ymax: high + margin, ..v };
        if fitted.is_valid() { fitted } else { v }
    }

    pub fn trace(&self, id: u64, x: f64) -> Result<f64, String> {
        match self.plot_state(self.plot(id)?) {
            PlotState::Ready(f) => Ok(f.value(x)),
            _ => Err("nothing to trace".into()),
        }
    }

    /// The visible surfaces, ready to draw without the document.
    pub fn scene(&self, colors: &[Rgb]) -> Scene {
        let surfaces = self
            .plots
            .iter()
            .filter(|p| p.visible && p.surface)
            .filter_map(|p| match self.plot_state(p) {
                PlotState::Surface(f) => Some((p.id, f, colors[p.color as usize % colors.len()])),
                _ => None,
            })
            .collect();
        Scene { view: self.view3, surfaces }
    }

    /// Numeric variables that the visible curves or surfaces depend on.
    pub fn sliders(&self, surface: bool) -> Vec<(String, f64)> {
        self.variables_of(&self.plots, surface)
    }

    pub(crate) fn variables_of(&self, plots: &[Plot], surface: bool) -> Vec<(String, f64)> {
        let mut found: BTreeSet<&str> = BTreeSet::new();
        for p in plots.iter().filter(|p| p.visible && p.surface == surface) {
            let mut used = self.dependencies(&p.expr);
            if let Some((from, to)) = self.range_text(p) {
                used.remove(PARAMETER);
                used.extend(self.dependencies(&from));
                used.extend(self.dependencies(&to));
            }
            if p.kind == Kind::Sequence {
                let first = self.first_terms(p);
                first.iter().for_each(|t| used.extend(self.dependencies(t)));
                used.remove("n");
            }
            if matches!(p.kind, Kind::Equation | Kind::Slope) {
                used.remove("y");
            }
            found.extend(used);
        }
        found
            .into_iter()
            .filter(|n| *n != "x" && !(surface && *n == "y") && self.definitions[*n].params.is_empty())
            .filter_map(|n| {
                let value = compile(&self.definitions[n].body, &self.definitions.none()).ok()?.value(f64::NAN);
                value.is_finite().then(|| (n.to_string(), value))
            })
            .collect()
    }

    /// Features of the visible graphs, each with the graph it belongs to.
    /// `y = f(x)` graphs only.
    fn function(&self, id: u64) -> Result<Function, String> {
        match self.plot_state(self.plot(id)?) {
            PlotState::Ready(f) => Ok(f),
            _ => Err(tr!("This works with functions y = f(x)")),
        }
    }

    /// The straight line that touches a graph at `x`, as a formula, or `None`
    /// at a corner or a gap.
    pub fn tangent(&self, id: u64, x: f64) -> Result<Option<Tangent>, String> {
        let f = self.function(id)?;
        let at = f.dual(x);
        let h = 1e-6 * (1.0 + x.abs());
        let (left, right) = ((at.v - f.value(x - h)) / h, (f.value(x + h) - at.v) / h);
        let smooth = |side: f64| (side - at.d).abs() <= 1e-2 * (1.0 + at.d.abs());
        if !(at.v.is_finite() && at.d.is_finite() && smooth(left) && smooth(right)) {
            return Ok(None);
        }
        let start = at.v - at.d * x;
        let tidy = |v: f64| if v.abs() < 1e-9 * (1.0 + at.v.abs()) { 0.0 } else { v };
        let line = |digits: usize| {
            let (m, b) = (format_number(tidy(at.d), digits), format_number(tidy(start), digits));
            let slope = match m.as_str() {
                "0" => return b,
                "1" => "x".to_string(),
                "-1" => "-x".to_string(),
                m => format!("{m}*x"),
            };
            match b.strip_prefix('-') {
                _ if b == "0" => slope,
                Some(b) => format!("{slope}-{b}"),
                None => format!("{slope}+{b}"),
            }
        };
        Ok(Some(Tangent { slope: at.d, y: at.v, text: line(5), expr: line(10) }))
    }

    /// Two ends for an area: crossings around the middle of the view, if there
    /// are any.
    pub fn area_ends(&self, id: u64, other: Option<u64>) -> Result<(String, String), String> {
        let f = self.function(id)?;
        let v = self.view;
        let mut at: Vec<f64> = match other {
            Some(g) => analysis::intersections(&f, &self.function(g)?, v),
            None => analysis::zeros(&f, v),
        }
        .iter()
        .map(|p| p.x)
        .collect();
        at.sort_by(f64::total_cmp);
        let middle = (v.xmin + v.xmax) / 2.0;
        let around = at.windows(2).min_by(|a, b| {
            let far = |w: &[f64]| (w[0] + w[1] - 2.0 * middle).abs();
            far(a).total_cmp(&far(b))
        });
        let text = |x: f64| format_number(if x.abs() < 1e-9 { 0.0 } else { x }, 7);
        Ok(match around {
            Some(w) => (text(w[0]), text(w[1])),
            None => {
                let step = 10f64.powf(((v.xmax - v.xmin) / 10.0).log10().floor());
                let near = |x: f64| text((x / step).round() * step);
                (near(middle), near(middle + (v.xmax - v.xmin) / 5.0))
            }
        })
    }

    /// The area between a graph and the axis, or another graph.
    pub fn area(&self, id: u64, other: Option<u64>, from: &str, to: &str) -> Result<Area, String> {
        const COLUMNS: usize = 240;
        let f = self.function(id)?;
        let g = other.map(|g| self.function(g)).transpose()?;
        let (a, b) = (self.number(&tr!("From"), from)?, self.number(&tr!("To"), to)?);
        let below = |x: f64| g.as_ref().map_or(0.0, |g| g.value(x));
        let found = area::enclosed(&|x| f.value(x) - below(x), a, b);
        let points = (0..=COLUMNS)
            .map(|k| a + (b - a) * k as f64 / COLUMNS as f64)
            .map(|x| [x, f.value(x), below(x)])
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .collect();
        let label = |v: f64| format_number(v, 7);
        let body = match other {
            Some(g) => format!("{}-({})", self.plot_expr(self.plot(id)?)?, self.plot_expr(self.plot(g)?)?),
            None => self.plot_expr(self.plot(id)?)?,
        };
        Ok(Area {
            from: a,
            to: b,
            integral: found.map(|(v, _)| label(v)),
            size: found.map(|(_, v)| label(v)),
            exact: format!("integrate({body},x,{},{})", from.trim(), to.trim()),
            points,
        })
    }

    /// `f(x)` for several graphs, row by row. Gaps are empty.
    pub fn function_table(&self, ids: &[u64], from: &str, step: &str) -> Result<Vec<Vec<String>>, String> {
        const ROWS: usize = 101;
        let functions = ids.iter().map(|id| self.function(*id)).collect::<Result<Vec<_>, _>>()?;
        let (from, step) = (self.number(&tr!("From"), from)?, self.number(&tr!("Step"), step)?);
        if step == 0.0 {
            return Err(tr!("The step can't be 0"));
        }
        let row = |k: usize| {
            let x = from + step * k as f64;
            // 0.1 · 3 is 0.30000000000000004, and 0.1 − 0.1 not quite 0.
            let x = if x.abs() < 1e-9 * step.abs() { 0.0 } else { x };
            let y = functions.iter().map(|f| Some(f.value(x)).filter(|v| v.is_finite()).map_or(String::new(), |v| format_number(v, 7)));
            [format_number(x, 7)].into_iter().chain(y).collect()
        };
        Ok((0..ROWS).map(row).collect())
    }

    pub fn features(&self, kind: FeatureSet) -> Vec<(u64, Feature)> {
        self.features_of(&self.plots, self.view, kind)
    }

    pub(crate) fn features_of(&self, plots: &[Plot], view: View, kind: FeatureSet) -> Vec<(u64, Feature)> {
        let ready: Vec<(u64, Function)> = plots
            .iter()
            .filter(|p| p.visible)
            .filter_map(|p| match self.plot_state(p) {
                PlotState::Ready(f) => Some((p.id, f)),
                _ => None,
            })
            .collect();
        let mut all = Vec::new();
        for (i, (id, f)) in ready.iter().enumerate() {
            let found = match kind {
                FeatureSet::Zeros => analysis::zeros(f, view),
                FeatureSet::Extrema => analysis::extrema(f, view),
                FeatureSet::Intersections => ready[i + 1..]
                    .iter()
                    .flat_map(|(_, g)| analysis::intersections(f, g, view))
                    .collect(),
            };
            all.extend(found.into_iter().map(|p| (*id, p)));
        }
        all.truncate(analysis::MAX_FEATURES);
        all
    }
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(v) => Some(*v),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureSet {
    Zeros,
    Extrema,
    Intersections,
}

#[cfg(test)]
mod condition_tests {
    use super::variables_first;

    #[test]
    fn conditions_start_with_the_variable() {
        for (giac, shown) in [
            ("piecewise(0>x,-x,x>=0,x^2)", "piecewise(x<0,-x,x>=0,x^2)"),
            ("piecewise(((x>0) and (1>x)),x,2)", "piecewise(((x>0) and (x<1)),x,2)"),
            ("piecewise(-1/2<=t,0>a,1)", "piecewise(t>=-1/2,a<0,1)"),
            ("piecewise(a>x,1,2>3,4)", "piecewise(a>x,1,2>3,4)"),
            ("0>x", "0>x"),
        ] {
            assert_eq!(variables_first(giac), shown);
        }
    }
}
