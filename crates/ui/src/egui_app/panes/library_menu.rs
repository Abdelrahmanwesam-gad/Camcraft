//! The Library menu of the bar (#9761): one row for each library that the
//! program has. A row opens the window that the library has today; the other
//! ways in (the Browser, the pages, the command search) stay. A library with
//! no window of its own (the thread library is a part of the Threading page)
//! has no row. Our own code; no vendor material.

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
pub(in crate::egui_app) const RECIPES: &str = "Cut recipes\u{2026}";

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
pub(in crate::egui_app) fn open(ctx: &egui::Context, state: &mut State, library: Library) {
    // A window of this library is open already, maybe with a draft in it: the row only brings
    // that one to the front and changes nothing in it.
    if raise_if_open(ctx, state, library) {
        return;
    }
    let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
    match library {
        Library::Tools => super::run::run_cmd(super::cmd::Cmd::Tools, state),
        Library::Machines => state.open_machines_window(&setup),
        Library::Posts => state.open_post_window(&setup),
        Library::Fixtures => state.open_fixture_library_insert(setup),
        Library::Recipes => crate::egui_app::browser_pane::cut_recipe_dialog::open_apply(ctx, state),
    }
}

/// Bring the open window of `library` to the front. Returns whether one is open.
fn raise_if_open(ctx: &egui::Context, state: &State, library: Library) -> bool {
    use crate::egui_app::browser_pane::cut_recipe_dialog;
    let (open, id) = match library {
        Library::Tools => (state.tool_library.is_some(), egui::Id::unique("tool-library")),
        Library::Machines => (state.machines_pane.window.is_some(), crate::egui_app::machines_window::window_id()),
        Library::Posts => (state.post_window.is_some(), crate::egui_app::post_process_window::window_id()),
        Library::Fixtures => (state.fixture_lib.is_some(), egui::Id::unique("fixture-library")),
        Library::Recipes => (cut_recipe_dialog::prompts::is_open(ctx), egui::Id::unique("cut-recipe-dialog")),
    };
    if open {
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
    }
    open
}

/// The rows of the Library menu.
pub(super) fn items(rows: &mut Rows, _state: &State) -> Vec<Item> {
    vec![
        rows.item(TOOLS, Act::Library(Library::Tools)),
        rows.item(MACHINES, Act::Library(Library::Machines)),
        rows.item(POSTS, Act::Library(Library::Posts)),
        rows.item(FIXTURES, Act::Library(Library::Fixtures)),
        rows.item(RECIPES, Act::Library(Library::Recipes)),
    ]
}
