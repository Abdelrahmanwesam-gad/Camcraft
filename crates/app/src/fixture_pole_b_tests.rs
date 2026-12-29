//! A swing between the upright and A 90 is read at the B that the post writes (#9840).
//! Provenance: the numbers of the issue; the machines of the tests of #9778 and #8085.

use super::*;
use crate::cl::{Move, MoveKind, angles_to_axis};
use crate::fixture::FixtureBox;
use crate::fixture_table_head::tests::endless_b_table;
use crate::fixture::a_turn_tests::{machine as a_table_with, seam_world};
use crate::geometry::Point3;
use crate::machine::Machine;

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];

/// One move for each pose [A, B], all at the tip of the issue. An A 0 B 0 is the upright as stated.
fn swing(kind: MoveKind, poses: &[[f64; 2]]) -> Toolpath {
    let p = Point3::new(13.375, 39.968, 2.728);
    let feed = (kind == MoveKind::Feed).then_some(500.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(kind, p, p, feed) }).collect())
}

/// The moves of `path` that strike the box of the issue on `m`, the box standing still or riding the part.
fn struck(m: &Machine, path: &Toolpath, stands_still: bool) -> Vec<usize> {
    let steel = FixtureBox { min: Point3::new(1.068, 16.481, 16.093), max: Point3::new(9.732, 20.087, 23.212) };
    struck_by(m, path, steel, stands_still, 10.0)
}

/// A 1 mm box on the tool axis, `up` mm from the tip, with the tool at A `a` and B `b`.
fn on_the_tool(up: f64, a: f64, b: f64) -> FixtureBox {
    let tip = swing(MoveKind::Rapid, &[[0.0, 0.0]]).moves[0].to;
    let axis = angles_to_axis([a, b, 0.0]).expect("an axis");
    let at = |d: f64| Point3::new(tip.x + up * axis[0] + d, tip.y + up * axis[1] + d, tip.z + up * axis[2] + d);
    FixtureBox { min: at(-0.5), max: at(0.5) }
}

/// A `holder` of 3 mm is no wider than the shank: the law reads a wider one with a margin at its nose.
fn struck_by(m: &Machine, path: &Toolpath, steel: FixtureBox, stands_still: bool, holder: f64) -> Vec<usize> {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: holder, holder_len: 20.0 };
    let steel = [steel];
    let (turning, fixed) = if stands_still { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
    let wh = Workholding { a_turn_short: false, turning, fixed, axis: None, chain: None };
    let hits = swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0)).expect("judged");
    crate::fixture_struck::warned_moves(&hits)
}

/// The row of the issue: the strike is 1.8 mm deep with B held at 0, for each stated B.
#[test]
fn a_swing_to_the_pole_strikes_for_each_stated_b() {
    let m = endless_b_table();
    for (kind, b) in KINDS.into_iter().flat_map(|k| (-17..=17).map(move |i| (k, f64::from(i) * 10.0))) {
        for stands_still in [false, true] {
            assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b]]), stands_still), vec![1], "{kind:?} B{b}, stands still: {stands_still}");
            // Back up again: the swing away from the pole sweeps the same space.
            assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b], [0.0, 0.0]]), stands_still), vec![1, 2], "{kind:?} B{b} and back");
        }
    }
}

/// B 180 and B -180 are one pose, and the sweep turns between them through B 0. The table does not turn:
/// the swing is at B 180, where the box is.
#[test]
fn a_swing_to_the_pole_at_the_seam_is_read_at_the_held_b() {
    let m = endless_b_table();
    let steel = on_the_tool(15.0, 55.0, 180.0);
    for (kind, held, stated) in KINDS.into_iter().flat_map(|k| [(180.0, 180.0), (180.0, -180.0), (-180.0, 180.0), (-180.0, -180.0)].map(|(h, s)| (k, h, s))) {
        let path = swing(kind, &[[20.0, held], [90.0, stated]]);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{kind:?}: B{held} held, B{stated} stated");
    }
}

/// A half turn out of the pole: the table goes to B -180 through B -90, and the letters say B 180.
#[test]
fn a_half_turn_out_of_the_pole_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 55.0, -90.0), false, 3.0), vec![2], "{kind:?}");
    }
}

/// The function that the post gate calls, with the tool of the operation: steel on the shank half
/// way up the swing is struck. A swing at B 90 passes 7 mm beside it.
#[test]
fn the_post_gate_reads_the_swing_at_the_held_b() {
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    let tip = path.moves[0].to;
    let s = 15.0 * std::f64::consts::FRAC_1_SQRT_2;
    let at = |d: f64| Point3::new(tip.x + d, tip.y - s + d, tip.z + s + d);
    let steel = [FixtureBox { min: at(-0.5), max: at(0.5) }];
    let hits = |m: &Machine| {
        machine::set(&world, "m.mch", Some(m));
        crate::fixture_struck::warned_moves(&crate::fixture_struck::op_hits(&world, &op, &path, &steel, &[], &[]).expect("judged"))
    };
    let held = endless_b_table();
    let mut stated = held.clone();
    stated.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B").travel = Some((-360.0, 360.0));
    assert_eq!(hits(&held), vec![1], "the table holds B 0");
    assert_eq!(hits(&stated), Vec::<usize>::new(), "a table with a travel turns to B 90 on the way");
}

/// An A table under a B head goes to B 0 at the pole, whatever B the path states.
#[test]
fn a_chain_with_a_outside_is_read_at_b_zero() {
    let m = a_table_with(Some("b_head"));
    for (kind, b) in KINDS.into_iter().flat_map(|k| [-150.0, -40.0, 60.0, 170.0].map(|b| (k, b))) {
        assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b]]), false), vec![1], "{kind:?} B{b}");
    }
}

/// The travel of A leaves only A -90 B 180 (the pre-check of #9845): the tool goes round by +X. A cube
/// on the shank there is struck, and the stated way and the one at B 0 pass it 15 mm beside.
#[test]
fn a_chain_that_goes_to_a_minus_90_b_180_is_read_on_that_way() {
    let open = a_table_with(Some("b_head"));
    let flips = crate::pole_swing::tests::with_travel(open.clone(), "A", (-120.0, 30.0));
    let steel = on_the_tool(15.0, 0.0, 90.0);
    for (kind, b) in KINDS.into_iter().flat_map(|k| [0.0, 50.0, -50.0, 170.0].map(|b| (k, b))) {
        let path = swing(kind, &[[0.0, 0.0], [90.0, b]]);
        assert_eq!(struck_by(&flips, &path, steel, false, 3.0), vec![1], "{kind:?} B{b}: to A -90 B 180");
    }
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 0.0]]);
    assert_eq!(struck_by(&open, &path, steel, false, 3.0), Vec::<usize>::new(), "to A 90 B 0");
}

/// A half turn with no pole in the path: the table goes through B -90, and the letters through B 90.
#[test]
fn a_half_turn_with_no_pole_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 0.0], [20.0, 180.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 20.0, -90.0), false, 3.0), vec![1], "{kind:?}");
    }
}

/// The table that stands at B 180 goes on to B 360 (finding 5086867166): out of the pole back to the upright
/// it passes B 234 and not B 126.
#[test]
fn a_turn_out_of_the_pole_from_b_180_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 180.0], [90.0, 180.0], [0.0, 0.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 63.0, 234.0), false, 3.0), vec![2], "{kind:?}");
    }
}

/// Steel that stands still is read one time, at the joints (finding 5086867149): a clamp that the half turn
/// of the table to B -180 passes is not held for a turn to B 180.
#[test]
fn a_clamp_that_the_half_turn_passes_stays_clear() {
    let m = endless_b_table();
    // A 1 mm box of the grid of the finding, and one 5 mm nearer.
    let clamp = |x: f64| FixtureBox { min: Point3::new(x - 0.5, 14.5, 24.5), max: Point3::new(x + 0.5, 15.5, 25.5) };
    let half_turn = |kind| swing(kind, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
    for kind in KINDS {
        assert_eq!(struck_by(&m, &half_turn(kind), clamp(-20.0), true, 3.0), Vec::<usize>::new(), "{kind:?}: off the way");
    }
    assert_eq!(struck_by(&m, &half_turn(MoveKind::Feed), clamp(-15.0), true, 3.0), vec![2], "on the way");
}

/// The mirror of A -90 B 180: a travel with A 90 only, and A -90 stated (finding 5086764288).
#[test]
fn a_stated_a_minus_90_that_posts_a_90_b_180_is_read_on_that_way() {
    let open = a_table_with(Some("b_head"));
    let flips = crate::pole_swing::tests::with_travel(open.clone(), "A", (-30.0, 120.0));
    let steel = on_the_tool(15.0, 0.0, 90.0);
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [-90.0, 0.0]]);
        assert_eq!(struck_by(&flips, &path, steel, false, 3.0), vec![1], "{kind:?}: to A 90 B 180");
        assert_eq!(struck_by(&open, &path, steel, false, 3.0), Vec::<usize>::new(), "{kind:?}: to A -90 B 0");
    }
}
