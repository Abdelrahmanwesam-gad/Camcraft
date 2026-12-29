//! The table angle that a fixture that stands still is read at (#9778): a table that turns
//! without end, with upright moves between the leans, and the pad of the steel.
//! Provenance: the shipped tilt-head file with its B put under the part; our own paths.

use serde_json::{Value, json};

use super::*;
use crate::cl::{Move, MoveKind, angles_to_axis};
use crate::machine::parse_mch;
use crate::tools::ToolGeom;

/// The built-in tilt head with its B under the part. The B has no travel and unwinds.
fn endless_b_table() -> Machine {
    let mut m: Value = serde_json::from_str(include_str!("../../../assets/machines/tilthead.mch")).expect("mch");
    let parts = &mut m["kinematics"]["default"]["parts"][0]["parts"];
    let head = parts[1]["parts"][0]["parts"][0]["parts"][0].take();
    parts[1]["parts"][0]["parts"] = json!([head]);
    parts[0]["parts"][0]["parts"] = json!([{
        "id": "tlb", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "rollover": false, "resolution": 0.001
    }]);
    parse_mch(&m.to_string()).expect("parses")
}

/// A rapid that stays at X10, one for each pose [A, B].
fn at_x10(poses: &[[f64; 2]]) -> Toolpath {
    let p = Point3::new(10.0, 0.0, 0.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(MoveKind::Rapid, p, p, None) }).collect())
}

fn run(poses: &[[f64; 2]]) -> MachinePath {
    let m = endless_b_table();
    let (tilt, table) = table_and_head(&m).expect("a B table under an A head");
    read(&m, tilt, table, &at_x10(poses), Point3::new(0.0, 0.0, 0.0)).expect("read").expect("the table turns")
}

/// The tips of the pieces of source move `at`.
fn tips(run: &MachinePath, at: usize) -> Vec<Point3> {
    run.path.moves.iter().zip(&run.source).filter(|(_, s)| **s == at).map(|(m, _)| m.to).collect()
}

/// At A 90 each B holds the same tool axis, so the post keeps the held B. After an upright
/// move that is B 0, not the B 90 of the lean before it.
#[test]
fn an_upright_move_takes_the_table_back_before_the_next_pole() {
    let run = run(&[[30.0, 90.0], [0.0, 0.0], [90.0, 0.0]]);
    let end = *tips(&run, 2).last().expect("the pole move");
    assert!((end.x - 10.0).abs() < 1e-6 && end.z.abs() < 1e-6, "B0: the part stands as drawn, {end:?}");
}

/// From the upright the table turns the short way to B -90, and not on from the B 90 before.
#[test]
fn the_sweep_after_an_upright_move_starts_from_it() {
    let run = run(&[[30.0, 90.0], [0.0, 0.0], [30.0, -90.0]]);
    // A tip at X10 stands at X10 cos B, Z10 sin B: B 0 to -90 keeps it at Z 0 or under it.
    let turn = tips(&run, 2);
    assert!(turn.len() > 4 && turn.iter().all(|p| p.z < 1e-6 && p.x > -1e-6), "{turn:?}");
}

/// A lean at B 190 (letters B -170) goes back to the upright at B 360: on, and not back.
#[test]
fn a_table_past_a_half_turn_goes_on_to_the_whole_turn() {
    let run = run(&[[30.0, 90.0], [30.0, 170.0], [30.0, -170.0], [0.0, 0.0]]);
    let turn = tips(&run, 3);
    // B 190 to 360: under the line all the way.
    assert!(turn.len() > 4 && turn.iter().all(|p| p.z < 1e-6), "{turn:?}");
}

/// The steel grows by the pad of the path: the true tip can stand that far off it.
#[test]
fn the_steel_grows_by_the_pad() {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 10.0, holder_len: 20.0 };
    let stack = camcraft_tools::holder_profile::HolderStack::cylinder(&tool);
    // The holder ends at X10. The box starts 0.5 mm past it.
    let steel = FixtureBox { min: Point3::new(10.5, -5.0, 22.0), max: Point3::new(20.0, 5.0, 35.0) };
    let hits = |pad: f64| {
        let run = MachinePath { path: at_x0(), source: vec![7], pad };
        standing_hits(&run, (&tool, &stack), &[steel], None, &[], 0.0)
    };
    assert_eq!(hits(0.0), vec![], "clear of the holder");
    assert!(matches!(hits(1.0)[..], [Warning::FixtureHit { at: 7, .. }]), "{:?}", hits(1.0));
}

/// One upright feed along Y at X0.
fn at_x0() -> Toolpath {
    let p = |y: f64| Point3::new(0.0, y, 0.0);
    Toolpath::new(vec![Move::new(MoveKind::Feed, p(-1.0), p(1.0), Some(100.0))])
}
