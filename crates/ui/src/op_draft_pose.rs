//! The places that a page has and that are not applied follow the part: hole
//! lists, start points, the ends of a slot. The page and the operation that it
//! was read from move together, before they are compared, applied or shown.
//! Provenance: our own page law and turn law (#8412); no vendor material.

use camcraft_app::commands::turn_places::{PagePlaces, PageSide};
use camcraft_app::commands::{EditOperationPage, PageEdit};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;

use super::{Fields, op_of};
use crate::state::{ErrorScope, OpUi, State, World};

impl OpUi {
    /// `base` was read from `op` now.
    pub(super) fn read_places(&mut self, world: &World, op: &Operation) {
        self.places = Some(PagePlaces::of(world, op));
    }

    fn moved(&self, world: &World, op: &Operation) -> bool {
        self.base.is_some() && self.places.as_ref().is_some_and(|p| p.moved(world, op))
    }

    /// Take the page to where the part lies now. True when a pending place
    /// could not go along.
    fn follow(&mut self, world: &World, op: &Operation) -> bool {
        if !self.moved(world, op) {
            return false;
        }
        let mut src = self.src();
        let (Some(base), Some(places)) = (self.base.as_deref_mut(), &self.places) else { return false };
        let dropped = places.follow(world, op, PageSide { src: &mut base.src, params: &mut base.params }, PageSide { src: &mut src, params: &mut self.params });
        if src != self.src() {
            self.set_src(&src);
        }
        self.read_places(world, op);
        dropped
    }
}

impl State {
    /// THE RULE: the page stands on the part when the window takes a click or a
    /// key. The document changes only while commands run (`run`, and the drain
    /// of a frame), and `page_to_the_part` is their last step. So each place is
    /// made where the part lies at that moment, and each move of the part takes
    /// it along once, in any order of the two within a frame.
    ///
    /// The first step looks if that held since the last one: a door that moves
    /// the part outside the commands, under a page with pending places, stops
    /// each test that goes through it.
    pub(crate) fn page_before_commands(&mut self) {
        #[cfg(debug_assertions)]
        {
            let op = self.entity_of_draft(&self.op_ui).and_then(|e| model::operation_of(&self.world, &e));
            let ui = &self.op_ui;
            let pending = ui.base.as_deref().is_some_and(|b| PagePlaces::pending(&b.params, &ui.params));
            assert!(!pending || op.is_none_or(|op| !ui.moved(&self.world, &op)), "the part moved outside the commands, under a page with places that are not applied");
            self.page_stands();
        }
    }

    /// The page is in step with the part here: for the check above.
    pub(super) fn page_stands(&mut self) {
        #[cfg(debug_assertions)]
        {
            self.op_page.stood = Some(self.op_ui.params.clone());
        }
    }

    /// The last step of the commands, and the step before a landing.
    pub(crate) fn page_to_the_part(&mut self) {
        let Some(op) = self.entity_of_draft(&self.op_ui).and_then(|e| model::operation_of(&self.world, &e)) else { return };
        #[cfg(debug_assertions)]
        if self.op_ui.moved(&self.world, &op) && let (Some(stood), Some(base)) = (&self.op_page.stood, self.op_ui.base.as_deref()) {
            let made = stood.kind() == self.op_ui.params.kind() && PagePlaces::pending(stood, &self.op_ui.params);
            assert!(!made || !PagePlaces::pending(&base.params, &self.op_ui.params), "a command made a place on the page before the page followed the part");
        }
        self.follow_open_page(&op);
        self.page_stands();
    }

    pub(super) fn follow_open_page(&mut self, op: &Operation) {
        if self.op_ui.follow(&self.world, op) {
            let name = self.op_ui.name.clone();
            self.places_dropped(&name);
        }
    }

    /// The same for a page that waits to be applied.
    pub(super) fn follow_draft(&mut self, draft: &mut OpUi, op: &Operation) {
        if draft.follow(&self.world, op) {
            self.places_dropped(&draft.name);
        }
    }

    /// A later line of the same frame does not hide it (`say_applied_edits`).
    fn places_dropped(&mut self, name: &str) {
        let line = format!("{}: the part moved or changed, and places that were not applied could not follow it: pick them again", self.op_label(name));
        *self.status = line.clone();
        self.op_page.dropped_places = Some(line);
    }

    /// A pick that waits in the queue keeps the page that it was made on.
    pub(crate) fn picked_on(&self, name: &str, op: &Operation, picked: &OpParams) -> Box<OpUi> {
        let mut page = OpUi::from_op(name, op);
        page.read_places(&self.world, op);
        page.params = picked.clone();
        Box::new(page)
    }

    /// Whether the part moved since that page: a command stood before the pick.
    pub(crate) fn picked_elsewhere(&self, page: &OpUi) -> bool {
        op_of(self, &page.name).is_some_and(|op| page.moved(&self.world, &op))
    }

    /// The parameters of that pick where the part lies now, when a command
    /// before it moved the part. An error: the pick has nothing left to store.
    pub(crate) fn picked_here(&mut self, mut page: OpUi) -> Result<Option<OpParams>, ()> {
        if !self.picked_elsewhere(&page) {
            return Ok(None);
        }
        self.edit_of_draft(&mut page).and_then(|(edit, _)| edit.params).map(Some).ok_or(())
    }

    /// The open page's draft as an operation, for the rows that read one;
    /// `op` itself on another page.
    pub(crate) fn drafted_operation(&self, name: &str, op: Operation) -> Operation {
        if self.op_ui.name != name {
            return op;
        }
        let Fields { tool, src, params, area, coolant, spindle_rpm } = Fields::of_draft(&self.op_ui);
        Operation { tool, src, params, area, coolant, spindle_rpm, ..op }
    }

    /// The `EditOperationPage` command. A command before it in the queue (an
    /// Undo, then Apply) can have moved the part: the edits are then read again
    /// from their page.
    pub(crate) fn run_page_edit(&mut self, draft: OpUi, edit: &PageEdit, n: usize) {
        if self.picked_elsewhere(&draft) {
            self.land_draft("parameters not updated", draft);
            return;
        }
        match EditOperationPage::new(&self.world, &draft.name, edit) {
            Ok(command) => self.land_page_edit(&draft.name, command, edit, n),
            Err(why) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {why}")),
        }
    }
}
