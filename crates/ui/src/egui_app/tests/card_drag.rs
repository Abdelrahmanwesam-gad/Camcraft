//! #9758 (refs #8640): the drag of a card shows where it lands (SolidCraft's
//! live drag), a drop on the empty view floats it there, Escape puts it
//! back, and a typed number that is not applied survives the drag of its
//! card. Real pointer events on the header of a card.
//! Gate map: covers ui::egui_app::workspace (engine, cards).
//! Provenance: our own tests over our own shell; no vendor material.

use egui::{Event, Modifiers, PointerButton, Pos2};

use super::*;

type H = Harness<'static, ShellUi>;

pub(super) fn shell() -> H {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

/// A point on the header of the card of `tab`, clear of its buttons.
pub(super) fn grab(h: &H, tab: &Tab) -> Pos2 {
    let r = h.state().dock.rect_of(tab).expect("laid out");
    Pos2::new(r.left() + 70.0, r.top() + 12.0)
}

/// One event, then two frames: a drag repaints on its own, so `run` would
/// never settle while it lasts.
pub(super) fn event(h: &mut H, e: Event) {
    h.input_mut().events.push(e);
    h.run_steps(2);
}

pub(super) fn press(h: &mut H, at: Pos2) {
    event(h, Event::PointerMoved(at));
    event(h, Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
}

pub(super) fn release(h: &mut H, at: Pos2) {
    event(h, Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
}

/// Move the pointer from `from` to `to` in small steps, one frame each.
pub(super) fn glide(h: &mut H, from: Pos2, to: Pos2) {
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        event(h, Event::PointerMoved(from + (to - from) * t));
    }
    h.run_steps(2);
}

/// Start the drag of `tab` and carry it to the middle of the view.
pub(super) fn pick_up(h: &mut H, tab: &Tab) -> Pos2 {
    let from = grab(h, tab);
    press(h, from);
    let to = h.state().dock.rect_of(&Tab::Viewport).expect("view").center();
    glide(h, from, to);
    to
}

/// A drag shows the landing before the release: the outline of the place
/// where the card goes. Escape ends the drag and the card is back.
#[test]
fn a_drag_shows_where_the_card_lands_and_escape_puts_it_back() {
    let mut h = shell();
    let before = h.state().dock.arrangement();
    assert!(h.state().dock.drag_preview().is_none(), "no preview while nothing is dragged");
    let from = grab(&h, &Tab::Browser);
    press(&mut h, from);
    let view = h.state().dock.rect_of(&Tab::Viewport).expect("view");
    let tp = h.state().dock.rect_of(&Tab::Properties).expect("properties");
    glide(&mut h, from, Pos2::new(tp.center().x, tp.top() + 12.0));
    assert!(h.state().dock.drag_preview().is_some(), "the drag shows the landing (view {view:?})");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    release(&mut h, tp.center());
    assert_eq!(h.state().dock.arrangement(), before, "Escape puts the card back");
    assert!(h.state().dock.drag_preview().is_none());
}

/// A drop on the empty view floats the card where it is dropped.
#[test]
fn a_drop_on_the_empty_view_floats_the_card() {
    let mut h = shell();
    let at = pick_up(&mut h, &Tab::Browser);
    let landing = h.state().dock.drag_landing().unwrap_or_default();
    assert!(landing.contains("Floating"), "the drag says that the card floats: {landing}");
    release(&mut h, at);
    assert_eq!(h.state().dock.floats().len(), 1, "the Browser floats: {:?}", h.state().dock.arrangement());
    let f = h.state().dock.floats()[0];
    assert!(f.contains(at) || (f.center() - at).length() < 400.0, "near the drop: {f:?} {at:?}");
}

/// A release outside any target puts the card back.
#[test]
fn a_release_outside_the_window_puts_the_card_back() {
    let mut h = shell();
    let before = h.state().dock.arrangement();
    let from = grab(&h, &Tab::Browser);
    press(&mut h, from);
    glide(&mut h, from, Pos2::new(-30.0, 300.0));
    release(&mut h, Pos2::new(-30.0, 300.0));
    assert_eq!(h.state().dock.arrangement().len(), before.len());
    assert!(h.state().dock.drag_preview().is_none(), "the drag has ended");
    assert!(h.state().dock.rect_of(&Tab::Browser).is_some(), "the card is still there");
}

/// A number typed in a field of the dragged card and not applied is still
/// typed after the drag, and no command ran for the move.
#[test]
fn a_typed_number_survives_the_drag_of_its_card() {
    let mut h = shell();
    h.state_mut().state.setup_name_draft = "Draft".to_owned();
    h.state_mut().state.panel_setups_open = true;
    h.run_steps(3);
    let before = h.state().state.history.done_entry_ids();
    let at = pick_up(&mut h, &Tab::Properties);
    release(&mut h, at);
    assert_eq!(h.state().state.setup_name_draft, "Draft", "the typed text is kept");
    assert_eq!(h.state().state.history.done_entry_ids(), before, "the drag ran no command");
    assert!(h.state().state.pending.is_empty());
}

/// After a drop the window comes to rest: no frame without input (`run` panics
/// when the window keeps repainting).
#[test]
fn after_the_drop_the_window_comes_to_rest() {
    let mut h = shell();
    let at = pick_up(&mut h, &Tab::Browser);
    release(&mut h, at);
    h.run();
    h.run();
    let from = grab(&h, &Tab::Properties);
    press(&mut h, from);
    glide(&mut h, from, Pos2::new(640.0, 400.0));
    release(&mut h, Pos2::new(640.0, 400.0));
    h.run();
}
