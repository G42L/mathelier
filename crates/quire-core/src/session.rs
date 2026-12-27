//! JSON interface to a [`Document`], used by the app through JNI. Every
//! request gets `{"ok": ...}` or `{"error": "..."}`.

use crate::editor::{Action, Editor};
use crate::math::to_json;
use crate::pretty::pretty;
use crate::document::{format_number, Document, FeatureSet, Outcome, PlotState};
use crate::plot::View;
use cas_core::{CasError, Evaluation};
use serde::Deserialize;
use serde_json::{json, Value};

type CasResult = Result<Evaluation, CasError>;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Snapshot,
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
    ClearHistory,
    SetVariable { name: String, value: f64 },
    DeleteDefinition { name: String },
    AddPlot { expr: String },
    PreparePlot { id: u64 },
    ReducePlot { id: u64, setup: Vec<String>, result: CasResult },
    ShowPlot { id: u64, visible: bool },
    DeletePlot { id: u64 },
    SetView { view: View },
    FitView,
    Trace { id: u64, x: f64 },
    Features { kind: FeatureSet },
    /// Formula for a line of text.
    Render { text: String },
    Edit { field: Field, action: Action },
    /// The text of an editor. If something is missing, moves the cursor there.
    EditorText { field: Field },
}

/// The app's two input fields.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Field {
    Calculator,
    Graph,
}

#[derive(Default)]
pub struct Session {
    pub document: Document,
    editors: [Editor; 2],
}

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

    fn handle(&mut self, request: Request) -> Result<Value, String> {
        let d = &mut self.document;
        let done = Value::Null;
        Ok(match request {
            Request::Render { text } => to_json(&pretty(&text), None),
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
            Request::Snapshot => snapshot(d),
            Request::Save => json!(d.save()),
            Request::Load { document } => {
                *d = Document::load(&document)?;
                done
            }
            Request::Prepare { input } => json!(d.prepare(&input)?),
            Request::Commit { input, result } => json!(d.commit(&input, result)),
            Request::CommitError { input, message } => json!(d.commit_error(&input, message)),
            Request::PrepareEntry { id } => json!(d.prepare_entry(id)?),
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
                d.definitions.remove(&name);
                done
            }
            Request::AddPlot { expr } => json!(d.add_plot(&expr)?),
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
            Request::Features { kind } => d
                .features(kind)
                .into_iter()
                .map(|(plot, f)| {
                    json!({
                        "plot": plot, "kind": f.kind, "x": f.x, "y": f.y,
                        "label": format!("({}, {})", format_number(f.x, 6), format_number(f.y, 6)),
                    })
                })
                .collect(),
        })
    }
}

fn snapshot(d: &Document) -> Value {
    let history: Value = d
        .history
        .iter()
        .map(|e| {
            json!({
                "id": e.id, "input": e.input, "outcome": e.outcome, "live": e.live,
                "linked": d.is_linked(e), "stale": d.is_stale(e),
            })
        })
        .collect();
    let plots: Value = d
        .plots
        .iter()
        .map(|p| {
            let (state, error, undefined) = match d.plot_state(p) {
                PlotState::Ready(_) => ("ready", None, Vec::new()),
                PlotState::NeedsCas => ("needs_cas", None, Vec::new()),
                PlotState::Undefined(names) => {
                    ("undefined", Some(format!("{} has no value", names.join(", "))), names)
                }
                PlotState::Error(m) => ("error", Some(m), Vec::new()),
            };
            json!({
                "id": p.id, "expr": p.expr, "color": p.color, "visible": p.visible,
                "state": state, "error": error, "undefined": undefined,
            })
        })
        .collect();
    let definitions: Value = d
        .definitions
        .iter()
        .map(|(name, def)| {
            let left = if def.params.is_empty() { name.clone() } else { format!("{name}({})", def.params.join(",")) };
            json!({ "name": name, "text": format!("{left}:={}", def.body) })
        })
        .collect();
    let sliders: Value = d
        .sliders()
        .into_iter()
        .map(|(name, value)| json!({ "name": name, "value": value, "label": format_number(value, 4) }))
        .collect();
    json!({
        "history": history, "plots": plots, "definitions": definitions,
        "sliders": sliders, "view": d.view,
    })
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

