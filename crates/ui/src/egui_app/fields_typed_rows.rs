//! The rows of a page in which a number was typed. A page that keeps who gave a number
//! asks this after its rows: the typing is the mark, also where the number is the one that
//! stood there.
//! Provenance: our own form law over egui's temp memory.

use egui::{Id, Ui};

fn key() -> Id {
    Id::unique("numeric_typed_rows")
}

/// The field that is drawn now took a typed number.
pub(super) fn note(ui: &Ui) {
    let row = solidcraft_ui_kit::row_label(ui).to_string();
    ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<String>>(key()).push(row));
}

/// The rows since the last call.
pub(in crate::egui_app) fn take(ui: &Ui) -> Vec<String> {
    ui.data_mut(|d| d.remove_temp::<Vec<String>>(key())).unwrap_or_default()
}
