//! Who gave the numbers of the open operation page. A number that the user types is his
//! from the typing on, also where it is the one that stood there: the page says which
//! field it was, and no value is compared for it.
//! Provenance: our own page law.

use camcraft_app::operation::OpParams;
use camcraft_app::operation::origins::{NumberOrigins, differing};
use camcraft_app::schema::Operation;
use camcraft_app::tool_change::{Basis, as_typed};

use super::merge::changed_paths;
use super::names::{self, Mark};
use super::{Fields, op_of};
use crate::state::{OpUi, State};

/// The numbers as the last calculation on the page left them, what they were made for, and
/// which were typed.
#[derive(Clone, Debug)]
pub struct Followed {
    pub(super) given: OpParams,
    pub(super) origins: NumberOrigins,
    pub(super) basis: Option<Basis>,
}

/// The names in the project file.
const SPEED: &str = "speed";

/// The rows of the pages, and the numbers behind them.
const ROWS: [(&str, &str); 15] = [
    ("Feed", "feed"),
    ("Plunge feed", "plunge_feed"),
    ("Finish feed", "finish_feed"),
    ("Boundary feed", "boundary_feed"),
    ("Ramp / helix / arc feed", "ramp_entry_feed"),
    ("Entry plunge feed", "entry_plunge_feed"),
    ("Stepover", "stepover"),
    ("Stepover (Y spacing)", "stepover"),
    ("Stepdown", "stepdown"),
    ("Stepdown (radial)", "stepdown"),
    ("Helix pitch", "stepdown"),
    ("Helix radius", "helix_radius"),
    ("Peck depth", "peck"),
    ("Lead arc radius", "lead"),
    ("Lead length", "lead"),
];

/// Where a number stands in the parameters, for the mark of its control.
pub(super) fn path_of(what: &str) -> &str {
    match what {
        "ramp_entry_feed" => "links.approach.ramp_feed",
        "entry_plunge_feed" => "links.approach.plunge_feed",
        SPEED => super::merge::SPINDLE,
        other => other,
    }
}

/// The numbers that the user gave since the last calculation on the page, or since the page
/// was read.
pub(super) fn typed_now(draft: &OpUi) -> Vec<String> {
    let from = draft.followed.as_deref().map(|f| &f.given).or(draft.base.as_deref().map(|b| &b.params));
    let mut out = from.map(|from| differing(from, &draft.params)).unwrap_or_default();
    out.extend(draft.typed.iter().filter(|what| !out.contains(what)).cloned().collect::<Vec<_>>());
    out
}

/// Which numbers of `draft` were typed: what the document `op` remembers, and [`typed_now`].
pub(super) fn origins_of(draft: &OpUi, op: &Operation) -> NumberOrigins {
    let mut origins = draft.followed.as_deref().map_or_else(|| op.origins.clone(), |f| f.origins.clone());
    for what in typed_now(draft) {
        origins.state(&what);
    }
    origins
}

/// The controls with an edit: what differs from `base`, and what was typed again.
pub(super) fn marks(base: &Fields, draft: &OpUi) -> Vec<Mark> {
    let mine = Fields::of_draft(draft);
    let mut paths = changed_paths(base, &mine);
    for what in draft.typed.iter().chain(&draft.mine) {
        let path = path_of(what);
        if !paths.iter().any(|p| p == path) {
            paths.push(path.to_owned());
        }
    }
    names::marks(&mine, paths)
}

impl OpUi {
    /// The document has what the draft holds: nothing is left to send.
    pub(crate) fn landed_as(&mut self, base: Fields) {
        self.base = Some(Box::new(base));
        self.typed.clear();
        self.mine.clear();
        (self.followed, self.tries) = (None, None);
    }

    /// The draft holds a number of the user that has the value of before.
    pub(crate) fn typed_again(&self) -> bool {
        self.base.is_some() && !(self.typed.is_empty() && self.mine.is_empty())
    }
}

impl State {
    /// A number was typed in each of these rows of the open page.
    pub(crate) fn typed_rows(&mut self, rows: &[String]) {
        for row in rows {
            let drill = matches!(self.op_ui.params, OpParams::Drill { .. });
            for (_, what) in ROWS.iter().filter(|(label, _)| label == row) {
                self.typed_again(what);
                // The one feed of a drill is written to both.
                if drill && *what == "feed" {
                    self.typed_again("plunge_feed");
                }
            }
        }
    }

    /// The user typed the number `what`. It is an edit, also with the value of before, where
    /// it means something else than what stands: his number, and not that of the tool.
    pub(super) fn typed_again(&mut self, what: &str) {
        let Some(op) = op_of(self, &self.op_ui.name) else { return };
        if self.op_ui.base.is_none() || self.op_ui.typed.iter().any(|t| t == what) {
            return;
        }
        let was = self.drafted_operation(&self.op_ui.name, camcraft_app::commands::remember(&self.world, &op));
        let was = as_typed(&self.world, was);
        let mut now = was.clone();
        now.origins.state(what);
        if as_typed(&self.world, now) != was {
            self.op_ui.typed.push(what.to_owned());
        }
    }

    /// The document changed under the draft `was`. A number that the user typed there stays,
    /// also where it is the one that the document had. Under another tool or material each
    /// number of the draft is worked out for it, and none is taken from the document, whose
    /// operation has another tool or speed.
    pub(super) fn keep_numbers(&mut self, was: OpUi) {
        if was.params.kind() != self.op_ui.params.kind() {
            return;
        }
        let mut keep = typed_now(&was);
        keep.extend(was.mine.iter().cloned());
        let numbers = |ui: &mut OpUi, keys: Option<&[String]>| camcraft_app::operation::origins::copy(&mut ui.params, &was.params, keys);
        if keep.iter().any(|what| what == SPEED) {
            self.op_ui.spindle_rpm = was.spindle_rpm;
        }
        (self.op_ui.followed, self.op_ui.tries) = (was.followed.clone(), was.tries.clone());
        (self.op_ui.typed, self.op_ui.mine) = (was.typed.clone(), was.mine.clone());
        if let Some(tries) = &mut self.op_ui.tries {
            tries.follow(&self.world);
        }
        if self.basis_moved() {
            numbers(&mut self.op_ui, None);
            self.follow_in_draft();
        } else {
            numbers(&mut self.op_ui, Some(&keep));
        }
    }

}
