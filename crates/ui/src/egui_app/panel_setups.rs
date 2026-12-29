//! The small dialog that asks for the name of a panel setup (#2339, #9758).
//! Everything else of the old Panel setups window is in the View menu now:
//! each saved setup by name (a click loads it), Delete setup, the auto-load
//! switch and Reset to default. The dialog is the kit's window over the dock
//! (#5958), closed by default (`state.panel_setups_open` is false on a fresh
//! State) and opened by View > Save current setup.
//!
//! The dock belongs to the shell, so this dialog never reads or swaps it: Save
//! files one `PanelSetupAsk`, and `workspace::setups` answers it on the same
//! frame.
//! Provenance: our own layout, specced from the egui docs; no HSMWorks
//! material involved.

use egui::{Button, Context, Id, TextEdit};

use crate::state::{PanelSetupAsk, State};

/// The title of the dialog.
pub(crate) const TITLE: &str = "Save current setup";
/// The button of the dialog: "Replace" while the typed name is saved already.
pub(crate) const SAVE: &str = "Save";
pub(crate) const REPLACE: &str = "Replace";

pub(crate) fn window(ctx: &Context, state: &mut State) {
    if !state.panel_setups_open {
        return;
    }
    // #5958: the kit's window; its title row and Escape close it.
    let closed = super::kit_window::closable(ctx, Id::unique("panel-setups"), ("settings", TITLE), 320.0, |ui| body(ui, state));
    if closed {
        state.panel_setups_open = false;
    }
}

fn body(ui: &mut egui::Ui, state: &mut State) {
    ui.label("Save the open panels with their sides, sizes and tab order, under a name.");
    ui.add_space(6.0);
    let named = !state.setup_name_draft.trim().is_empty();
    ui.horizontal(|ui| {
        let lab = ui.label("Name");
        ui.add(TextEdit::singleline(&mut state.setup_name_draft).hint_text("My setup").desired_width(180.0)).labelled_by(lab.id);
        // A saved setup of this name is replaced with no question: the button says so.
        let replaces = state.panel_setups.find(state.setup_name_draft.trim()).is_some();
        let (word, hint) = match (named, replaces) {
            (false, _) => (SAVE, "Type a name for the setup first"),
            (true, false) => (SAVE, "Save the open panels under this name"),
            (true, true) => (REPLACE, "A saved setup has this name: replace it with the open panels"),
        };
        if ui.add_enabled(named, Button::new(word)).on_hover_text(hint).clicked() {
            let name = state.setup_name_draft.trim().to_owned();
            state.panel_setup_ask = Some(PanelSetupAsk::Save(name));
            state.panel_setups_open = false;
        }
    });
}
