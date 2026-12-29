//! The Library menu of the bar (#9761): one row for each library that the
//! program has. A row opens the window or page that the library has today;
//! the other ways in (the Browser, the pages, the command search) stay. A
//! library that needs a place to open in says so on the row: Threads is a
//! part of the Threading page of an operation, so its row is grey with that
//! reason. Our own code; no vendor material.

use solidcraft_ui_kit::Item;

use crate::state::State;

use super::menu_rows::{Act, Rows};

/// The button of the menu, as the app bar names it.
pub(in crate::egui_app) const LIBRARY_MENU: &str = "Library menu";
/// The rows, in menu order.
pub(in crate::egui_app) const TOOLS: &str = "Tools\u{2026}";
pub(in crate::egui_app) const MACHINES: &str = "Machines\u{2026}";
pub(in crate::egui_app) const POSTS: &str = "Post processors\u{2026}";
pub(in crate::egui_app) const FIXTURES: &str = "Fixtures\u{2026}";
pub(in crate::egui_app) const THREADS: &str = "Threads\u{2026}";
pub(in crate::egui_app) const RECIPES: &str = "Cut recipes\u{2026}";
/// Why the Threads row is grey.
const THREADS_WHY: &str = "The thread library is a part of the Threading page: select a Threading operation";

/// Which library a row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum Library {
    Tools,
    Machines,
    Posts,
    Fixtures,
    Recipes,
}

/// Open `library` for the active setup (the implicit one when the document has none).
pub(in crate::egui_app) fn open(ui: &egui::Ui, state: &mut State, library: Library) {
    let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
    match library {
        Library::Tools => super::run::run_cmd(super::cmd::Cmd::Tools, state),
        Library::Machines => state.open_machines_window(&setup),
        Library::Posts => state.open_post_window(&setup),
        Library::Fixtures => state.open_fixture_library_insert(setup),
        Library::Recipes => crate::egui_app::browser_pane::cut_recipe_dialog::open_apply(ui.ctx(), state),
    }
}

/// The rows of the Library menu.
pub(super) fn items(rows: &mut Rows, _state: &State) -> Vec<Item> {
    vec![
        rows.item(TOOLS, Act::Library(Library::Tools)),
        rows.item(MACHINES, Act::Library(Library::Machines)),
        rows.item(POSTS, Act::Library(Library::Posts)),
        rows.item(FIXTURES, Act::Library(Library::Fixtures)),
        rows.item(THREADS, Act::Nothing).off_because(Some(THREADS_WHY.to_owned())),
        rows.item(RECIPES, Act::Library(Library::Recipes)),
    ]
}
