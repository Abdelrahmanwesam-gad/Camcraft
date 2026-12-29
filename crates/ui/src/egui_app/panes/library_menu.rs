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
    open_in(state, library);
}

/// The way in that has no window to raise (the command search): open `library` for the active
/// setup. Cut recipes asks through the state, as the Browser's menu does.
pub(in crate::egui_app) fn open_in(state: &mut State, library: Library) {
    let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
    match library {
        Library::Tools => super::run::run_cmd(super::cmd::Cmd::Tools, state),
        Library::Machines => state.open_machines_window(&setup),
        Library::Posts => state.open_post_window(&setup),
        Library::Fixtures => state.open_fixture_library_insert(setup),
        Library::Recipes => state.cut_recipe_apply = true,
    }
}

/// One library window of the program: the library it shows, its row in the menu, the salt of its
/// window id, and the file that draws it. The windows take their id from [`window_id`], the menu
/// builds its rows from this list, and the structural guard
/// (`tests/view_menu/library_guard.rs`) reads it: a library window with no entry here goes red.
#[cfg_attr(not(test), allow(dead_code))] // `file` is read by the guard test
pub(in crate::egui_app) struct LibraryWindow {
    pub library: Library,
    pub row: &'static str,
    pub id: &'static str,
    pub file: &'static str,
}

/// The library windows, in menu order.
pub(in crate::egui_app) const WINDOWS: [LibraryWindow; 5] = [
    LibraryWindow { library: Library::Tools, row: TOOLS, id: "tool-library", file: "tool_library_dialog/window.rs" },
    LibraryWindow { library: Library::Machines, row: MACHINES, id: "machines-window", file: "machines_window.rs" },
    LibraryWindow { library: Library::Posts, row: POSTS, id: "post-window", file: "post_process_window.rs" },
    LibraryWindow { library: Library::Fixtures, row: FIXTURES, id: "fixture-library", file: "fixture_library_dialog.rs" },
    LibraryWindow { library: Library::Recipes, row: RECIPES, id: "cut-recipe-dialog", file: "cut_recipe_dialog.rs" },
];

/// The window id of `library`'s window.
pub(in crate::egui_app) fn window_id(library: Library) -> egui::Id {
    egui::Id::unique(WINDOWS.iter().find(|w| w.library == library).map_or("", |w| w.id))
}

/// Bring the open window of `library` to the front. Returns whether one is open.
fn raise_if_open(ctx: &egui::Context, state: &State, library: Library) -> bool {
    use crate::egui_app::browser_pane::cut_recipe_dialog;
    let open = match library {
        Library::Tools => state.tool_library.is_some(),
        Library::Machines => state.machines_pane.window.is_some(),
        Library::Posts => state.post_window.is_some(),
        Library::Fixtures => state.fixture_lib.is_some(),
        Library::Recipes => cut_recipe_dialog::prompts::is_open(ctx),
    };
    if open {
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, window_id(library)));
    }
    open
}

/// The rows of the Library menu.
pub(super) fn items(rows: &mut Rows, _state: &State) -> Vec<Item> {
    WINDOWS.iter().map(|w| rows.item(w.row, Act::Library(w.library))).collect()
}
