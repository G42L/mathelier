//! A page of text and formulas. Formulas follow the variables they use. A
//! definition is made when it is written, and made again when something that
//! it depends on changes.

use crate::document::{heightened, parse_statement, Document, Entry, Graph, Marks, Outcome, Statement};
use crate::geometry::{Drawn, Geometry, Workshop};
use crate::parse::names;
use crate::shown::Format;
use cas_core::{CasError, Evaluation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) const MAX_NOTES: usize = 300;
const MAX_TEXT: usize = 20_000;
const MAX_UNDO: usize = 50;
const MAX_PICTURES: usize = 30;
/// Heights of a picture for a width of 1.
const FLATTEST: f64 = 0.3;
const HIGHEST: f64 = 1.6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Content {
    Text { text: String, title: bool },
    /// The entry has another number whenever its formula changes, so that no
    /// late result of the old formula ends up here.
    Formula(Entry),
    Graph(Graph),
    Drawing {
        /// Another one whenever the drawing changes.
        key: u64,
        geometry: Geometry,
        ratio: f64,
    },
}

impl Content {
    fn is_picture(&self) -> bool {
        matches!(self, Content::Graph(_) | Content::Drawing { .. })
    }
}

/// What to add.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewNote {
    Text,
    Formula,
}

/// Where a picture comes from.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Picture {
    Graph,
    Drawing,
}

/// What a formula defines, if anything.
fn defined(input: &str) -> Option<&str> {
    match parse_statement(input) {
        Ok(Statement::Define { name, .. }) => Some(name),
        _ => None,
    }
}

fn without_spaces(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn limited(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

fn shape(ratio: f64) -> f64 {
    if ratio.is_finite() { ratio.clamp(FLATTEST, HIGHEST) } else { 0.8 }
}

pub(crate) fn graphs_mut(notes: &mut [Note]) -> impl Iterator<Item = &mut Graph> {
    notes.iter_mut().filter_map(|n| match &mut n.content {
        Content::Graph(g) => Some(g),
        _ => None,
    })
}

/// Makes the most of what a file contains.
pub(crate) fn repair(notes: &mut Vec<Note>) {
    let mut known = BTreeSet::new();
    notes.retain(|n| known.insert(n.id));
    notes.truncate(MAX_NOTES);
    for n in notes {
        match &mut n.content {
            Content::Text { text, .. } if text.len() > MAX_TEXT => *text = limited(text),
            Content::Graph(g) => {
                g.repair();
                g.ratio = shape(g.ratio);
            }
            Content::Drawing { geometry, ratio, .. } => {
                geometry.repair();
                *ratio = shape(*ratio);
            }
            _ => {}
        }
    }
}

pub(crate) fn ids(notes: &[Note]) -> impl Iterator<Item = u64> + '_ {
    notes.iter().flat_map(|n| {
        let mut all = vec![n.id];
        match &n.content {
            Content::Text { .. } => {}
            Content::Formula(e) => all.push(e.id),
            Content::Graph(g) => all.extend(g.plots.iter().map(|p| p.id).chain(g.scatters.iter().map(|s| s.id))),
            Content::Drawing { key, .. } => all.push(*key),
        }
        all
    })
}

impl Document {
    fn note_entry(&mut self, input: &str) -> Content {
        let id = self.id();
        Content::Formula(Entry::pending(id, input.trim().into()))
    }

    pub(crate) fn noted(&self, entry: u64) -> Option<&Entry> {
        self.notes.iter().find_map(|n| match &n.content {
            Content::Formula(e) if e.id == entry => Some(e),
            _ => None,
        })
    }

    pub(crate) fn graphs(&self) -> impl Iterator<Item = &Graph> {
        self.notes.iter().filter_map(|n| match &n.content {
            Content::Graph(g) => Some(g),
            _ => None,
        })
    }

    /// What there is to see in a drawing of the notes.
    pub(crate) fn noted_drawing(&self, id: u64) -> Result<Vec<Drawn>, String> {
        match self.notes.iter().find(|n| n.id == id).map(|n| &n.content) {
            Some(Content::Drawing { geometry, .. }) => Ok(geometry.drawn(&[])),
            _ => Err("no such drawing".into()),
        }
    }

    /// Shows a picture where it can be changed.
    pub(crate) fn open_noted(&mut self, id: u64, ratio: f64, workshop: &mut Workshop) -> Result<Marks, String> {
        let content = self.notes.iter().find(|n| n.id == id).map(|n| n.content.clone());
        match content {
            Some(Content::Graph(g)) => self.open_graph(&g, ratio),
            Some(Content::Drawing { geometry, ratio: own, .. }) => {
                let ratio = if ratio.is_finite() && ratio > 0.0 { ratio } else { own };
                workshop.open(&mut self.geometry, &geometry, heightened(geometry.view, ratio / own));
                Ok(Marks::default())
            }
            _ => Err("no such picture".into()),
        }
    }

    /// Whether each note is calculated again when something changes. Not
    /// functions, which have no value, and not definitions that depend on one
    /// at the same place or further down: those could go round in circles.
    fn follows(&self) -> Vec<bool> {
        let mut below = BTreeSet::new();
        let mut all: Vec<bool> = self
            .notes
            .iter()
            .rev()
            .map(|n| {
                let Content::Formula(e) = &n.content else { return false };
                if let Some(name) = defined(&e.input) {
                    below.insert(name);
                }
                match parse_statement(&e.input) {
                    Ok(Statement::Calculate(_)) => true,
                    Ok(Statement::Define { params: None, body, .. }) => {
                        let used = self.dependencies(body);
                        !names(body).iter().any(|n| below.contains(n.as_str())) && used.is_disjoint(&below)
                    }
                    _ => false,
                }
            })
            .collect();
        all.reverse();
        all
    }

    /// Formulas that can't be calculated, such as `A+B` for matrices of
    /// different sizes.
    fn refuse_notes(&mut self, follows: &[bool]) {
        for (i, follows) in follows.iter().enumerate() {
            let Content::Formula(e) = &self.notes[i].content else { continue };
            if e.outcome != Outcome::Pending && !follows {
                continue;
            }
            if let Err(message) = self.prepare(&e.input) {
                let Content::Formula(e) = &mut self.notes[i].content else { unreachable!() };
                e.refuse(message);
            }
        }
    }

    /// What has another value than the note says, because it was changed
    /// elsewhere, such as with a slider.
    fn changed_since(&self, entry: &Entry, format: Format) -> Option<String> {
        let said = match (parse_statement(&entry.input), &entry.outcome) {
            (Ok(Statement::Define { params: Some(_), body, .. }), Outcome::Defined { .. }) => body,
            (Ok(Statement::Define { .. }), Outcome::Value { exact, .. }) => exact.as_str(),
            _ => return None,
        };
        let name = defined(&entry.input)?;
        let Some(now) = self.definitions.get(name) else { return Some(tr!("{0} has no value", name)) };
        if now.body == said {
            return None;
        }
        let left = if now.params.is_empty() { name.into() } else { format!("{name}({})", now.params.join(",")) };
        let value = if now.params.is_empty() { format.result(&now.body, now.approx.as_deref()).0 } else { now.body.clone() };
        Some(tr!("Now {0}", format!("{left} = {value}")))
    }

    /// The page for the app. `entry` makes what the calculator shows as well.
    pub(crate) fn notes_json(
        &mut self,
        format: Format, entry: impl Fn(&Self, &Entry) -> Value,
        graph: impl Fn(&Self, &Graph) -> Value,
    ) -> Value {
        let follows = self.follows();
        self.refuse_notes(&follows);
        self.notes
            .iter()
            .zip(follows)
            .map(|(n, follows)| match &n.content {
                Content::Text { text, title } => json!({ "id": n.id, "text": text, "title": title }),
                Content::Graph(g) => json!({ "id": n.id, "graph": graph(self, g) }),
                Content::Drawing { key, geometry, ratio } => json!({
                    "id": n.id, "drawing": { "key": key, "view": geometry.view, "ratio": ratio },
                }),
                Content::Formula(e) => {
                    let mut value = entry(self, e);
                    let stale = self.prepare(&e.input).is_ok_and(|r| e.outcome == Outcome::Pending || follows && r.setup != e.setup());
                    value["stale"] = stale.into();
                    let definition = defined(&e.input).is_some();
                    let said = without_spaces(e.input.split_once(":=").map_or(e.input.as_str(), |(_, body)| body));
                    // `a:=3` needs no result, and neither does `x+1`.
                    let plain = matches!(&e.outcome, Outcome::Value { exact, approx: None } if without_spaces(exact) == said);
                    // `solve(2x=4,x)` isn't equal to its solutions.
                    let equal = !said.contains(['=', '<', '>'])
                        && !["solve(", "csolve(", "desolve(", "rsolve("].iter().any(|s| said.starts_with(s));
                    json!({
                        "id": n.id, "entry": value, "plain": plain, "equal": equal,
                        "definition": definition, "changed": self.changed_since(e, format),
                        "unfolded": e.unfolded, "worked": format!("{}|{}|{:?}", e.input, e.setup().join(";"), e.outcome),
                    })
                }
            })
            .collect()
    }

    pub(crate) fn update_noted(&mut self, entry: u64, setup: Vec<String>, result: Result<Evaluation, CasError>) {
        let Some(input) = self.noted(entry).map(|e| e.input.clone()) else { return };
        let outcome = self.outcome(&input, &setup, result);
        for n in &mut self.notes {
            match &mut n.content {
                Content::Formula(e) if e.id == entry => return e.settle(setup, outcome),
                _ => {}
            }
        }
    }
}

/// Changes the page, and can take changes back.
#[derive(Debug, Default)]
pub struct Notebook {
    undo: Vec<Vec<Note>>,
    redo: Vec<Vec<Note>>,
    /// The text that is being typed: all of it is undone at once.
    typing: Option<u64>,
}

impl Notebook {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn remember(&mut self, d: &Document) {
        self.typing = None;
        self.redo.clear();
        self.undo.push(d.notes.clone());
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
    }

    fn at(d: &Document, id: u64) -> Result<usize, String> {
        d.notes.iter().position(|n| n.id == id).ok_or("no such note".into())
    }

    fn insert(&mut self, d: &mut Document, content: Content, after: Option<u64>) -> Result<u64, String> {
        let at = after.map_or(Ok(d.notes.len()), |id| Self::at(d, id).map(|i| i + 1))?;
        if d.notes.len() >= MAX_NOTES {
            return Err(tr!("The page is full"));
        }
        if content.is_picture() && d.notes.iter().filter(|n| n.content.is_picture()).count() >= MAX_PICTURES {
            return Err(tr!("At most {0} pictures", MAX_PICTURES));
        }
        self.remember(d);
        let id = d.id();
        d.notes.insert(at, Note { id, content });
        Ok(id)
    }

    /// A copy of what Graphs or Geometry shows. `ratio` is the shape of Graphs.
    fn picture(d: &mut Document, kind: Picture, ratio: f64, marks: &Marks) -> Result<Content, String> {
        Ok(match kind {
            Picture::Graph => Content::Graph(d.copy_graph(ratio, marks)?),
            Picture::Drawing => {
                let (geometry, ratio) = d.geometry.copy()?;
                Content::Drawing { key: d.id(), geometry, ratio: shape(ratio) }
            }
        })
    }

    pub fn add_picture(
        &mut self,
        d: &mut Document,
        kind: Picture,
        after: Option<u64>,
        ratio: f64,
        marks: &Marks,
    ) -> Result<u64, String> {
        let content = Self::picture(d, kind, ratio, marks)?;
        self.insert(d, content, after)
    }

    /// Takes the picture again, after a change in Graphs or Geometry.
    pub fn take_again(&mut self, d: &mut Document, id: u64, ratio: f64, marks: &Marks) -> Result<(), String> {
        let at = Self::at(d, id)?;
        let kind = match &d.notes[at].content {
            Content::Graph(_) => Picture::Graph,
            Content::Drawing { .. } => Picture::Drawing,
            _ => return Err("not a picture".into()),
        };
        let content = Self::picture(d, kind, ratio, marks)?;
        self.remember(d);
        d.notes[at].content = content;
        Ok(())
    }

    /// Shows more above and below, or less.
    pub fn reshape(&mut self, d: &mut Document, id: u64, higher: bool) -> Result<(), String> {
        let at = Self::at(d, id)?;
        let step = if higher { 1.25 } else { 0.8 };
        let mut content = d.notes[at].content.clone();
        let (view, ratio) = match &mut content {
            Content::Graph(g) => (&mut g.view, &mut g.ratio),
            Content::Drawing { geometry, ratio, .. } => (&mut geometry.view, ratio),
            _ => return Err("not a picture".into()),
        };
        let new = shape(*ratio * step);
        *view = heightened(*view, new / *ratio);
        *ratio = new;
        if let Content::Drawing { key, .. } = &mut content {
            *key = d.id();
        }
        self.remember(d);
        d.notes[at].content = content;
        Ok(())
    }

    /// Below `after`, or at the end.
    pub fn add(&mut self, d: &mut Document, kind: NewNote, text: &str, after: Option<u64>) -> Result<u64, String> {
        let content = match kind {
            NewNote::Text => Content::Text { text: limited(text), title: false },
            NewNote::Formula => d.note_entry(text),
        };
        let id = self.insert(d, content, after)?;
        if kind == NewNote::Text {
            // What is typed now belongs to adding it.
            self.typing = Some(id);
        }
        Ok(id)
    }

    /// A line of the calculator with its result, at the end of the page.
    pub fn add_result(&mut self, d: &mut Document, entry: u64, unfolded: bool) -> Result<u64, String> {
        let mut entry = d.history.iter().find(|e| e.id == entry).cloned().ok_or("no such entry")?;
        entry.id = d.id();
        entry.live = false;
        entry.unfolded = unfolded;
        self.insert(d, Content::Formula(entry), None)
    }

    /// Shows or hides the steps of a formula.
    pub fn unfold(&mut self, d: &mut Document, id: u64, unfolded: bool) -> Result<(), String> {
        let at = Self::at(d, id)?;
        self.remember(d);
        if let Content::Formula(e) = &mut d.notes[at].content {
            e.unfolded = unfolded;
        }
        Ok(())
    }

    pub fn set(&mut self, d: &mut Document, id: u64, new: &str) -> Result<(), String> {
        let at = Self::at(d, id)?;
        match &d.notes[at].content {
            Content::Text { text, title } => {
                let title = *title;
                if text == new {
                    return Ok(());
                }
                if self.typing != Some(id) {
                    self.remember(d);
                    self.typing = Some(id);
                }
                d.notes[at].content = Content::Text { text: limited(new), title };
            }
            Content::Formula(e) => {
                if e.input == new.trim() {
                    return Ok(());
                }
                let unfolded = e.unfolded;
                self.remember(d);
                d.notes[at].content = d.note_entry(new);
                if let Content::Formula(e) = &mut d.notes[at].content {
                    e.unfolded = unfolded;
                }
            }
            Content::Graph(_) | Content::Drawing { .. } => return Err("not a text".into()),
        }
        Ok(())
    }

    /// An empty text goes away, and nobody has to undo that it was there.
    pub fn done_typing(&mut self, d: &mut Document) {
        let Some(id) = self.typing.take() else { return };
        let empty = |n: &Note| n.id == id && matches!(&n.content, Content::Text { text, .. } if text.trim().is_empty());
        if d.notes.iter().any(empty) {
            d.notes.retain(|n| !empty(n));
            if self.undo.last() == Some(&d.notes) {
                self.undo.pop();
            }
        }
    }

    pub fn set_title(&mut self, d: &mut Document, id: u64, new: bool) -> Result<(), String> {
        let at = Self::at(d, id)?;
        self.remember(d);
        if let Content::Text { title, .. } = &mut d.notes[at].content {
            *title = new;
        }
        Ok(())
    }

    pub fn shift(&mut self, d: &mut Document, id: u64, up: bool) -> Result<(), String> {
        let at = Self::at(d, id)?;
        let to = if up { at.checked_sub(1) } else { Some(at + 1).filter(|i| *i < d.notes.len()) };
        if let Some(to) = to {
            self.remember(d);
            d.notes.swap(at, to);
        }
        Ok(())
    }

    pub fn delete(&mut self, d: &mut Document, id: u64) -> Result<(), String> {
        let at = Self::at(d, id)?;
        self.remember(d);
        d.notes.remove(at);
        Ok(())
    }

    pub fn undo(&mut self, d: &mut Document) {
        if let Some(before) = self.undo.pop() {
            self.typing = None;
            self.redo.push(Self::bring_back(d, before));
        }
    }

    pub fn redo(&mut self, d: &mut Document) {
        if let Some(after) = self.redo.pop() {
            self.typing = None;
            self.undo.push(Self::bring_back(d, after));
        }
    }

    /// Answers with what was there. Results are those of today, and what a
    /// formula defined before it was changed is defined again.
    fn bring_back(d: &mut Document, mut notes: Vec<Note>) -> Vec<Note> {
        for n in &mut notes {
            let Content::Formula(old) = &n.content else { continue };
            let (input, unfolded) = (old.input.clone(), old.unfolded);
            let now = d.notes.iter().find(|now| now.id == n.id).map(|now| now.content.clone());
            match now {
                Some(Content::Formula(e)) if e.input == input => n.content = Content::Formula(e),
                Some(_) => n.content = d.note_entry(&input),
                None => {}
            }
            if let Content::Formula(e) = &mut n.content {
                e.unfolded = unfolded;
            }
        }
        std::mem::replace(&mut d.notes, notes)
    }
}
