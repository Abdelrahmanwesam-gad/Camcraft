//! The View menu (#4498, #9758): the flat card rows of the bar's View menu
//! (the card toggles, the debug cards, Panel setups, Reset layout) and Theme (the switcher rows and the
//! colour-vision modes), as SolidCraft kit items (#5959). They file layout
//! requests and commands; nothing here changes state of its own. Our own
//! code; no vendor material.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ColorVision;
use solidcraft_ui_kit::Item;

use crate::egui_app::layout::{self, ViewRow};
use crate::state::{CommandKind, LayoutRequest, Panel, State};

use super::menu_rows::{Act, Rows};

/// The menu text of a row label: a trailing "..." is the one-character "…"
/// of the desktop menu convention, which a row that opens a dialog ends with.
pub(in crate::egui_app) fn dots(label: &str) -> String {
    match label.strip_suffix("...") {
        Some(stem) => format!("{stem}\u{2026}"),
        None => label.to_owned(),
    }
}

/// The label of the row that opens the Settings window's full theme list (#5964).
pub(in crate::egui_app) const MORE_THEMES: &str = "More themes...";

/// The row of View > Panels that folds and opens the ribbon.
pub(in crate::egui_app) const RIBBON: &str = "Ribbon";

/// The Colour vision group title of View > Theme.
pub(in crate::egui_app) const COLOUR_VISION: &str = "Colour vision";

/// The group title of the debug cards in the View menu (#9758).
pub(in crate::egui_app) const DEBUG: &str = "Debug";

/// The group title of the saved setups, and its fixed rows (#9758).
pub(in crate::egui_app) const SETUPS: &str = "Panel setups";
pub(in crate::egui_app) const RESET: &str = "Reset to default";
pub(in crate::egui_app) const SAVE_SETUP: &str = "Save current setup\u{2026}";
pub(in crate::egui_app) const DELETE_SETUP: &str = "Delete setup";
pub(in crate::egui_app) const AUTO_LOAD: &str = "Open as at the last close";
/// The help of the auto-load row: the whole text of the switch.
const AUTO_LOAD_HELP: &str = "Open with the panels as they were at the last close";
/// How many saved setups the menu lists; the rest are not listed.
const MAX_SETUPS: usize = 8;

/// The row of the Debug info card in the View menu.
pub(in crate::egui_app) const DEBUG_INFO: &str = "Debug info";

/// The View menu of the bar (#9758), flat: a check row for each card
/// (Browser, Properties, AI Chat), the ribbon, then the group "Debug" with
/// the hidden debug cards, then the group "Panel setups": the saved setups,
/// Save current setup…, Delete setup, the auto-load switch and Reset to default. The
/// viewport has no row: it is no card and cannot close. A row only files a
/// layout request; the workspace seam carries it out.
pub(super) fn panels(rows: &mut Rows, state: &State) -> Vec<Item> {
    let mut out = Vec::new();
    let cards = layout::ROWS.into_iter().filter_map(|r| match r {
        ViewRow::Panel(p) if p != Panel::OperationGraph => Some((layout::row_label(r), p)),
        _ => None,
    });
    for (label, p) in cards {
        out.push(rows.item(label, Act::Layout(LayoutRequest::Toggle(p))).checked(state.panels_open.get(p)));
    }
    out.push(rows.item(RIBBON, Act::FoldRibbon).checked(!state.ribbon_view.folded));
    out.push(Item::sep());
    out.push(Item::heading(DEBUG));
    let graph = Panel::OperationGraph;
    out.push(rows.item(layout::row_label(ViewRow::Panel(graph)), Act::Layout(LayoutRequest::Toggle(graph))).checked(state.panels_open.get(graph)));
    out.push(rows.item(DEBUG_INFO, Act::Layout(LayoutRequest::ToggleDebugInfo)).checked(state.debug_info_open));
    out.push(Item::sep());
    out.push(Item::heading(SETUPS));
    // The saved setups by name, the first MAX_SETUPS. No check mark: the menu cannot know that a setup is in force
    // and unchanged.
    let mut names: Vec<&str> = state.panel_setups.setups.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    for name in names.iter().take(MAX_SETUPS) {
        out.push(rows.item(name, Act::LoadSetup((*name).to_owned())));
    }
    // The name is typed in the Panel setups window until a small dialog replaces it.
    out.push(rows.item(SAVE_SETUP, Act::PanelSetups));
    if !names.is_empty() {
        let children: Vec<Item> = names.iter().map(|n| rows.item(n, Act::DeleteSetup((*n).to_owned()))).collect();
        out.push(rows.submenu(DELETE_SETUP, children));
    }
    let mut auto = rows.item(AUTO_LOAD, Act::AutoLoad).checked(state.panel_setups.auto_load);
    auto.tip = Some(AUTO_LOAD_HELP.to_owned());
    out.push(auto);
    out.push(rows.item(RESET, Act::Layout(LayoutRequest::Reset)));
    out
}

/// View > Theme: the theme rows (the current one checked), then the
/// colour-vision modes. A pick queues the door's own command; a pick of
/// the theme or mode in force changes nothing.
pub(super) fn theme(rows: &mut Rows, state: &State) -> Vec<Item> {
    let current = theme_of(&state.session_prefs);
    let vision = color_vision_of(&state.session_prefs);
    let mut out = Vec::new();
    for (label, cmd) in state.theme_door_options() {
        if matches!(cmd, CommandKind::SelectThemeDialog) {
            // #5964: the kit's themes are in the Settings window's list.
            out.push(rows.item(&dots(MORE_THEMES), Act::MoreThemes));
        }
        let why = if state.browser_build { crate::browser_files::refusal(&cmd, false) } else { None };
        let text = dots(&label);
        let item = match cmd {
            CommandKind::SelectTheme(r) if r == current => rows.item(&text, Act::Nothing).checked(true),
            CommandKind::SelectTheme(r) => rows.item(&text, Act::Queue(Box::new(CommandKind::SelectTheme(r)))).checked(false),
            other => rows.item(&text, Act::Queue(Box::new(other))),
        };
        out.push(match why {
            Some(why) => item.off_because(Some(why.to_string())),
            None => item,
        });
    }
    out.push(Item::sep());
    out.push(Item::heading(COLOUR_VISION));
    for mode in ColorVision::ALL {
        let act = if mode == vision { Act::Nothing } else { Act::Queue(Box::new(CommandKind::SelectColorVision(mode))) };
        out.push(rows.item(mode.label(), act).checked(mode == vision));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1431, #5957: in the browser build the Browse row is off and says
    /// why on hover (the kit shows the row's tip); the other rows stay on.
    #[test]
    fn browse_is_off_in_the_browser_with_its_reason() {
        for browser in [true, false] {
            let mut state = State::new();
            state.browser_build = browser;
            let items = theme(&mut Rows::default(), &state);
            let browse = items.iter().find(|i| i.label == "Browse\u{2026}").expect("the Browse row");
            assert_eq!(browse.enabled, !browser);
            let tip = browser.then(|| crate::browser_files::NEEDS_PICKER.to_owned());
            assert_eq!(browse.tip, tip);
            let light = items.iter().find(|i| i.label == "Light").expect("the Light row");
            assert!(light.enabled, "a theme row stays on");
        }
    }
}
