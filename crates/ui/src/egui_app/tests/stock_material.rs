//! #2015: the Stock page states the stock's workpiece material - a
//! Material group after Size, and a pick is one undoable
//! `SetStockMaterial` through the shell's queue.
//! Provenance: our own page law.

use super::*;

use camcraft_app::stock::StockShape;
use camcraft_app::tools::WorkMaterial;

#[test]
fn the_stock_page_states_the_stock_material_through_one_undo_step() {
    let mut harness = shell_harness();
    {
        let st = &mut harness.state_mut().state;
        if camcraft_app::setup::stock_entity(&st.world, None).is_none() {
            let cmd = camcraft_app::commands::SetStock::new(
                &st.world,
                StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 },
                Default::default(),
            )
            .expect("stock");
            st.history.execute(&st.world, cmd);
        }
        st.ui_target = UiTarget::Stock;
    }
    harness.run();
    let top = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect().top();
    let (size, material, more) = (top(&harness, "Size"), top(&harness, "Workpiece material"), top(&harness, "Position and rotation"));
    assert!(size < material && material < more, "the material sits under the size: {size} {material} {more}");
    let st = &mut harness.state_mut().state;
    let active = camcraft_app::setup::active(&st.world);
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::Brass)));
    st.drain_actions();
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), Some(WorkMaterial::Brass));
    assert!(st.history.undo(&st.world));
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), None);

    // #3262: Copper is in ALL at its discriminant index and selectable on stock.
    assert_eq!(WorkMaterial::ALL.get(WorkMaterial::Copper as usize), Some(&WorkMaterial::Copper));
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::Copper)));
    st.drain_actions();
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), Some(WorkMaterial::Copper));
    assert!(st.history.undo(&st.world));
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), None);
}

/// #9632: the page of a setup that takes over a stock shows the material of that stock, says
/// whose it is, and a pick there is one for both.
#[test]
fn the_page_of_a_taken_stock_shows_and_sets_its_material() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource, SetStock};
    let mut harness = shell_harness();
    let names = {
        let st = &mut harness.state_mut().state;
        while camcraft_app::setup::names(&st.world).len() < 2 {
            let from = camcraft_app::setup::names(&st.world).pop();
            st.history.execute(&st.world, CreateSetup::new(&st.world, None, from.as_deref()).expect("setup"));
        }
        let names = camcraft_app::setup::names(&st.world);
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(&names[0])).expect("first"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
        st.history.execute(&st.world, SetSetupStockSource::new(&st.world, &names[1], camcraft_app::setup_stock::StockSource::FromPrevious).expect("carry"));
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(&names[1])).expect("second"));
        st.ui_target = UiTarget::Stock;
        st.doc_version += 1;
        names
    };
    harness.run_steps(3);
    let line = format!("The stock of {}, which this setup takes over. A pick here is for both.", names[0]);
    assert!(harness.query_by_label(&line).is_some());
    let st = &mut harness.state_mut().state;
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::Brass)));
    st.drain_actions();
    for name in &names {
        assert_eq!(camcraft_app::stock_material::of_setup(&st.world, Some(name)), Some(WorkMaterial::Brass), "{name}");
    }
}

#[path = "chip_load_rows.rs"]
mod chip_load_rows; // #8143: the chip pair on the operation and in the Issues card
