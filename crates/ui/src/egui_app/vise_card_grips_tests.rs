//! The lines of the grip above the buttons: one for each built-in vise with a sound hold, with
//! the name of the vise when the setup has more than one. A vise that the user moved has none.
//! Provenance: our own tests.

use egui::Vec2;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::VisePlacement;
use crate::egui_app::test_harness::Harness;
use crate::state::State;

use super::{at, job, listed, place, put};

/// Two vises that CamCraft fitted to the stock; the second one is slid by `slide` when it is
/// given (a move by the user ends the word of the page on its hold).
fn two_vises(inches: bool, slide: Option<(f64, f64)>) -> (Harness<'static, State>, [String; 2]) {
    let mut st = job(true, (100.0, 60.0));
    if inches {
        let cmd = camcraft_app::commands::SetUnits::new(&st.world, camcraft_app::units::Unit::Inches).expect("units");
        st.history.execute(&st.world, cmd);
    }
    let a = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    let b = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    if let Some((x, y)) = slide {
        put(&mut st, &b, at(x, y, 0.0));
    }
    // Two cards are taller than the usual test page: a widget below the window is not read.
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 3000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            let page = ui.max_rect();
            crate::egui_app::layout::card(ui, |ui| crate::egui_app::fixtures_page::fixtures_section(ui, st, Some("Setup1")));
            super::super::settle(ui, st, page);
        },
        st,
    );
    h.run_steps(3);
    (h, [a, b])
}

/// How many lines of the grip start with the name of `vise`, and say its grip.
fn grip_lines_of(h: &Harness<'_, State>, vise: &str) -> usize {
    let u = h.state().units();
    let fact = crate::egui_app::vise_facts::of(h.state(), vise, Some("Setup1")).expect("a vise");
    let grip = fact.seat.map_or(0.0, |s| s.grip);
    let words = format!("{vise}: grips {} {} of stock", camcraft_app::units::len(grip, u, 3), u.suffix());
    h.query_all_by_label_contains(&words).count()
}

/// Each vise with a sound hold has its own line of the grip, with its name; one that the user
/// moved has none (a move ends the record of what CamCraft placed). In mm and in inch.
#[test]
fn each_sound_vise_has_a_line_of_its_grip_with_its_name() {
    for inches in [false, true] {
        let (h, [a, b]) = two_vises(inches, None);
        for v in [&a, &b] {
            let fact = crate::egui_app::vise_facts::of(h.state(), v, Some("Setup1")).expect("a vise");
            assert!(fact.sound().is_some(), "the input state: {v} holds the stock soundly");
            assert_eq!(grip_lines_of(&h, v), 1, "inches {inches}: one line for {v}");
        }
        let (h, [a, b]) = two_vises(inches, Some((0.0, 500.0)));
        let fact = |v: &str| crate::egui_app::vise_facts::of(h.state(), v, Some("Setup1")).expect("a vise");
        assert!(fact(&a).sound().is_some() && fact(&b).sound().is_none(), "the input state: only the first holds soundly");
        assert_eq!(grip_lines_of(&h, &a), 1, "inches {inches}: the vise with a sound hold has its line");
        assert_eq!(h.query_all_by_label_contains(&format!("{b}: grips")).count(), 0, "inches {inches}: the vise that was moved has none");
    }
}
