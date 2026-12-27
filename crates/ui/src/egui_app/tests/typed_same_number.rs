//! A number that is typed over itself, key by key in its own row, is a number of the user:
//! on each page the row that took the text names it. A click in a field and out of it is not.
//! Provenance: our own tests; no vendor material.

use egui::accesskit::Role;

use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, seed_for_tool, seed_params};
use camcraft_app::tools::catalog;

use super::super::dialog_tests::{opened_with, page};
use super::super::op_tabs::{SEC_FEEDS, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::*;

/// The page of a new operation with `tool`, open on the section `tab`.
fn section(kind: &str, tool: &str, tab: usize) -> Harness<'static, State> {
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
    let its = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    seed_for_tool(&State::new().world, &mut p, &its);
    let mut st = opened_with(p, tool);
    st.op_tab = tab;
    st.op_groups.show_only(st.op_ui.params.kind(), tab);
    let mut h = page(st);
    h.run();
    h
}

/// Apply, with the keys in no field: a command waits for a field that has them.
fn apply(h: &mut Harness<'static, State>) {
    h.ctx.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
    h.run_steps(3);
    h.state_mut().apply_operation_params("Op");
    h.state_mut().drain_actions();
    h.run_steps(2);
    assert!(h.state().pending.is_empty() && !h.state().has_page_edits(), "{}", *h.state().status);
}

fn origins(h: &Harness<'static, State>) -> camcraft_app::operation::origins::NumberOrigins {
    let st = h.state();
    model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op").origins
}

#[test]
fn the_same_number_typed_in_each_row_is_the_users() {
    let mut seen = Vec::new();
    for (kind, tool, tab, row, numbers) in [
        ("2D Pocket", "EM-0600-4FL", SEC_FEEDS, "Feed", &[Number::Feed][..]),
        ("Bore", "EM-0600-4FL", SEC_FEEDS, "Plunge feed", &[Number::Plunge]),
        ("2D Pocket", "EM-0600-4FL", SEC_PASSES, "Stepover", &[Number::Stepover]),
        ("2D Pocket", "EM-0600-4FL", SEC_HEIGHTS, "Stepdown", &[Number::Stepdown]),
        ("2D Pocket", "EM-0600-4FL", SEC_PASSES, "Stepdown", &[Number::Stepdown]),
        ("2D Contour", "EM-0600-4FL", SEC_LEADS, "Lead arc radius", &[Number::Lead]),
        ("Face", "EM-0600-4FL", SEC_PASSES, "Stepover (Y spacing)", &[Number::Stepover]),
        ("Drill", "DR-0600", SEC_FEEDS, "Feed", &[Number::Feed, Number::Plunge]),
    ] {
        let mut h = section(kind, tool, tab);
        let Some(field) = h.query_by_role_and_label(Role::SpinButton, row) else { continue };
        let text = field.value().expect("a value");
        let number = text.split_whitespace().next().expect("a number").to_owned();
        let before = h.state().op_ui.params.clone();
        // In and out: nothing was typed.
        field.focus();
        h.run_steps(2);
        h.key_press(Key::Tab);
        h.run_steps(3);
        assert!(!h.state().has_page_edits(), "{kind}, {row}: a look is no edit");
        let field = h.get_by_role_and_label(Role::SpinButton, row);
        field.focus();
        field.type_text(&number);
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert!(h.state().has_page_edits(), "{kind}, {row}: {number} is typed");
        assert_eq!(h.state().op_ui.params, before, "{kind}, {row}");
        apply(&mut h);
        for n in numbers {
            assert_eq!(origins(&h).of(*n), Origin::Typed, "{kind}, {row}, {n:?}");
        }
        seen.push(row);
    }
    for row in ["Feed", "Plunge feed", "Stepover", "Stepdown", "Lead arc radius", "Stepover (Y spacing)"] {
        assert!(seen.contains(&row), "no page has the row {row}: {seen:?}");
    }
    assert_eq!(seen.iter().filter(|r| **r == "Feed").count(), 2, "the drill too");
}

/// The speed that a change left, typed again in its field, is the word of the user: the page
/// does not say any more that another one is held. A click in the field is no edit.
#[test]
fn the_speed_that_stands_typed_again_is_an_edit() {
    let mut h = section("2D Pocket", "EM-1000-4FL", SEC_FEEDS);
    h.state_mut().put_speed_in_draft(Some(6000.0));
    apply(&mut h);
    let st = h.state_mut();
    let tool = model::find_by_name(&st.world, "EM-1000-4FL").and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
    let wide = camcraft_app::tools::Tool { diameter: 20.0, shank_d: 20.0, ..tool };
    st.execute_edit(camcraft_app::commands::ChangeTool::new(&st.world, "EM-1000-4FL", wide).expect("twice as wide"));
    st.sync_ops_ui();
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, Some(3000.0));
    let held = |h: &Harness<'static, State>| h.query_by_label_contains("speed 6000, held at 3000 rpm").is_some();
    assert!(held(&h));
    let field = |h: &Harness<'static, State>, text: &str| {
        let f = h.get_by_role_and_label(Role::TextInput, "Operation spindle speed");
        f.focus();
        if !text.is_empty() {
            f.type_text(text);
        }
    };
    field(&h, "");
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert!(!h.state().has_page_edits(), "a look");
    field(&h, "");
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    field(&h, "3000");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!((h.state().op_ui.spindle_rpm, h.state().has_page_edits()), (Some(3000.0), true));
    apply(&mut h);
    h.run_steps(2);
    assert!(!held(&h), "3000 is what was typed");
}

/// A typed surface speed gives a whole speed that does not pass it.
#[test]
fn a_typed_surface_speed_is_rounded_down() {
    let mut h = section("2D Pocket", "EM-1000-4FL", SEC_FEEDS);
    h.state_mut().spindle_as_vc = true;
    h.run_steps(2);
    let field = h.get_by_role_and_label(Role::TextInput, "Operation spindle speed");
    field.focus();
    field.type_text("150");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, Some(4774.0), "Vc 150 on 10 mm is 4774.6 rpm");
    apply(&mut h);
    let st = h.state();
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    assert_eq!(op.spindle_rpm, Some(4774.0), "what the post writes");
}
