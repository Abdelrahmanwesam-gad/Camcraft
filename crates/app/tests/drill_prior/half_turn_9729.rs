//! #9729: a 5-Axis Contour with lead 0 and lag 0 round a plain box, from a start
//! pick on one wall to an exit pick on the opposite wall. The tool lies on each
//! wall, so a rapid turns from B 90 to B -90: exactly a half turn, which a machine
//! can make over the tip or under it. Under the tip the holder goes into the
//! block. Verify must name the turn. A high Clearance leaves it clear each way.
//!
//! Provenance: the job of the review of #9766, our own synthetic fixture (a
//! 30 x 20 x 20 box in a 32 x 22 x 20 block); no vendor material.
//!
//! Gate map (#9729): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack_lean, midpose), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

/// The rapids that turn from one X wall to the other, those of them that verify
/// names for the holder, and what the post says.
fn run(clearance: f64) -> (Vec<usize>, Vec<usize>, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 22.0, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    let ball = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 10.0, holder_len: 25.0, ..ball };
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -10.0, 0.0), Point3::new(15.0, 10.0, 20.0))));
    let at = |x: f64| vec![PathPick::xy(Point2::new(x, 0.0))];
    let params = OpParams::Contour5D {
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(15.0),
        bottom_z: Height::fixed(5.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        shank_avoid: false,
        picks: PathPicks { start: at(18.0), exit: at(-18.0), tabs: Vec::new() },
    };
    h.execute(&world, CreateOperation::new(&world, "Walls", "Ball", SrcRef::Entity("part".into()), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Walls").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Walls").expect("op")).expect("path");
    let moves = &tp.path.moves;
    let over = |k: &usize| {
        let (Some(a), Some(b)) = (moves[k - 1].axis, moves[*k].axis) else { return false };
        moves[*k].kind == MoveKind::Rapid && a[2].abs() < 1e-9 && b[2].abs() < 1e-9 && a[0] * b[0] < -0.999
    };
    let turns: Vec<usize> = (1..moves.len()).filter(over).collect();
    let named = |k: &usize| tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { at, part: false, .. } if at == k));
    let hits = turns.iter().copied().filter(named).collect();
    let posted = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    (turns, hits, posted)
}

#[test]
fn a_half_turn_from_wall_to_wall_with_the_holder_in_the_block_is_named_and_holds_the_post() {
    let (turns, hits, posted) = run(40.0);
    assert!(!turns.is_empty(), "the job turns from wall to wall on a rapid");
    assert_eq!(hits, turns, "each turn is named");
    assert!(posted.is_err(), "the post is held");
}

#[test]
fn a_half_turn_from_wall_to_wall_in_clear_air_is_not_named() {
    let (turns, hits, _) = run(100.0);
    assert!(!turns.is_empty(), "the job turns from wall to wall on a rapid");
    assert_eq!(hits, Vec::<usize>::new(), "clear each way");
}
