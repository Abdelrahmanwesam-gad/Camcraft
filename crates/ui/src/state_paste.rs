//! Paste of a copied operation under a free name: the name skips each
//! document name, model group labels included (#4596), and each name that a
//! row of the operation list shows (#8984).
//! Provenance: our own Browser copy/paste law; no vendor material consulted.

use camcraft_app::{model, program_entry, row_names, setup};

use super::{CommandKind, State, UiTarget};

impl State {
    /// Paste into the setup of the row that is marked in the Browser: a selected
    /// operation or program entry, else the setup of the open page. With no such
    /// row the copy goes to the setup that it came from.
    pub(crate) fn paste_operation(&mut self) {
        let from = self.operation_clipboard.as_ref().and_then(|clip| clip.operation.setup.clone());
        let marked = self.marked_setup().filter(|to| *to != setup::effective(&self.world, from.as_deref()));
        self.paste_operation_into(marked.unwrap_or(from).as_deref());
    }

    fn marked_setup(&self) -> Option<Option<String>> {
        let row = self.selected_names().into_iter().filter_map(|n| model::find_by_name(&self.world, &n)).find(|e| program_entry::is_sequenced(&self.world, e));
        if let Some(e) = row {
            return Some(program_entry::effective_setup(&self.world, &e));
        }
        match self.pane_target() {
            UiTarget::None => None,
            _ => crate::setup_groups::page_setup(self),
        }
    }

    /// Paste at the end of the setup `setup` (`None`: the unnamed one).
    pub(crate) fn paste_operation_into(&mut self, setup: Option<&str>) {
        let Some(mut clip) = self.operation_clipboard.clone() else {
            *self.status = String::from("nothing to paste: copy an operation first");
            return;
        };
        clip.operation.setup = setup.map(str::to_owned);
        let base = format!("{} Copy", clip.label);
        let mut suffix = 1usize;
        let name = loop {
            let candidate = if suffix == 1 { base.clone() } else { format!("{base} {suffix}") };
            if row_names::is_free(&self.world, &candidate) {
                break candidate;
            }
            let Some(next) = suffix.checked_add(1) else {
                *self.status = String::from("paste failed: too many copies of this operation");
                return;
            };
            suffix = next;
        };
        // #8412: the part can have turned since the copy, and it can lie another
        // way in the setup that the copy goes to.
        if let Err(why) = clip.places.place(&self.world, &name, &mut clip.operation, &mut clip.needs_review) {
            *self.status = format!("paste failed: {why}");
            return;
        }
        self.pending.push_back(CommandKind::PasteOperation { name, operation: clip.operation, needs_review: clip.needs_review });
    }
}
