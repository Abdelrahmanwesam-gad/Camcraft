//! #9962: the switch of all toolpaths is drawn where the user looks: a row of the View menu of
//! the bar and a button of the default bottom bar, both the one command `Cmd::Paths`. It had only
//! the Browser's View drop-down and the command search since the ribbon became one row.
//! Gate map: covers ui::egui_app::panes (view_menus), ui::egui_app::viewport_toolbar.
//! Provenance: our own tests over our own shell; no vendor material.

use egui::Vec2;
use egui::accesskit::Role;

use super::*;
use crate::egui_app::viewport_bar::Nav;
use crate::egui_app::viewport_toolbar::{self as bar, DEFAULT};

/// The View menu has the group Show with one check row, Toolpaths, that follows the switch and
/// runs the command (the same call as the button and the Browser).
#[test]
fn the_view_menu_has_a_toolpaths_row_that_follows_the_switch() {
    let mut state = State::new();
    state.show_all_paths = false;
    let rows = panes::view_menu_rows(&state);
    let at = rows.iter().position(|i| i.label == panes::TOOLPATHS).expect("the row Toolpaths");
    assert_eq!(rows[at].checked, Some(false));
    assert_eq!(rows[at - 1].label, "Show", "under the group Show");
    state.show_all_paths = true;
    let rows = panes::view_menu_rows(&state);
    assert_eq!(rows.iter().find(|i| i.label == panes::TOOLPATHS).map(|i| i.checked), Some(Some(true)));
}

/// The bar button, the menu row and the command search are one command: the three words say the
/// same thing, and the search names the View menu as its place.
#[test]
fn the_three_names_and_the_place_of_the_switch_agree() {
    assert_eq!(panes::TABLE.iter().find(|r| r.cmd == Cmd::Paths).map(|r| (r.label, r.menu)), Some(("Toolpaths", Some(panes::Menu::View))));
    assert_eq!(panes::Menu::View.title(), "View");
    assert_eq!(crate::egui_app::viewport_bar::label(Nav::Paths), "Show or hide toolpaths");
    let hits = panes::search_hits(&State::new(), "toolpaths");
    assert!(hits.iter().any(|h| h.cmd == Cmd::Paths && h.path == "View › Toolpaths"), "the search says View: {hits:?}");
    let by_old_word = panes::search_hits(&State::new(), "paths");
    assert!(by_old_word.iter().any(|h| h.cmd == Cmd::Paths), "the word paths still finds it: {by_old_word:?}");
}

/// The default bar has the button, after Frame; it is drawn at 1024 and at 1366 points wide,
/// with the Display button, inside the window.
#[test]
fn the_default_bar_draws_the_toolpaths_button_at_both_widths() {
    assert_eq!(DEFAULT.iter().position(|n| *n == Nav::Paths), DEFAULT.iter().position(|n| *n == Nav::Frame).map(|f| f + 1));
    for width in [1024.0_f32, 1366.0] {
        let mut h = Harness::builder().with_size(Vec2::new(width, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        let button = h.get_by_role_and_label(Role::Button, "Show or hide toolpaths").rect();
        let display = h.get_by_role_and_label(Role::Button, "Display").rect();
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, 768.0));
        assert!(window.contains_rect(button) && window.contains_rect(display), "{width}: {button:?} {display:?}");
        assert!(button.left() > display.left(), "{width}: after the Display button");
    }
}

/// A person whose stored list equals the OLD default (eight buttons) made a choice: it stays
/// as it is and does not get the new button. A person who never changed the bar gets it.
#[test]
fn an_old_stored_default_keeps_its_eight_buttons_and_no_choice_gets_the_new_one() {
    let old = [Nav::Front, Nav::Top, Nav::Right, Nav::Iso, Nav::Orbit, Nav::Pan, Nav::Zoom, Nav::Frame];
    let mut state = State::new();
    assert_eq!(bar::items(&state), DEFAULT.to_vec(), "no choice: the default, with the new button");
    state.viewport_toolbar = Some(old.iter().filter_map(|k| bar::id_of(*k)).map(str::to_owned).collect());
    assert_eq!(bar::items(&state), old.to_vec(), "a stored choice is kept as it is");
    // A list that is the new default is stored as no choice.
    bar::set(&mut state, &DEFAULT);
    assert!(state.viewport_toolbar.is_none());
}
