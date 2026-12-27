//! Another tool on the open operation page (owner, 23 Dec): the surface
//! speed and the feed per tooth that the operation states stay, and the page
//! says what stayed. The numbers are those that the document will have:
//! `camcraft_app::tool_change`, the function of the command.
//! Provenance: our own page over our own law.

use camcraft_app::cutting::feed_of;
use camcraft_app::cutting_hole::hole_feed;
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::operation::origins::NumberOrigins;
use camcraft_app::schema::Operation;
use camcraft_app::tools::{Tool, WorkMaterial};

use camcraft_app::tool_change::{Tries, as_it_is_now, as_typed, basis, on_typed_speed};

use super::typed::{Followed, typed_now};
use super::{Fields, op_of};
use crate::state::State;

/// The words of a tool change, and the numbers they speak of: they stand on
/// the page until one of those numbers is another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    words: String,
    tool: String,
    spindle_rpm: Option<f64>,
    feed: Option<f64>,
}

/// The words of a change of material on one operation: they stand while the
/// document has that material and those numbers.
pub(crate) struct MaterialWords {
    document: u64,
    material: Option<WorkMaterial>,
    name: String,
    kept: Kept,
}

/// The words on the feeds that the machine held, and on a feed per tooth over
/// the tool's, and what they were read from.
pub(crate) struct HeldFeed {
    document: (u64, u64),
    name: String,
    tool: String,
    spindle_rpm: Option<f64>,
    params: OpParams,
    words: Vec<String>,
}

fn main_feed(p: &OpParams) -> Option<f64> {
    hole_feed(p).or_else(|| feed_of(p))
}

impl State {
    /// What the machine held of the feeds that the tool gives to `op`, the
    /// operation `name` as the page shows it, and a feed per tooth over the one
    /// that the tool states. Read once for each edit.
    pub(crate) fn feed_notes(&mut self, name: &str, op: &Operation) -> Vec<String> {
        let document = (self.history.identity(), self.doc_version);
        let kept = self.op_page.held_feed.as_ref().filter(|h| h.document == document && h.name == name && h.tool == op.tool && h.spindle_rpm == op.spindle_rpm && h.params == op.params);
        if let Some(h) = kept {
            return h.words.clone();
        }
        let words = self.tool_named(&op.tool).map_or_else(Vec::new, |t| {
            use camcraft_app::operation::feed_hold::{above_tool, words};
            words(&self.world, op, &t).into_iter().chain(above_tool(&self.world, op, &t)).collect()
        });
        self.op_page.held_feed = Some(HeldFeed { document, name: name.to_owned(), tool: op.tool.clone(), spindle_rpm: op.spindle_rpm, params: op.params.clone(), words: words.clone() });
        words
    }

    fn tool_named(&self, name: &str) -> Option<Tool> {
        model::find_by_name(&self.world, name).and_then(|e| model::tool_of(&self.world, &e))
    }

    /// The open draft as an operation in which each typed number has what it means. What was
    /// typed is told to the tries, and the draft has nothing typed left.
    fn draft_with_meanings(&mut self) -> Operation {
        let typed = typed_now(&self.op_ui);
        let draft = match op_of(self, &self.op_ui.name) {
            Some(op) => self.drafted_operation(&self.op_ui.name, camcraft_app::commands::remember(&self.world, &op)),
            None => {
                let origins = NumberOrigins::default();
                let Fields { tool, src, params, area, coolant, spindle_rpm } = Fields::of_draft(&self.op_ui);
                Operation { tool, src, params, stamp: None, setup: camcraft_app::setup::active(&self.world), area, coolant, after: Default::default(), suppressed: false, spindle_rpm, origins }
            }
        };
        for what in &typed {
            if !self.op_ui.mine.contains(what) {
                self.op_ui.mine.push(what.clone());
            }
        }
        if let Some(tries) = &mut self.op_ui.tries {
            tries.typed(typed, &draft.tool);
        }
        self.op_ui.typed.clear();
        as_typed(&self.world, draft)
    }

    /// Put `tool` in the draft, with the numbers that it brings and those that
    /// the operation keeps.
    pub(crate) fn put_tool_in_draft(&mut self, tool: &str) {
        if self.op_ui.tool == tool {
            return;
        }
        let draft = self.draft_with_meanings();
        let mut tries = self.op_ui.tries.take().unwrap_or_else(|| Box::new(Tries::new(&self.world, draft.clone())));
        let Some(changed) = tries.on(&self.world, &draft, tool) else {
            self.op_ui.tool = tool.to_owned();
            return;
        };
        self.op_ui.tries = Some(tries);
        self.op_ui.tool = tool.to_owned();
        let kept = changed.kept;
        self.take_followed(Operation { tool: tool.to_owned(), params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, ..draft });
        self.op_ui.kept = kept.map(|words| Kept { words, tool: tool.to_owned(), spindle_rpm: self.op_ui.spindle_rpm, feed: main_feed(&self.op_ui.params) });
    }

    /// The speed typed on the page, or cleared: the feeds of the draft that
    /// nobody typed follow it, as they will in the document.
    pub(crate) fn put_speed_in_draft(&mut self, rpm: Option<f64>) {
        if op_of(self, &self.op_ui.name).is_none() {
            self.op_ui.spindle_rpm = rpm;
            return;
        }
        let draft = self.draft_with_meanings();
        let next = on_typed_speed(&self.world, &draft, rpm);
        if let Some(tries) = &mut self.op_ui.tries {
            tries.typed(["speed".to_owned()], &draft.tool);
        }
        // The speed that stands, typed again, is the word of the user too.
        let again = next.spindle_rpm == draft.spindle_rpm && next != draft;
        self.take_followed(next);
        if again && !self.op_ui.mine.iter().any(|what| what == "speed") {
            self.op_ui.mine.push("speed".to_owned());
        }
    }

    /// Has the draft another tool or another material than its numbers were worked out for?
    pub(super) fn basis_moved(&self) -> bool {
        let Some(op) = op_of(self, &self.op_ui.name) else { return false };
        self.op_ui.followed.as_ref().is_some_and(|f| f.basis != basis(&self.world, &self.drafted_operation(&self.op_ui.name, op)))
    }

    /// The numbers of the draft for the tool and the material of now.
    pub(super) fn follow_in_draft(&mut self) {
        let draft = self.draft_with_meanings();
        self.take_followed(as_it_is_now(&self.world, &draft));
    }

    fn take_followed(&mut self, next: Operation) {
        self.op_ui.spindle_rpm = next.spindle_rpm;
        self.op_ui.followed = Some(Box::new(Followed { given: next.params.clone(), basis: basis(&self.world, &next), origins: next.origins }));
        self.op_ui.params = next.params;
    }

    /// The words of a change of material, for the pages of its operations.
    pub(crate) fn keep_words(&mut self, kept: Vec<(String, String)>) {
        self.op_page.material_words = kept
            .into_iter()
            .filter_map(|(name, words)| {
                let op = op_of(self, &name)?;
                let kept = Kept { words, tool: op.tool.clone(), spindle_rpm: op.spindle_rpm, feed: main_feed(&op.params) };
                Some(MaterialWords { document: self.history.identity(), material: self.material_of(&op), name, kept })
            })
            .collect();
    }

    fn material_of(&self, op: &Operation) -> Option<WorkMaterial> {
        camcraft_app::stock_material::in_force(&self.world, op.setup.as_deref())
    }

    /// What the last change of tool on the open draft, or of its material,
    /// kept, while it holds.
    pub(crate) fn kept_words(&self) -> Option<&str> {
        let ui = &self.op_ui;
        let holds = |k: &Kept| k.tool == ui.tool && k.spindle_rpm == ui.spindle_rpm && k.feed == main_feed(&ui.params);
        let of_tool = ui.kept.as_ref().filter(|k| holds(k));
        let of_material = || {
            let m = self.op_page.material_words.iter().find(|m| m.name == ui.name && m.document == self.history.identity() && holds(&m.kept))?;
            (op_of(self, &ui.name).and_then(|op| self.material_of(&op)) == m.material).then_some(&m.kept)
        };
        of_tool.or_else(of_material).map(|k| k.words.as_str())
    }
}
