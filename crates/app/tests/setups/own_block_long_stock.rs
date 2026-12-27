//! #9432: the height that "Probe work offset" expects on a stock that is so long
//! that its grid has a larger cell than the probe needs. A wall beside the touch
//! is not the height of the touch.
//! Gate map: covers app::operation::setup_probe_aim, app::operation::stamp_8755
//! and sim::stock_sim::touch_top.
//! Provenance: our own blocks, our own numbers (the table of the issue).

use super::own_block_copy_off::{copied, probe_target_z};
use super::own_block_probed::{carried, hold, job};
use super::{CreateOperation, Height, History, OpParams, SrcRef, at, catalog_tool, model};
use camcraft_app::commands::{
    ActivateSetup, AddTool, GenerateOperation, ImportModel, RegenerateProgram, SetSetupProbeWorkOffset, SetSetupWorkOffset, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::World;

const FLOOR: f64 = 19.6;

fn block(dx: f64) -> StockShape {
    StockShape::Box { dx, dy: 200.0, dz: 20.0 }
}

/// One pass along X of a cutter of 50 mm to Z19.6. Its wall is at `wall` (Y), and
/// the floor is on the side of the touch at Y0, or on the other side of the wall.
fn long_slot(wall: f64) -> OpParams {
    let y = wall - 25.0;
    OpParams::Slot {
        links: Links::PLANAR, a: Point2::new(-60.0, y), b: Point2::new(60.0, y), width: 50.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(25.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(FLOOR),
        stepdown: 4.0, stepover: 20.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Plunge, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0, picks: Default::default(),
    }
}

/// Setup1 has the slot, and Setup2 only the probe, on its own stock or on what
/// Setup1 leaves. `bar`: the stock of Setup1 is a model of that size.
fn probed_after(length: f64, wall: f64, own_stock: bool, bar: bool) -> World {
    let second = if own_stock { hold(block(length), false, Vec::new()) } else { carried(Vec::new()) };
    let world = job(vec![hold(block(length), false, Vec::new()), second]);
    let mut h = History::default();
    let mill = Tool { diameter: 50.0, shank_d: 50.0, flute_len: 30.0, ..catalog_tool("EM-0400-2FL") };
    h.execute(&world, AddTool::new(&world, "WIDE", mill).expect("tool"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    if bar {
        let half = length * 0.5;
        h.execute(&world, ImportModel::from_mesh("bar", cube(Point3::new(-half, -100.0, 0.0), Point3::new(half, 100.0, 20.0))));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "bar".into() }, at(0.0, 0.0, 0.0)).expect("bar"));
    }
    h.execute(&world, CreateOperation::new(&world, "Wide", "WIDE", SrcRef::Stock, long_slot(wall)).expect("slot"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
    h.execute(&world, RegenerateProgram::new(&world));
    let e = model::find_by_name(&world, "Wide").expect("slot");
    assert!(model::toolpath_of(&world, &e).is_some_and(|t| !t.path.moves.is_empty()), "the slot has a path");
    world
}

/// The rows of the issue, and the wall on the other side of the touch: there the
/// block stands under the probe to its top.
const ROWS: [(f64, f64, f64); 6] =
    [(2000.0, 0.6, FLOOR), (2000.0, 0.8, FLOOR), (200.0, 0.6, FLOOR), (2000.0, -0.6, 20.0), (2000.0, -0.8, 20.0), (200.0, -0.6, 20.0)];

#[test]
fn a_wall_beside_the_touch_on_a_long_stock_is_not_its_height() {
    for own_stock in [false, true] {
        for (length, wall, want) in ROWS {
            let z = probe_target_z(&probed_after(length, wall, own_stock, false));
            assert!((z - want).abs() < 1e-4, "{length} mm, wall Y{wall}, own stock {own_stock}: Z{z}");
        }
    }
}

/// Copy 1 is off and 60 mm away. Copy 2 cuts at the place of the row.
#[test]
fn a_pattern_folder_ahead_has_the_same_rule() {
    for own_stock in [false, true] {
        for (length, wall, want) in ROWS {
            let world = probed_after(length, wall - 60.0, own_stock, false);
            copied(&world, "Wide", [0.0, 1.0, 0.0], (2, 60.0), false);
            let z = probe_target_z(&world);
            assert!((z - want).abs() < 1e-4, "{length} mm, wall Y{wall}, own stock {own_stock}: Z{z}");
        }
    }
}

/// The stock of Setup1 is a model that no setup carries, so its grid keeps no
/// cuts: with a wall beside the touch the probe has no height, and says why.
#[test]
fn a_height_that_the_long_stock_does_not_show_is_refused_by_name() {
    let world = probed_after(2000.0, 0.6, true, true);
    let why = GenerateOperation::new(&world, "ProbeWCS1").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("the stock is 200") && why.contains("mm long") && why.contains("Probe work offset"), "{why}");
    // Away from the wall the same stock has one height.
    let z = probe_target_z(&probed_after(2000.0, 10.0, true, true));
    assert!((z - FLOOR).abs() < 1e-4, "Z{z}");
}
