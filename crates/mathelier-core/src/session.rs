//! JSON interface to a [`Document`], used by the app through JNI. Every
//! request gets `{"ok": ...}` or `{"error": "..."}`.

use crate::chance::{Area, Distribution, Family, Side, Tails};
use crate::editor::{Action, Editor};
use crate::finance::{self, by_year, internal_rates, payback, Line, Plan, Purpose, Unknown};
use crate::geometry::{Tool, Touch, Workshop, P};
use crate::inference::{self, Count, Findings, Sample};
use crate::math::to_json;
use crate::pretty::pretty;
use crate::shown::Format;
use crate::sheet::{letter, Sheet, Value as Cell};
use crate::steps::Worked;
use crate::stats::{self, box_plot, histogram, Model};
use crate::analysis::{zeros, Feature};
use crate::eval::compile;
use crate::notes::{NewNote, Notebook, Picture};
use crate::document::{CasRequest, Entry, Graph, Marks, Plot, Scatter, FitSource, Numbers, format_number, Document, FeatureSet, Outcome, PlotState};
use crate::curves::Kind;
use crate::plot::View;
use crate::sequence::Rule;
use crate::surface::{self, View3};
use crate::units::tidy;
use crate::words::set_words;
use cas_core::{CasError, Evaluation};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

type CasResult = Result<Evaluation, CasError>;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    /// With `changes`, only what changed in the history since the last time:
    /// a full one would take longer than moving a slider may.
    Snapshot {
        #[serde(default)]
        changes: bool,
    },
    Save,
    Load { document: String },
    Prepare { input: String },
    Commit { input: String, result: CasResult },
    /// The CAS process failed in a way it could not report itself.
    CommitError { input: String, message: String },
    PrepareEntry { id: u64 },
    UpdateEntry { id: u64, setup: Vec<String>, result: CasResult },
    SetLive { id: u64, live: bool },
    DeleteEntry { id: u64 },
    /// What the CAS has to check before steps are shown.
    PrepareSteps { id: u64 },
    /// The steps, if the checks passed.
    Steps { id: u64, result: CasResult },
    ClearHistory,
    SetVariable { name: String, value: f64 },
    SetDegrees { degrees: bool },
    SetNumbers { numbers: Numbers },
    /// How results are shown.
    SetFormat { format: Format },
    DeleteDefinition { name: String },
    AddPlot { expr: String, #[serde(default)] surface: bool },
    SetView3 { view: View3 },
    /// The surface point at a pixel.
    Pick { width: usize, height: usize, x: f32, y: f32 },
    /// The pixel of the point of a surface above `x`, `y`.
    Locate { id: u64, width: usize, height: usize, x: f64, y: f64 },
    EditPlot { id: u64, expr: String, #[serde(default)] surface: bool },
    PreparePlot { id: u64 },
    ReducePlot { id: u64, setup: Vec<String>, result: CasResult },
    ShowPlot { id: u64, visible: bool },
    DeletePlot { id: u64 },
    /// Where the parameter of a curve starts and ends.
    SetRange { id: u64, from: String, to: String },
    /// The first terms of a sequence.
    SetFirst { id: u64, begin: String, first: Vec<String> },
    SetWeb { id: u64, web: bool, width: f64, height: f64 },
    Terms { id: u64, count: usize },
    SetView { view: View },
    FitView,
    /// A point that a solution of a differential equation goes through.
    SetStart { id: u64, index: Option<usize>, x: f64, y: f64 },
    /// The same with typed values, such as `1/3`.
    TypeStart { id: u64, index: usize, x: String, y: String },
    RemoveStart { id: u64, index: usize },
    Trace { id: u64, x: f64 },
    /// The closest point of a curve that isn't a function of `x`.
    Nearest { id: u64, x: f64, y: f64, width: f64, height: f64 },
    Geometry,
    GeometryTool { tool: Tool },
    GeometryTap { touch: Touch },
    /// Starts a drag; answers with what it moves, if anything.
    GeometryGrab { touch: Touch },
    GeometryDrag { id: u64, touch: Touch, by: P },
    /// The measurement here, to use its numbers in the calculator.
    GeometryMeasured { touch: Touch },
    GeometryLink { id: u64, names: Vec<String> },
    /// The angle or factor of the image here.
    GeometryAmount { touch: Touch },
    /// `text` is a number or an expression for one.
    GeometrySetAmount { id: u64, text: String },
    /// Passes changed measurements on to their variables.
    GeometryFollow,
    GeometryUndo,
    GeometryRedo,
    GeometryClear,
    /// `width` is that of the screen in dp, if it changed.
    GeometryView { view: View, width: Option<f64> },
    /// The page with notes.
    Notes,
    /// Below another one, or at the end.
    AddNote { kind: NewNote, text: String, after: Option<u64> },
    /// A copy of what Graphs or Geometry shows. `ratio` is the height of the
    /// graph on the screen for a width of 1, and `marks` what it shows besides curves.
    AddPicture { kind: Picture, after: Option<u64>, ratio: f64, marks: Marks },
    /// The same for a picture that is there already.
    TakePicture { id: u64, ratio: f64, marks: Marks },
    ReshapePicture { id: u64, higher: bool },
    /// Shows it in Graphs or Geometry, where it can be changed.
    OpenPicture { id: u64, ratio: f64 },
    NoteDrawing { id: u64 },
    /// A line of the calculator with its result.
    AddResult { entry: u64, unfolded: bool },
    /// Shows or hides the steps.
    UnfoldNote { id: u64, unfolded: bool },
    SetNote { id: u64, text: String },
    SetNoteTitle { id: u64, title: bool },
    MoveNote { id: u64, up: bool },
    DeleteNote { id: u64 },
    /// Nobody types in a note any more. If it is empty, it goes away.
    NoteTyped,
    NotesUndo,
    NotesRedo,
    Scripts,
    /// Changes a script, or adds it.
    SetScript { name: String, source: String },
    RenameScript { from: String, to: String },
    DeleteScript { name: String },
    /// Everything the Python process needs to run a script.
    PrepareScript { name: String },
    /// Stores a value from a script.
    Put { name: String, value: String },
    Features { kind: FeatureSet },
    Tangent { id: u64, x: f64 },
    AreaEnds { id: u64, other: Option<u64> },
    Area { id: u64, other: Option<u64>, from: String, to: String },
    /// A table of functions.
    Values { ids: Vec<u64>, from: String, step: String },
    /// Translations of the messages; none for English.
    SetWords { words: HashMap<String, String> },
    /// Formula for a line of text.
    Render { text: String },
    Table,
    SetCell { column: usize, row: usize, text: String },
    Paste { column: usize, row: usize, text: String },
    /// The whole table, separated by tabs.
    Copy,
    UndoTable,
    ClearTable,
    ClearColumn { column: usize },
    PrepareName { column: usize, name: String },
    NameColumn { column: usize, name: String, result: Option<CasResult> },
    SetFormula { column: usize, formula: String },
    /// `counts` is a column that says how often each value occurs.
    /// `width` of the histogram's bars, if not a usual one.
    Statistics { column: usize, counts: Option<usize>, #[serde(default)] width: String },
    /// Columns side by side on one scale.
    Boxes { columns: Vec<usize> },
    Compare { x: usize, y: usize, model: Model },
    /// The y of a fitted curve at `at`, or where the curve has the y `at`:
    /// within the data if possible.
    Predict { x: usize, y: usize, model: Model, at: String, back: bool },
    /// The probability of an interval; an empty end is infinity.
    Chance { family: Family, params: Vec<String>, from: String, to: String },
    /// The interval on one side, or in the middle, with this probability.
    Quantile { family: Family, params: Vec<String>, area: String, side: Side },
    Infer(Inference),
    /// A loan or savings with one unknown.
    Finance(Finance),
    /// Every payment of it, or every year.
    Payments { yearly: bool, plan: Finance, extra: Option<Extra> },
    /// What paying more of a loan saves.
    PayMore { plan: Finance, extra: Extra },
    CompareLoans { first: Finance, second: Finance },
    ConvertRate { rate: String, compounds: String, from_effective: bool },
    CashFlows { column: usize, rate: String },
    ShowData { x: usize, y: usize, model: Option<Model> },
    ShowScatter { id: u64, visible: bool },
    DeleteScatter { id: u64 },
    Edit { field: Field, action: Action },
    /// The text of an editor. If something is missing, moves the cursor there.
    EditorText { field: Field },
}

#[derive(Debug, Deserialize)]
struct Finance {
    purpose: Purpose,
    unknown: Unknown,
    amount: String,
    rate: String,
    count: String,
    payment: String,
    end: String,
    per_year: u32,
    /// How often a year interest is added; 0 for as often as payments.
    compounds: u32,
    early: bool,
}

/// Repayments on top of the plan, as typed. Empty ones are zero.
#[derive(Debug, Deserialize)]
struct Extra {
    every: String,
    once: String,
    /// With which payment the single one comes.
    at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Procedure {
    Mean,
    TwoMeans,
    Paired,
    Proportion,
    TwoProportions,
    Independence,
    Goodness,
    Correlation,
}

/// A column of the table, or what somebody knows about the values.
#[derive(Deserialize)]
#[serde(untagged)]
enum Measured {
    Column { column: usize },
    Known { n: String, mean: String, sd: String },
}

/// A test and what it is about; the rest may be missing.
#[derive(Deserialize)]
struct Inference {
    test: Procedure,
    #[serde(default)]
    samples: Vec<Measured>,
    /// Successes and trials.
    #[serde(default)]
    counts: Vec<(String, String)>,
    #[serde(default)]
    columns: Vec<usize>,
    #[serde(default)]
    supposed: String,
    /// The standard deviation, if it is known for sure.
    #[serde(default)]
    sigma: String,
    side: Side,
    /// In percent.
    level: String,
}

/// The app's input fields.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Field {
    Calculator,
    Graph,
    Surface,
    Notes,
}

#[derive(Default)]
pub struct Session {
    pub document: Document,
    editors: [Editor; 4],
    table_undo: Vec<Sheet>,
    workshop: Workshop,
    notebook: Notebook,
    format: Format,
    /// Entries as they were sent last, as hashes.
    sent: HashMap<u64, u64>,
}

const MAX_UNDO: usize = 50;

impl Session {
    pub fn call(&mut self, request: &str) -> String {
        let answer = match serde_json::from_str(request) {
            Ok(request) => self.handle(request),
            Err(e) => Err(format!("bad request: {e}")),
        };
        match answer {
            Ok(value) => json!({ "ok": value }),
            Err(message) => json!({ "error": message }),
        }
        .to_string()
    }

    /// Changes the table, keeping the old one for undo.
    fn change_table(&mut self, change: impl FnOnce(&mut Sheet) -> Result<(), String>) -> Result<Value, String> {
        let before = self.document.sheet.clone();
        change(&mut self.document.sheet)?;
        if self.document.sheet != before {
            self.keep_for_undo(before);
            self.document.sheet_changed();
        }
        Ok(Value::Null)
    }

    fn keep_for_undo(&mut self, before: Sheet) {
        self.table_undo.push(before);
        if self.table_undo.len() > MAX_UNDO {
            self.table_undo.remove(0);
        }
    }

    fn handle(&mut self, request: Request) -> Result<Value, String> {
        let request = match request {
            Request::SetCell { column, row, text } => {
                return self.change_table(|t| t.set_cell((column, row), &text));
            }
            Request::Paste { column, row, text } => {
                return self.change_table(|t| t.paste((column, row), &text));
            }
            Request::SetFormula { column, formula } => {
                return self.change_table(|t| t.set_formula(column, &formula));
            }
            Request::ClearColumn { column } => {
                return self.change_table(|t| {
                    t.clear_column(column);
                    Ok(())
                });
            }
            Request::ClearTable => {
                return self.change_table(|t| {
                    *t = Sheet::default();
                    Ok(())
                });
            }
            Request::NameColumn { column, name, result } => {
                let before = self.document.sheet.clone();
                self.document.name_column(column, &name, result)?;
                self.keep_for_undo(before);
                return Ok(Value::Null);
            }
            Request::UndoTable => {
                if let Some(before) = self.table_undo.pop() {
                    // A name may have been taken in the calculator since.
                    let mut before = before;
                    for c in &mut before.columns {
                        if self.document.definitions.contains_key(&c.name) {
                            c.name.clear();
                        }
                    }
                    self.document.sheet = before;
                    self.document.sheet_changed();
                }
                return Ok(Value::Null);
            }
            Request::Geometry => {
                let g = &self.document.geometry;
                return Ok(json!({
                    "objects": self.workshop.drawn(g), "hint": self.workshop.hint(g), "view": g.view,
                    "can_undo": self.workshop.can_undo(), "can_redo": self.workshop.can_redo(),
                }));
            }
            Request::GeometryTool { tool } => {
                self.workshop.choose(tool);
                return Ok(Value::Null);
            }
            Request::GeometryTap { touch } => {
                return Ok(json!(self.workshop.tap(&mut self.document.geometry, touch)?));
            }
            Request::GeometryGrab { touch } => {
                return Ok(json!(self.workshop.grab(&self.document.geometry, touch)));
            }
            Request::GeometryDrag { id, touch, by } => {
                self.workshop.drag(&mut self.document.geometry, id, touch, by);
                return Ok(Value::Null);
            }
            Request::GeometryMeasured { touch } => return Ok(json!(self.document.geometry.measured(&touch))),
            Request::GeometryLink { id, names } => {
                self.document.check_links(&names)?;
                self.workshop.link(&mut self.document.geometry, id, names);
                self.document.follow_geometry();
                return Ok(Value::Null);
            }
            Request::GeometryAmount { touch } => return Ok(json!(self.document.geometry.amount(&touch))),
            Request::GeometrySetAmount { id, text } => {
                let value = self.document.number(&tr!("Number"), &text.trim().replace(',', "."))?;
                self.workshop.set_amount(&mut self.document.geometry, id, value)?;
                return Ok(Value::Null);
            }
            Request::GeometryFollow => return Ok(json!(self.document.follow_geometry())),
            Request::GeometryUndo => {
                let before = self.document.geometry.linked();
                self.workshop.undo(&mut self.document.geometry);
                self.document.keep_unlinked(&before);
                return Ok(Value::Null);
            }
            Request::GeometryRedo => {
                let before = self.document.geometry.linked();
                self.workshop.redo(&mut self.document.geometry);
                self.document.keep_unlinked(&before);
                return Ok(Value::Null);
            }
            Request::GeometryClear => {
                self.workshop.clear(&mut self.document.geometry);
                return Ok(Value::Null);
            }
            Request::Scripts => return Ok(json!(self.document.scripts)),
            Request::SetScript { name, source } => {
                self.document.set_script(&name, &source)?;
                return Ok(Value::Null);
            }
            Request::RenameScript { from, to } => {
                self.document.rename_script(&from, &to)?;
                return Ok(Value::Null);
            }
            Request::DeleteScript { name } => {
                self.document.scripts.retain(|s| s.name != name);
                return Ok(Value::Null);
            }
            Request::PrepareScript { name } => {
                let d = &self.document;
                let script = d.scripts.iter().find(|s| s.name == name).ok_or("no such script")?;
                let others = d.scripts.iter().filter(|s| s.name != name);
                let others: Map<String, Value> = others.map(|s| (s.name.clone(), json!(s.source))).collect();
                return Ok(json!({
                    "name": script.name, "source": script.source, "scripts": others, "values": d.values(),
                    "definitions": d.definitions, "degrees": d.definitions.degrees,
                }));
            }
            Request::Put { name, value } => {
                self.document.put(&name, &value)?;
                return Ok(Value::Null);
            }
            Request::GeometryView { view, width } => {
                if let Some(width) = width.filter(|w| *w > 0.0) {
                    self.document.geometry.width = width;
                }
                if view.is_valid() {
                    self.document.geometry.view = view;
                }
                return Ok(json!(self.document.geometry.view));
            }
            other => other,
        };
        let d = &mut self.document;
        let done = Value::Null;
        Ok(match request {
            Request::SetCell { .. }
            | Request::Paste { .. }
            | Request::SetFormula { .. }
            | Request::ClearColumn { .. }
            | Request::ClearTable
            | Request::NameColumn { .. }
            | Request::UndoTable
            | Request::Scripts
            | Request::SetScript { .. }
            | Request::RenameScript { .. }
            | Request::DeleteScript { .. }
            | Request::PrepareScript { .. }
            | Request::Put { .. }
            | Request::Geometry
            | Request::GeometryTool { .. }
            | Request::GeometryTap { .. }
            | Request::GeometryGrab { .. }
            | Request::GeometryDrag { .. }
            | Request::GeometryMeasured { .. }
            | Request::GeometryLink { .. }
            | Request::GeometryAmount { .. }
            | Request::GeometrySetAmount { .. }
            | Request::GeometryFollow
            | Request::GeometryUndo
            | Request::GeometryRedo
            | Request::GeometryClear
            | Request::GeometryView { .. } => unreachable!("handled above"),
            Request::Table => table(d),
            Request::Copy => json!(copy(d)),
            Request::PrepareName { column, name } => json!(d.prepare_name(column, &name)?),
            Request::Statistics { column, counts, width } => {
                let sample = match counts {
                    Some(counts) => stats::Sample::new(d.counted(column, counts)?),
                    None => stats::Sample::of(&d.numbers(column)),
                };
                let sample = sample.ok_or_else(|| tr!("There are no numbers in this column"))?;
                let width = match width.trim() {
                    "" => None,
                    text => Some(d.number(&tr!("Bar width"), text)?),
                };
                statistics(&sample, width)?
            }
            Request::Boxes { columns } => columns
                .into_iter()
                .filter_map(|column| {
                    let sample = stats::Sample::of(&d.numbers(column))?;
                    let s = sample.summary();
                    Some(json!({
                        "column": column, "summary": s, "box": box_plot(&sample, &s), "violin": sample.violin(&s),
                        "n": s.n.to_string(), "mean": format_number(s.mean, 6), "median": format_number(s.median, 6),
                        "sd": s.sample_sd.map(|v| format_number(v, 6)),
                    }))
                })
                .collect(),
            Request::Compare { x, y, model } => {
                let points = d.pairs(x, y);
                let fit = d.regression(FitSource { x, y, model });
                json!({
                    "expr": fit.as_ref().ok().map(|f| &f.expr),
                    "short": fit.as_ref().ok().map(|f| &f.short),
                    "residuals": fit.as_ref().ok().map(|f| residuals(&points, &f.shape)),
                    "points": points,
                    "r2": fit.as_ref().ok().and_then(|f| f.r2).map(|v| format_number(v, 6)),
                    "r": fit.as_ref().ok().and_then(|f| f.r).map(|v| format_number(v, 6)),
                    "error": fit.as_ref().err(),
                })
            }
            Request::Predict { x, y, model, at, back } => predict(d, FitSource { x, y, model }, &at, back)?,
            Request::Chance { family, params, from, to } => {
                let distribution = distribution(d, family, &params)?;
                let end = |name: &str, text: &str| match text.trim() {
                    "" => Ok(None),
                    text => d.number(name, text).map(Some),
                };
                let (from, to) = (end(&tr!("From"), &from)?, end(&tr!("To"), &to)?);
                let p = distribution.between(from.unwrap_or(f64::NEG_INFINITY), to.unwrap_or(f64::INFINITY));
                chance(&distribution, p, &[(from, to)])
            }
            Request::Quantile { family, params, area, side } => {
                let distribution = distribution(d, family, &params)?;
                let p = d.number(&tr!("The probability"), &area)?;
                if !(p > 0.0 && p < 1.0) {
                    return Err(tr!("The probability has to be between 0 and 1"));
                }
                let rest = (1.0 - p) / 2.0;
                let left = |p: f64| Some(distribution.quantile(Tails { left: p, right: 1.0 - p }));
                let right = |q: f64| Some(distribution.quantile(Tails { left: 1.0 - q, right: q }));
                let area = match side {
                    Side::Less => (None, left(p)),
                    Side::Greater if family.is_discrete() => (right(p).map(|k| k + 1.0), None),
                    Side::Greater => (right(p), None),
                    Side::Both => (left(rest), right(rest)),
                };
                let p = distribution.between(area.0.unwrap_or(f64::NEG_INFINITY), area.1.unwrap_or(f64::INFINITY));
                chance(&distribution, p, &[area])
            }
            Request::Infer(wanted) => infer(d, wanted)?,
            Request::Finance(wanted) => finance(d, &wanted)?,
            Request::PayMore { plan, extra } => pay_more(d, &plan, &extra)?,
            Request::CompareLoans { first, second } => compare_loans(d, &first, &second)?,
            Request::Payments { yearly, plan, extra } => {
                let (plan, _) = solved(d, &plan)?;
                let mut lines = match extra {
                    Some(extra) => lines_with(d, &plan, &extra)?,
                    None => plan.lines(),
                };
                if yearly {
                    lines = by_year(&lines, plan.per_year as usize);
                }
                lines.iter().map(|l| json!([l.number, money(l.payment), money(l.interest), money(l.balance)])).collect()
            }
            Request::ConvertRate { rate, compounds, from_effective } => {
                let rate = amount(d, &tr!("The interest rate"), &rate)?;
                let n = amount(d, "n", &compounds)?;
                if !(n >= 1.0 && n.fract() == 0.0 && n <= 1e6) {
                    return Err(tr!("n has to be a whole number"));
                }
                let limit = if from_effective { -100.0 } else { -100.0 * n };
                if !(rate > limit && rate <= 100_000.0) {
                    return Err(tr!("This interest rate isn't possible"));
                }
                let (nominal, yearly) = if from_effective {
                    (finance::nominal(rate, n), rate)
                } else {
                    (rate, finance::effective(rate, n))
                };
                let double = if yearly > 0.0 { 2f64.ln() / (yearly / 100.0).ln_1p() } else { f64::NAN };
                let mut lines = vec![(tr!("Rate for each period"), percent_of(nominal / n))];
                if double.is_finite() {
                    lines.push((tr!("Years until the money doubles"), format_number(double, 4)));
                }
                json!({ "result": percent_of(if from_effective { nominal } else { yearly }), "lines": lines })
            }
            Request::CashFlows { column, rate } => cash_flows(d, column, &rate)?,
            Request::ShowData { x, y, model } => {
                d.show_data(x, y, model)?;
                json!(d.view)
            }
            Request::ShowScatter { id, visible } => {
                d.scatters.iter_mut().filter(|s| s.id == id).for_each(|s| s.visible = visible);
                done
            }
            Request::DeleteScatter { id } => {
                d.scatters.retain(|s| s.id != id);
                done
            }
            Request::SetWords { words } => {
                set_words(words);
                done
            }
            Request::Render { text } => to_json(&tidy(pretty(&text)), None),
            Request::Edit { field, action } => {
                let editor = &mut self.editors[field as usize];
                editor.apply(action);
                editor.to_json()
            }
            Request::EditorText { field } => {
                let editor = &mut self.editors[field as usize];
                match editor.text() {
                    Ok(text) => json!({ "text": text }),
                    Err(message) => {
                        editor.go_to_gap();
                        json!({ "missing": message, "editor": editor.to_json() })
                    }
                }
            }
            Request::Snapshot { changes } => {
                d.refuse_live();
                let mut all = snapshot(d, self.format);
                if changes {
                    let Value::Array(entries) = all["history"].take() else { unreachable!() };
                    all["ids"] = d.history.iter().map(|e| e.id).collect();
                    let before = std::mem::take(&mut self.sent);
                    let changed = d.history.iter().zip(entries).filter(|(e, value)| {
                        let mut hasher = DefaultHasher::new();
                        value.to_string().hash(&mut hasher);
                        let new = hasher.finish();
                        self.sent.insert(e.id, new);
                        before.get(&e.id) != Some(&new)
                    });
                    all["history"] = changed.map(|(_, value)| value).collect();
                }
                all
            }
            Request::Save => json!(d.save()),
            Request::SetFormat { format } => {
                self.format = format;
                done
            }
            Request::SetNumbers { numbers } => {
                d.numbers = numbers;
                done
            }
            Request::SetDegrees { degrees } => {
                d.set_degrees(degrees);
                done
            }
            Request::Load { document } => {
                *d = Document::load(&document)?;
                self.table_undo.clear();
                self.workshop = Workshop::default();
                self.notebook = Notebook::default();
                done
            }
            Request::Notes => {
                let format = self.format;
                json!({
                    "notes": d.notes_json(format, |d, e| entry_json(d, e, format), graph_json),
                    "can_undo": self.notebook.can_undo(), "can_redo": self.notebook.can_redo(),
                })
            }
            Request::AddNote { kind, text, after } => json!(self.notebook.add(d, kind, &text, after)?),
            Request::AddPicture { kind, after, ratio, marks } => {
                json!(self.notebook.add_picture(d, kind, after, ratio, &marks)?)
            }
            Request::TakePicture { id, ratio, marks } => {
                self.notebook.take_again(d, id, ratio, &marks)?;
                done
            }
            Request::ReshapePicture { id, higher } => {
                self.notebook.reshape(d, id, higher)?;
                done
            }
            Request::OpenPicture { id, ratio } => {
                json!(d.open_noted(id, ratio, &mut self.workshop)?)
            }
            Request::NoteDrawing { id } => json!(d.noted_drawing(id)?),
            Request::AddResult { entry, unfolded } => json!(self.notebook.add_result(d, entry, unfolded)?),
            Request::UnfoldNote { id, unfolded } => {
                self.notebook.unfold(d, id, unfolded)?;
                done
            }
            Request::SetNote { id, text } => {
                self.notebook.set(d, id, &text)?;
                done
            }
            Request::SetNoteTitle { id, title } => {
                self.notebook.set_title(d, id, title)?;
                done
            }
            Request::MoveNote { id, up } => {
                self.notebook.shift(d, id, up)?;
                done
            }
            Request::DeleteNote { id } => {
                self.notebook.delete(d, id)?;
                done
            }
            Request::NoteTyped => {
                self.notebook.done_typing(d);
                done
            }
            Request::NotesUndo => {
                self.notebook.undo(d);
                done
            }
            Request::NotesRedo => {
                self.notebook.redo(d);
                done
            }
            Request::Prepare { input } => json!(d.prepare(&input)?),
            Request::Commit { input, result } => json!(d.commit(&input, result)),
            Request::CommitError { input, message } => json!(d.commit_error(&input, message)),
            Request::PrepareEntry { id } => json!(d.prepare_entry(id)?),
            Request::PrepareSteps { id } => {
                let (entry, worked) = d.steps_of(id)?;
                json!(CasRequest { setup: Worked::setup(entry.setup()), input: worked.request() })
            }
            Request::Steps { id, result } => {
                let (_, mut worked) = d.steps_of(id)?;
                for answer in &mut worked.answers {
                    answer.approx = answer.approx.as_deref().map(|a| self.format.apply(a));
                }
                match result {
                    Ok(v) if worked.passes(&v.exact) => json!(worked),
                    _ => return Err(tr!("These steps couldn't be checked, so they aren't shown")),
                }
            }
            Request::UpdateEntry { id, setup, result } => {
                d.update_entry(id, setup, result)?;
                done
            }
            Request::SetLive { id, live } => {
                d.set_live(id, live)?;
                done
            }
            Request::DeleteEntry { id } => {
                d.history.retain(|e| e.id != id);
                done
            }
            Request::ClearHistory => {
                d.history.clear();
                done
            }
            Request::SetVariable { name, value } => {
                d.set_variable(&name, value)?;
                done
            }
            Request::DeleteDefinition { name } => {
                d.delete_definition(&name);
                done
            }
            Request::AddPlot { expr, surface } => json!(d.add_plot(&expr, surface)?),
            Request::SetView3 { view } => {
                if let Some(view) = view.checked() {
                    d.view3 = view;
                }
                json!(d.view3)
            }
            Request::Pick { width, height, x, y } => {
                json!(surface::pick(&d.scene(&[[0; 3]]), width, height, x, y))
            }
            Request::Locate { id, width, height, x, y } => {
                let scene = d.scene(&[[0; 3]]);
                let found = scene.surfaces.iter().find(|s| s.0 == id).map(|s| s.1.value(x, y));
                let z = found.filter(|z| z.is_finite()).ok_or("nothing there")?;
                json!({
                    "at": surface::locate(&scene, width, height, x, y, z),
                    "label": format!("({}, {}, {})", format_number(x, 4), format_number(y, 4), format_number(z, 5)),
                })
            }
            Request::EditPlot { id, expr, surface } => {
                d.edit_plot(id, &expr, surface)?;
                Value::Null
            }
            Request::PreparePlot { id } => json!(d.prepare_plot(id)?),
            Request::ReducePlot { id, setup, result } => {
                d.reduce_plot(id, setup, result)?;
                done
            }
            Request::ShowPlot { id, visible } => {
                d.show_plot(id, visible)?;
                done
            }
            Request::DeletePlot { id } => {
                d.plots.retain(|p| p.id != id);
                done
            }
            Request::SetRange { id, from, to } => {
                d.set_range(id, &from, &to)?;
                done
            }
            Request::SetFirst { id, begin, first } => {
                d.set_first(id, &begin, first)?;
                done
            }
            Request::SetWeb { id, web, width, height } => {
                d.set_web(id, web, width, height)?;
                json!(d.view)
            }
            Request::Terms { id, count } => d
                .terms(id, count)?
                .into_iter()
                .map(|(n, v)| json!([n, if v.is_finite() { format_number(v, 10) } else { "–".into() }]))
                .collect(),
            Request::SetStart { id, index, x, y } => json!(d.set_start(id, index, x, y)?),
            Request::TypeStart { id, index, x, y } => {
                let (x, y) = (d.number("x", &x)?, d.number("y", &y)?);
                json!(d.set_start(id, Some(index), x, y)?)
            }
            Request::RemoveStart { id, index } => {
                d.remove_start(id, index);
                done
            }
            Request::SetView { view } => {
                if view.is_valid() {
                    d.view = view;
                }
                json!(d.view)
            }
            Request::FitView => {
                d.view = d.fitted_view();
                json!(d.view)
            }
            Request::Trace { id, x } => {
                let y = d.trace(id, x)?;
                json!({
                    "y": y.is_finite().then_some(y),
                    "label": format!("({}, {})", format_number(x, 5), format_number(y, 5)),
                })
            }
            Request::Nearest { id, x, y, width, height } => {
                let (near, label) = d.nearest(id, x, y, width, height)?;
                json!({ "x": near.x, "y": near.y, "distance": near.distance, "label": label })
            }
            Request::Tangent { id, x } => json!(d.tangent(id, x)?),
            Request::AreaEnds { id, other } => json!(d.area_ends(id, other)?),
            Request::Area { id, other, from, to } => json!(d.area(id, other, &from, &to)?),
            Request::Values { ids, from, step } => json!(d.function_table(&ids, &from, &step)?),
            Request::Features { kind } => d
                .features(kind)
                .into_iter()
                .map(|(plot, f)| feature_json(plot, &f))
                .collect(),
        })
    }
}

fn entry_json(d: &Document, e: &Entry, format: Format) -> Value {
    let remarks = d.remarks(e);
    let warning = remarks.pole.map(|(x, at)| {
        tr!("Careful: the function has a pole at {0}, so this integral has no value", format!("{x} = {at}"))
    });
    let warning = warning.or(remarks.doubt.map(|v| tr!("Careful: calculating it another way gives {0}", v)));
    let shown = match &e.outcome {
        Outcome::Value { exact, approx } => {
            let (exact, approx) = format.result(exact, approx.as_deref());
            json!({ "exact": exact, "approx": approx })
        }
        _ => Value::Null,
    };
    json!({
        "shown": shown,
        "id": e.id, "input": e.input, "outcome": e.outcome, "live": e.live,
        "linked": d.is_linked(e), "stale": d.is_stale(e), "degrees": d.in_degrees(e),
        "steps": remarks.steps, "warning": warning,
    })
}

fn plot_json(d: &Document, p: &Plot) -> Value {
    let (state, error, undefined) = match d.plot_state(p) {
        PlotState::Ready(_) | PlotState::Surface(_) | PlotState::Path(_) | PlotState::Relation(_)
        | PlotState::Slope(_) | PlotState::Sequence(_) => ("ready", None, Vec::new()),
        PlotState::NeedsCas => ("needs_cas", None, Vec::new()),
        PlotState::Undefined(names) => {
            ("undefined", Some(tr!("{0} has no value", names.join(", "))), names)
        }
        PlotState::Error(m) => ("error", Some(m), Vec::new()),
    };
    json!({
        "id": p.id, "expr": d.plot_expr(p).unwrap_or_else(|_| "?".into()), "fit": p.fit.is_some(), "surface": p.surface,
        "shown": p.fit.and_then(|f| d.regression(f).ok()).map(|f| f.short), "color": p.color, "visible": p.visible,
        "starts": p.starts.iter().map(|(x, y)| json!({
            "x": x, "y": y, "label": format!("({}, {})", format_number(*x, 4), format_number(*y, 4)),
        })).collect::<Vec<_>>(),
        "kind": p.kind, "range": d.range_text(p).map(|(from, to)| [from, to]),
        "sequence": (p.kind == Kind::Sequence).then(|| json!({
            "begin": p.begin, "first": d.first_terms(p), "web": p.web, "formula": d.formula_request(p),
            "can_web": Rule::read(&p.expr).is_ok_and(|r| r.has_web()),
        })),
        "state": state, "error": error, "undefined": undefined,
    })
}

fn scatter_json(d: &Document, s: &Scatter) -> Value {
    json!({
        "id": s.id, "color": s.color, "visible": s.visible, "points": d.pairs(s.x, s.y),
        "title": tr!("{0} against {1}", d.column_title(s.y), d.column_title(s.x)),
    })
}

fn variables_json(all: Vec<(String, f64)>) -> Value {
    all.into_iter()
        .map(|(name, value)| json!({ "name": name, "value": value, "label": format_number(value, 4) }))
        .collect()
}

fn feature_json(plot: u64, f: &Feature) -> Value {
    json!({
        "plot": plot, "kind": f.kind, "x": f.x, "y": f.y,
        "label": format!("({}, {})", format_number(f.x, 6), format_number(f.y, 6)),
    })
}

/// A graph of the notes.
fn graph_json(d: &Document, g: &Graph) -> Value {
    let features = g.marks.features.map(|kind| d.features_of(&g.plots, g.view, kind)).unwrap_or_default();
    let area = g.marks.area.as_ref().and_then(|a| Some((a, d.area(a.plot, a.other, &a.from, &a.to).ok()?)));
    let tangent = g.marks.tangent.and_then(|t| Some((t, d.tangent(t.plot, t.x).ok()??)));
    json!({
        "area": area.map(|(a, found)| json!({ "plot": a.plot, "from": a.from, "to": a.to, "found": found })),
        "tangent": tangent.map(|(t, line)| json!({ "x": t.x, "line": line })),
        "view": g.view, "ratio": g.ratio,
        "plots": g.plots.iter().map(|p| plot_json(d, p)).collect::<Value>(),
        "scatters": g.scatters.iter().map(|s| scatter_json(d, s)).collect::<Value>(),
        "features": features.iter().map(|(plot, f)| feature_json(*plot, f)).collect::<Value>(),
        "variables": variables_json(d.variables_of(&g.plots, false)),
    })
}

fn snapshot(d: &Document, format: Format) -> Value {
    let history: Value = d
        .history
        .iter()
        .map(|e| entry_json(d, e, format))
        .collect();
    let plots: Value = d
        .plots
        .iter()
        .map(|p| plot_json(d, p))
        .collect();
    let definitions: Value = d
        .definitions
        .iter()
        .map(|(name, def)| {
            let left = if def.params.is_empty() { name.clone() } else { format!("{name}({})", def.params.join(",")) };
            json!({ "name": name, "text": format!("{left}:={}", def.body) })
        })
        .collect();
    let scatters: Value = d
        .scatters
        .iter()
        .map(|s| scatter_json(d, s))
        .collect();
    json!({
        "scatters": scatters, "degrees": d.degrees(), "numbers": d.numbers, "wide": d.has_wide_curves(),
        "history": history, "plots": plots, "definitions": definitions,
        "sliders": variables_json(d.sliders(false)), "sliders3": variables_json(d.sliders(true)), "view": d.view, "view3": d.view3,
    })
}

fn table(d: &Document) -> Value {
    d.sheet
        .columns
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let cells: Value = d.values[i]
                .iter()
                .enumerate()
                .map(|(row, v)| {
                    let (shown, kind) = match v {
                        Cell::Empty => (String::new(), "empty"),
                        Cell::Number(v) => (format_number(*v, 8), "number"),
                        Cell::Text(t) => (t.clone(), "text"),
                        Cell::Error(m) => (m.clone(), "error"),
                    };
                    json!({ "typed": c.cells.get(row).map_or("", |s| s), "shown": shown, "kind": kind })
                })
                .collect();
            json!({
                "letter": letter(i).to_string(), "name": c.name, "formula": c.formula,
                "numbers": d.numbers(i).len(), "cells": cells,
            })
        })
        .collect()
}

fn distribution(d: &Document, family: Family, params: &[String]) -> Result<Distribution, String> {
    let names = family.parameters();
    let values: Result<Vec<f64>, String> = names.iter().zip(params).map(|(n, p)| d.number(n, p)).collect();
    Distribution::new(family, &values?)
}

/// What a distribution looks like, with areas to shade.
fn chance(distribution: &Distribution, p: f64, areas: &[Area]) -> Value {
    let label = |v: f64| format_number(v, 6);
    json!({
        "probability": label(p), "discrete": distribution.family.is_discrete(),
        "from": areas[0].0.map(label), "to": areas[0].1.map(label), "areas": areas,
        "mean": distribution.mean().map(label), "sd": distribution.sd().map(label), "picture": distribution.picture(),
    })
}

/// `1234567.891` as `1 234 567.89`, with spaces that don't break.
fn money(v: f64) -> String {
    let text = format!("{:.2}", v.abs());
    let (whole, cents) = text.split_once('.').expect("two decimals");
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    let sign = if v < 0.0 && text != "0.00" { "-" } else { "" };
    format!("{sign}{out}.{cents}")
}

fn percent_of(v: f64) -> String {
    format!("{} %", format_number(v, 7))
}

/// A number that people may write as `200 000`.
fn amount(d: &Document, name: &str, text: &str) -> Result<f64, String> {
    let plain = text.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || ".,-".contains(c));
    let text: String = text.chars().filter(|c| !plain || !c.is_whitespace()).collect();
    d.number(name, &text)
}

/// Money or a count, which people also write as `200,000`, `200.000` or
/// `1.234,56`. Nobody writes cents with three digits.
fn cash(d: &Document, name: &str, text: &str) -> Result<f64, String> {
    amount(d, name, &ungrouped(text).unwrap_or_else(|| text.into()))
}

/// Without the marks between thousands, if there are any.
fn ungrouped(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mark = text.chars().find(|c| ",.".contains(*c))?;
    let (whole, cents) = match text.find(if mark == ',' { '.' } else { ',' }) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (&text[..], None),
    };
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let mut groups = whole.split(mark);
    let first = groups.next()?;
    let start = (1..=3).contains(&first.len()) && !first.starts_with('0') && digits(first);
    let fits = start && groups.all(|g| g.len() == 3 && digits(g)) && cents.is_none_or(digits);
    fits.then(|| format!("{}.{}", whole.replace(mark, ""), cents.unwrap_or("0")))
}

fn solved(d: &Document, w: &Finance) -> Result<(Plan, f64), String> {
    let value = |this: Unknown, name: String, text: &str| {
        match this {
            _ if this == w.unknown => Ok(0.0),
            Unknown::Rate => amount(d, &name, text),
            _ => cash(d, &name, text),
        }
    };
    let loan = w.purpose == Purpose::Loan;
    let mut plan = Plan {
        purpose: w.purpose,
        amount: value(Unknown::Amount, if loan { tr!("The loan") } else { tr!("The start") }, &w.amount)?,
        rate: value(Unknown::Rate, tr!("The interest rate"), &w.rate)?,
        count: value(Unknown::Count, tr!("The number of payments"), &w.count)?,
        payment: value(Unknown::Payment, if loan { tr!("The payment") } else { tr!("The deposit") }, &w.payment)?,
        end: value(Unknown::End, tr!("The end"), &w.end)?,
        per_year: w.per_year.clamp(1, 366).into(),
        compounds: if w.compounds == 0 { w.per_year } else { w.compounds }.clamp(1, 366).into(),
        early: w.early,
    };
    let found = plan.solve(w.unknown)?;
    Ok((plan, found))
}

fn finance(d: &Document, w: &Finance) -> Result<Value, String> {
    let (plan, found) = solved(d, w)?;
    let lines = plan.lines();
    let listed = plan.count.ceil() as usize == lines.len();
    let mut facts = Vec::new();
    let mut note = Value::Null;
    if listed {
        let paid: f64 = lines.iter().map(|l| l.payment).sum();
        if plan.purpose == Purpose::Loan {
            facts.push((tr!("Paid in total"), money(paid + plan.end)));
            facts.push((tr!("Of which interest"), money(paid + plan.end - plan.amount)));
        } else {
            facts.push((tr!("Deposited in total"), money(plan.amount + paid)));
            facts.push((tr!("Interest earned"), money(plan.end - plan.amount - paid)));
        }
        if plan.count.fract() != 0.0 {
            let last = lines.last().map_or(0.0, |l| l.payment);
            note = json!(tr!("{0} payments, of which the last is only {1}", lines.len(), money(last)));
        }
    }
    facts.push((tr!("Duration in years"), format_number(plan.count.ceil() / plan.per_year, 4)));
    facts.push((tr!("Effective yearly rate"), percent_of(plan.effective())));
    let points = balances(&plan, &lines);
    let result = match w.unknown {
        Unknown::Rate => percent_of(found),
        Unknown::Count => format_number(found, 6),
        _ => money(found),
    };
    Ok(json!({
        "result": result, "lines": facts, "note": note,
        "points": if listed { json!(points) } else { json!([]) },
    }))
}

/// Enough years and balances for a picture.
fn balances(plan: &Plan, lines: &[Line]) -> Vec<(f64, f64)> {
    let step = lines.len().div_ceil(240).max(1);
    let shown = lines.iter().filter(|l| l.number % step == 0 || l.number == lines.len());
    [(0.0, plan.amount)].into_iter().chain(shown.map(|l| (l.number as f64 / plan.per_year, l.balance))).collect()
}

fn listed(plan: &Plan) -> Result<(), String> {
    if plan.count.ceil() as usize <= finance::MAX_ROWS { Ok(()) } else { Err(tr!("These are too many payments for this")) }
}

fn lines_with(d: &Document, plan: &Plan, extra: &Extra) -> Result<Vec<Line>, String> {
    listed(plan)?;
    let value = |name: String, text: &str| if text.trim().is_empty() { Ok(0.0) } else { cash(d, &name, text) };
    let (every, once) = (value(tr!("More with every payment"), &extra.every)?, value(tr!("Once"), &extra.once)?);
    if every < 0.0 || once < 0.0 {
        return Err(tr!("Amounts can't be negative"));
    }
    let at = if once == 0.0 { 1.0 } else { amount(d, &tr!("With payment number"), &extra.at)? };
    if !(at >= 1.0 && at <= plan.count.ceil() && at.fract() == 0.0) {
        return Err(tr!("The payment number has to be a whole number from 1 to {0}", plan.count.ceil()));
    }
    Ok(plan.lines_with(every, once, at as usize))
}

fn interest_of(lines: &[Line]) -> f64 {
    lines.iter().map(|l| l.interest).sum()
}

fn pay_more(d: &Document, w: &Finance, extra: &Extra) -> Result<Value, String> {
    let (plan, _) = solved(d, w)?;
    let (before, after) = (plan.lines(), lines_with(d, &plan, extra)?);
    let years = |k: usize| format_number(k as f64 / plan.per_year, 3);
    let facts = [
        (tr!("Number of payments"), tr!("{0} instead of {1}", after.len(), before.len())),
        (tr!("Years saved"), years(before.len() - after.len())),
        (tr!("Of which interest"), money(interest_of(&after))),
    ];
    // Rounding may leave −0.00.
    let saved = (interest_of(&before) - interest_of(&after)).max(0.0);
    Ok(json!({ "result": money(saved), "lines": facts, "note": null, "points": balances(&plan, &after) }))
}

fn compare_loans(d: &Document, first: &Finance, second: &Finance) -> Result<Value, String> {
    let named = |name: &str, w: &Finance| {
        let (plan, _) = solved(d, w).map_err(|e| format!("{name}: {e}"))?;
        listed(&plan)?;
        Ok::<_, String>((plan, plan.lines()))
    };
    let (a, b) = (named("A", first)?, named("B", second)?);
    let row = |name: String, f: &dyn Fn(&Plan, &[Line]) -> String| json!([name, f(&a.0, &a.1), f(&b.0, &b.1)]);
    let rows = [
        row(tr!("Loan"), &|p, _| money(p.amount)),
        row(tr!("Payment"), &|p, _| money(p.payment)),
        row(tr!("Payments a year"), &|p, _| format_number(p.per_year, 4)),
        row(tr!("Duration in years"), &|p, l| format_number(l.len() as f64 / p.per_year, 4)),
        row(tr!("Effective yearly rate"), &|p, _| format!("{} %", format_number(p.effective(), 4))),
        row(tr!("Of which interest"), &|_, l| money(interest_of(l))),
        row(tr!("Paid in total"), &|p, l| money(l.iter().map(|l| l.payment).sum::<f64>() + p.end)),
    ];
    let less = interest_of(&a.1) - interest_of(&b.1);
    let result = if less.abs() < 0.005 {
        tr!("Both cost the same interest")
    } else {
        tr!("Loan {0} costs {1} less interest", if less > 0.0 { "B" } else { "A" }, money(less.abs()))
    };
    Ok(json!({ "result": result, "rows": rows, "first": balances(&a.0, &a.1), "second": balances(&b.0, &b.1) }))
}

fn cash_flows(d: &Document, column: usize, rate: &str) -> Result<Value, String> {
    let flows = d.cash_flows(column)?;
    if flows.len() < 2 {
        return Err(tr!("Cash flows need at least two rows"));
    }
    let rate = amount(d, &tr!("The interest rate"), rate)?;
    if rate <= -100.0 {
        return Err(tr!("This interest rate isn't possible"));
    }
    let value = finance::present_value(rate, &flows);
    if !value.is_finite() {
        return Err(tr!("These numbers are too large"));
    }
    let rates = internal_rates(&flows);
    let note = match rates.len() {
        0 => Some(tr!("There is no internal rate of return.")),
        1 => None,
        _ => Some(tr!("There are several internal rates of return, so none of them is a good guide.")),
    };
    let mut lines = Vec::new();
    if !rates.is_empty() {
        let all: Vec<String> = rates.iter().take(4).map(|r| percent_of(*r)).collect();
        lines.push((tr!("Internal rate of return"), all.join("; ")));
    }
    lines.push((tr!("Sum"), money(flows.iter().sum())));
    if let Some(n) = payback(&flows) {
        lines.push((tr!("Paid back after"), format_number(n, 3)));
    }
    Ok(json!({ "result": money(value), "lines": lines, "note": note }))
}

fn infer(d: &Document, w: Inference) -> Result<Value, String> {
    let sample = |i: usize| -> Result<Sample, String> {
        match w.samples.get(i).ok_or_else(|| tr!("Choose the values to test"))? {
            Measured::Column { column } => Sample::of(&d.numbers(*column)),
            Measured::Known { n, mean, sd } => Sample {
                n: d.number("n", n)?,
                mean: d.number(&tr!("The mean"), mean)?,
                sd: d.number(&tr!("The standard deviation"), sd)?,
            }
            .checked(),
        }
    };
    let count = |i: usize| -> Result<Count, String> {
        let (hits, n) = w.counts.get(i).ok_or_else(|| tr!("Type successes and trials"))?;
        Count { hits: d.number(&tr!("Successes"), hits)?, n: d.number(&tr!("Trials"), n)? }.checked()
    };
    let pairs = || match w.columns[..] {
        [x, y] if x != y => Ok(d.pairs(x, y)),
        _ => Err(tr!("Choose two different columns")),
    };
    let supposed = || d.number(&tr!("The supposed value"), &w.supposed);
    let level = d.number(&tr!("The confidence level"), &w.level)? / 100.0;
    let found: Findings = match w.test {
        Procedure::Mean => {
            let sigma = if w.sigma.trim().is_empty() { None } else { Some(d.number("σ", &w.sigma)?) };
            inference::one_mean(sample(0)?, supposed()?, sigma, w.side, level)?
        }
        Procedure::TwoMeans => inference::two_means(sample(0)?, sample(1)?, supposed()?, w.side, level)?,
        Procedure::Paired => inference::paired(&pairs()?, supposed()?, w.side, level)?,
        Procedure::Proportion => inference::one_proportion(count(0)?, supposed()?, w.side, level)?,
        Procedure::TwoProportions => inference::two_proportions(count(0)?, count(1)?, w.side, level)?,
        Procedure::Independence => {
            let columns: Vec<Vec<f64>> = w.columns.iter().map(|c| d.numbers(*c)).collect();
            inference::independence(&columns)?
        }
        Procedure::Goodness => inference::goodness(&pairs()?)?,
        Procedure::Correlation => inference::correlation(&pairs()?, w.side, level)?,
    };
    let alpha = 1.0 - level;
    let percent = |v: f64| format_number(100.0 * v, 4);
    // Careful words: a test never proves the hypothesis.
    let verdict = if found.p < alpha {
        tr!("Evidence against the hypothesis at the {0} % level.", percent(alpha))
    } else {
        tr!("Not enough evidence against the hypothesis at the {0} % level.", percent(alpha))
    };
    let lines: Vec<Value> =
        found.lines.iter().map(|(name, v)| json!({ "name": name, "value": format_number(*v, 6) })).collect();
    let interval = found.interval.map(|(about, low, high)| {
        json!({
            "about": tr!("{0}, {1} % confidence", about, percent(level)),
            "from": format_number(low, 6), "to": format_number(high, 6),
        })
    });
    Ok(json!({
        "p": inference::p_label(found.p), "verdict": verdict, "lines": lines, "interval": interval,
        "warning": found.warning, "statistic": found.statistic,
        "chance": chance(&found.distribution, found.p, &found.areas),
    }))
}

fn copy(d: &Document) -> String {
    let rows = d.values.iter().map(Vec::len).max().unwrap_or(0);
    let line = |row: usize| {
        let cells: Vec<String> = d
            .values
            .iter()
            .map(|c| match c.get(row) {
                Some(Cell::Number(v)) => v.to_string(),
                Some(Cell::Text(t)) => t.clone(),
                _ => String::new(),
            })
            .collect();
        cells.join("\t")
    };
    (0..rows).map(line).collect::<Vec<_>>().join("\n")
}

fn statistics(v: &stats::Sample, width: Option<f64>) -> Result<Value, String> {
    let s = v.summary();
    let label = |v: f64| format_number(v, 8);
    let mut lines = vec![
        (tr!("Count"), s.n.to_string()),
        (tr!("Mean"), label(s.mean)),
        (tr!("Sum"), label(s.sum)),
        (tr!("Standard deviation, sample"), s.sample_sd.map_or(tr!("needs two values"), label)),
        (tr!("Standard deviation, population"), label(s.population_sd)),
    ];
    lines.extend([
        (tr!("Minimum"), label(s.min)),
        (tr!("First quartile"), label(s.q1)),
        (tr!("Median"), label(s.median)),
        (tr!("Third quartile"), label(s.q3)),
        (tr!("Maximum"), label(s.max)),
    ]);
    let lines: Value = lines.into_iter().map(|(name, value)| json!({ "name": name, "value": value })).collect();
    let bars = match width {
        Some(width) => stats::histogram_of(v, &s, width)?,
        None => histogram(v, &s),
    };
    Ok(json!({ "lines": lines, "summary": s, "box": box_plot(v, &s), "histogram": bars }))
}

/// What the curve leaves over: how far each point lies above it. Rounding
/// errors are no pattern, so they count as nothing.
fn residuals(points: &[(f64, f64)], shape: &stats::Shape) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|(x, y)| {
            let left = y - shape.value(*x);
            (*x, if left.abs() < 1e-9 * (1.0 + y.abs()) { 0.0 } else { left })
        })
        .collect()
}

/// `values` of y, or of x when looking `back`, and whether one of them goes
/// beyond the data.
fn predict(d: &Document, source: FitSource, at: &str, back: bool) -> Result<Value, String> {
    let fit = d.regression(source)?;
    let at = d.number(if back { "y" } else { "x" }, at)?;
    let all = d.pairs(source.x, source.y);
    let (low, high) = all.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p.0), h.max(p.0)));
    let outside = |x: f64| x < low || x > high;
    let label = |v: f64| format_number(v, 7);
    if !back {
        let v = fit.shape.value(at);
        if !v.is_finite() {
            return Err(tr!("The curve has no value there"));
        }
        return Ok(json!({ "values": [label(v)], "beyond": outside(at) }));
    }
    // As far again on both sides as the data reaches.
    let (from, to) = (low - (high - low), high + (high - low));
    let level = compile(&format!("({})-({at})", fit.expr), &d.definitions.none()).map_err(|e| e.to_string())?;
    let view = View { xmin: from, xmax: to, ymin: -1.0, ymax: 1.0 };
    let found: Vec<f64> = zeros(&level, view).into_iter().map(|f| f.x).collect();
    if [low, (low + high) / 2.0, high].iter().all(|x| (fit.shape.value(*x) - at).abs() <= 1e-12 * at.abs()) {
        return Err(tr!("The curve has this y everywhere"));
    }
    if found.is_empty() {
        return Err(tr!("The curve doesn't reach this y between x = {0} and x = {1}", label(from), label(to)));
    }
    // A guess is only worth showing when the data has no answer.
    let inside: Vec<f64> = found.iter().copied().filter(|x| !outside(*x)).collect();
    let beyond = inside.is_empty();
    let shown = if beyond { found } else { inside };
    Ok(json!({ "values": shown.into_iter().map(label).collect::<Vec<_>>(), "beyond": beyond }))
}

/// Runs a whole line through a CAS. The app does the same asynchronously.
pub fn submit(
    session: &mut Session,
    input: &str,
    cas: impl FnOnce(&[String], &str) -> CasResult,
) -> Outcome {
    let d = &mut session.document;
    let id = match d.prepare(input) {
        Ok(r) => {
            let result = cas(&r.setup, &r.input);
            d.commit(input, result)
        }
        Err(m) => d.commit_error(input, m),
    };
    d.history.iter().find(|e| e.id == id).expect("just added").outcome.clone()
}
