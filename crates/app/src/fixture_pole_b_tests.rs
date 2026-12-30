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
    struck_as(m, path, steel, (stands_still, holder), true)
}

/// [`struck_by`] for a post that writes the joints of the solver, or A alone.
fn struck_as(m: &Machine, path: &Toolpath, steel: FixtureBox, (stands_still, holder): (bool, f64), joints: bool) -> Vec<usize> {
    let steel = [steel];
    let (turning, fixed) = if stands_still { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
    struck_on_by(m, path, (turning, fixed), holder, joints).0
}

/// The moves of `path` that strike the steel that rides the part or the steel that stands still, and
/// those of them that only the other way round of the table has.
fn struck_on(m: &Machine, path: &Toolpath, steel: (&[FixtureBox], &[FixtureBox]), holder: f64) -> (Vec<usize>, Vec<usize>) {
    struck_on_by(m, path, steel, holder, true)
}

fn struck_on_by(m: &Machine, path: &Toolpath, (turning, fixed): (&[FixtureBox], &[FixtureBox]), holder: f64, joints: bool) -> (Vec<usize>, Vec<usize>) {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: holder, holder_len: 20.0 };
    let wh = Workholding { a_turn_short: false, turning, fixed, axis: None, chain: None };
    let (hits, other) = swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), joints).expect("judged");
    (crate::fixture_struck::warned_moves(&hits), crate::fixture_struck::warned_moves(&other))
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

/// The two laws of the post gate on one path, upright to A 90 with B 90 stated. A table that holds its B
/// is struck at the posted B (#9840), with a clamp that stands still in the job too. A lone A table cannot
/// stand the tool of that turn upright, so the clamp that stands still is refused by name (#9833).
#[test]
fn the_posted_b_and_the_lone_table_are_both_judged() {
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut op = crate::model::operation_of(&world, &e).expect("operation");
    // A 3+2 kind: a rotary kind turns about a line of its own, and the lone table law leaves it alone.
    op.params = operation::OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: operation::Height::fixed(60.0),
        cut_z: operation::Height::fixed(0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let mut clamp = rides;
    (clamp[0].min.x, clamp[0].max.x) = (900.0, 901.0);
    let said = |m: &Machine, fixed: &[FixtureBox]| {
        machine::set(&world, "m.mch", Some(m));
        crate::fixture_struck::op_hits(&world, &op, &path, &rides, fixed, &[]).map(|w| crate::fixture_struck::warned_moves(&w))
    };
    assert_eq!(said(&endless_b_table(), &clamp), Ok(vec![1]), "the table holds B 0");
    let why = said(&a_table_with(None), &clamp).expect_err("a lone table");
    assert!(why.contains("a fixture that stands still is not judged") && why.contains("no turn about its line"), "{why}");
    assert!(said(&a_table_with(None), &[]).is_ok(), "nothing stands still");
}

/// An A table under a B head goes to B 0 at the pole, whatever B the path states.
#[test]
fn a_chain_with_a_outside_is_read_at_b_zero() {
    let m = a_table_with(Some("b_head"));
    for (kind, b) in KINDS.into_iter().flat_map(|k| [-150.0, -40.0, 60.0, 170.0].map(|b| (k, b))) {
        assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b]]), false), vec![1], "{kind:?} B{b}");
    }
}

/// An A table under a B head, with the `rollover` of its A as given.
fn a_table_b_head(rollover: Option<bool>) -> Machine {
    let mut m = a_table_with(Some("b_head"));
    m.axes.iter_mut().find(|a| a.rotary && a.name == "A").expect("the A").rollover = rollover;
    m
}

/// A 1 mm box where the tip of [`swing`] stands when the A table is at 180 (about X, the pivot at the origin).
fn at_a180() -> FixtureBox {
    let tip = swing(MoveKind::Rapid, &[[0.0, 0.0]]).moves[0].to;
    let at = |d: f64| Point3::new(tip.x + d, d - tip.y, d - tip.z);
    FixtureBox { min: at(-0.5), max: at(0.5) }
}

/// The last move of `path`, and a clamp for it, 100 mm along X: away from the steel at the first tip.
fn turned_aside(mut path: Toolpath, mut clamp: FixtureBox) -> (Toolpath, FixtureBox) {
    let [.., before, last] = &mut path.moves[..] else { panic!("two moves") };
    for p in [&mut before.to, &mut last.from, &mut last.to, &mut clamp.min, &mut clamp.max] {
        p.x += 100.0;
    }
    (path, clamp)
}

/// One job that needs the two laws. The swing to the pole strikes the steel that rides the part at the
/// posted B 0 only (#9840). The turn from A 120 to A -120 goes through A 0 as posted, and a control that
/// wraps the table goes through A 180, where a clamp stands still (#9841). That turn is 100 mm beside the steel
/// on the part: at the tip of the swing, the posted turn through A 45 strikes this steel too (#9846).
#[test]
fn the_posted_b_and_the_other_way_round_are_both_judged() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    for kind in KINDS {
        let at_one_tip = swing(kind, &[[0.0, 0.0], [90.0, 60.0], [120.0, 0.0], [-120.0, 0.0]]);
        let one_way = a_table_b_head(Some(false));
        assert_eq!(struck_on(&one_way, &at_one_tip, (&rides, &[]), 3.0), (vec![1, 3], vec![]), "{kind:?}: through A 45");
        let (path, clamp) = turned_aside(at_one_tip, at_a180());
        let clamp = [clamp];
        for rollover in [Some(true), None] {
            let m = a_table_b_head(rollover);
            assert_eq!(struck_on(&m, &path, (&rides, &clamp), 3.0), (vec![1, 3], vec![3]), "{kind:?} {rollover:?}");
            assert_eq!(struck_on(&m, &path, (&rides, &[]), 3.0), (vec![1], vec![]), "{kind:?} {rollover:?}: no clamp");
            assert_eq!(struck_on(&m, &path, (&[], &clamp), 3.0), (vec![3], vec![3]), "{kind:?} {rollover:?}: the clamp alone");
        }
        assert_eq!(struck_on(&a_table_b_head(Some(false)), &path, (&rides, &clamp), 3.0), (vec![1], vec![]), "{kind:?}: one way");
    }
}

/// One move has the two strikes: at the posted B on the steel that rides the part, and on the other way
/// round on the clamp. The posted program strikes, so the move is not one of the other way only.
#[test]
fn a_strike_at_the_posted_b_is_not_called_one_of_the_other_way() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let clamp = [at_a180()];
    for kind in KINDS {
        let path = swing(kind, &[[-90.0, 0.0], [90.0, 60.0]]);
        let m = a_table_b_head(None);
        assert_eq!(struck_on(&m, &path, (&[], &clamp), 3.0), (vec![1], vec![1]), "{kind:?}: the clamp alone");
        assert_eq!(struck_on(&m, &path, (&rides, &[]), 3.0), (vec![1], vec![]), "{kind:?}: the steel on the part alone");
        assert_eq!(struck_on(&m, &path, (&rides, &clamp), 3.0), (vec![1], vec![]), "{kind:?}: the two");
    }
}

/// The same moves on a lone A table and on an A table under a B head. The first turns about X, in pieces that
/// each report their own move (#9863). The second goes to B 0, and can wrap (#9841). No machine has the two
/// laws: a table with no head beside it is not read on the other way round.
#[test]
fn a_lone_table_and_a_table_that_can_wrap_each_keep_their_law() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    for (kind, rollover) in KINDS.into_iter().flat_map(|k| [Some(true), None].map(|r| (k, r))) {
        let path = swing(kind, &[[0.0, 0.0], [0.0, 0.0], [90.0, 60.0], [120.0, 0.0], [-120.0, 0.0]]);
        let (path, clamp) = turned_aside(path, at_a180());
        let clamp = [clamp];
        let mut lone = a_table_with(None);
        lone.axes.iter_mut().find(|a| a.rotary).expect("the A").rollover = rollover;
        assert!(crate::swing_pieces::about_x(&lone, &path).is_some(), "the turns of a lone table");
        assert_eq!(struck_on(&lone, &path, (&rides, &[]), 3.0), (vec![2], vec![]), "{kind:?} {rollover:?}: a lone table");
        let pair = a_table_b_head(rollover);
        assert!(crate::swing_pieces::about_x(&pair, &path).is_none(), "the pair turns by its joints");
        assert_eq!(struck_on(&pair, &path, (&rides, &clamp), 3.0), (vec![2, 4], vec![4]), "{kind:?} {rollover:?}: a table and a head");
    }
}

/// The travel of A leaves only A -90 B 180 (the pre-check of #9845): the tool goes round by +X. A cube on the
/// shank there is struck, and the stated way and the one at B 0 pass it 15 mm beside.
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

/// The table stands at the seam and turns on through the pole (finding 5086764275): from B 180 to B 60.
#[test]
fn a_turn_on_from_the_seam_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 180.0], [90.0, 70.0], [35.0, 60.0]]);
        // Half way out of the pole the joints are A 62.5 B 120; the letters are at B 65. (The letters of move 1
        // pass near that box too: the stated way counts as before.)
        let hits = struck_by(&m, &path, on_the_tool(15.0, 62.5, 120.0), false, 3.0);
        assert!(hits.contains(&2), "{kind:?}: {hits:?}");
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 62.5, 0.0), false, 3.0), Vec::<usize>::new(), "{kind:?}: off the way");
    }
}

/// The upright to a lean with an A and a B on a chain with A outside, no pole in it (row 4 of #9954).
#[test]
fn a_chain_with_a_outside_is_read_in_its_joints_with_no_pole() {
    let m = a_table_with(Some("b_head"));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [30.0, -150.0]]);
        let half = at_joints(&m, &path, 1, 0.5);
        let steel = around(along(path.moves[1].to, half, 15.0), 0.5);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{kind:?}");
        let mirror = around(along(path.moves[1].to, [half[0], -half[1], half[2]], 15.0), 0.5);
        assert_eq!(struck_by(&m, &path, mirror, false, 3.0), Vec::<usize>::new(), "{kind:?}: the mirror image");
    }
}

fn along(tip: Point3, axis: [f64; 3], up: f64) -> Point3 {
    Point3::new(tip.x + up * axis[0], tip.y + up * axis[1], tip.z + up * axis[2])
}

fn around(c: Point3, half: f64) -> FixtureBox {
    FixtureBox { min: Point3::new(c.x - half, c.y - half, c.z - half), max: Point3::new(c.x + half, c.y + half, c.z + half) }
}

/// The tool axis at share `s` of move `at`, by the joints that the post writes for `path`.
fn at_joints(m: &Machine, path: &Toolpath, at: usize, s: f64) -> [f64; 3] {
    let mut track = crate::machine::tilt_chain::JointTrack::new(m);
    let solved = |mv: &Move| track.step(mv).or_else(|| track.step_upright(mv)).expect("posed").expect("solved").joints;
    let j: Vec<[f64; 3]> = path.moves.iter().map(solved).collect();
    track.axis_at([0, 1].map(|k| j[at - 1][k] + (j[at][k] - j[at - 1][k]) * s))
}

/// Random turns against the exact cylinder of the shank, on each kind of chain: a small box inside the tool at a
/// random share of a move is struck (#9954).
#[test]
fn no_random_strike_on_the_way_of_the_joints_is_missed() {
    let chain = a_table_with(Some("b_head"));
    let turned = |lo, hi| crate::pole_swing::tests::with_travel(chain.clone(), "A", (lo, hi));
    let limited = crate::pole_swing::tests::with_travel(endless_b_table(), "B", (-360.0, 360.0));
    let machines = [
        ("endless B table", endless_b_table()),
        ("limited B table", limited),
        ("A outside", chain.clone()),
        ("A -120 to 30", turned(-120.0, 30.0)),
        ("A -30 to 120", turned(-30.0, 120.0)),
    ];
    let mut seed = 9954_u64;
    let mut random = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(1_u32 << 31)
    };
    for (name, m) in &machines {
        for case in 0..160_usize {
            let mut pose = || match (random() * 6.0) as u32 {
                0 => [90.0, random() * 360.0 - 180.0],
                1 => [-90.0, random() * 360.0 - 180.0],
                2 => [random() * 60.0, 180.0],
                3 => [0.0, 0.0],
                _ => [random() * 170.0 - 85.0, random() * 360.0 - 180.0],
            };
            let poses = [pose(), pose(), pose()];
            let path = swing(KINDS[case % 2], &poses);
            let (at, s) = (1 + case / 2 % 2, random());
            let axis = at_joints(m, &path, at, s);
            // Beside the axis, inside the radius of 3 mm: the box has a half diagonal of 0.35 mm.
            let across = [axis[1], -axis[0]];
            let long = across[0].hypot(across[1]).max(1e-9);
            let (up, out) = (4.0 + 13.0 * random(), 5.0 * random() - 2.5);
            let c = along(path.moves[at].to, axis, up);
            let steel = around(Point3::new(c.x + out * across[0] / long, c.y + out * across[1] / long, c.z), 0.2);
            let hits = struck_by(m, &path, steel, false, 3.0);
            assert!(hits.contains(&at), "{name}, case {case}: {poses:?}, move {at} at {s}, {up} up, {out} out: {hits:?}");
        }
    }
}

/// Steel that stands still is not read in the frame of the part where the table turns: a half turn of the table
/// takes the tool past this clamp there, and on the machine the tool stays clear of it.
#[test]
fn a_clamp_that_stands_still_is_read_at_the_table_and_not_in_the_part() {
    let m = endless_b_table();
    let path = swing(MoveKind::Rapid, &[[20.0, 0.0], [20.0, 180.0]]);
    for up in [12.0, 15.0, 18.0] {
        let steel = on_the_tool(up, 20.0, -30.0);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{up}: it rides the part");
        assert_eq!(struck_by(&m, &path, steel, true, 3.0), Vec::<usize>::new(), "{up}: it stands still");
    }
}

/// Haas and Tormach write A alone and count on through 180 (#9876): steel over the upright is on the way of the
/// solver from A 178 to A -178, and not on theirs. Steel at A 90 is on their way, where the letters turn B.
#[test]
fn a_post_that_writes_a_alone_is_read_on_its_own_way() {
    let m = crate::pole_swing::tests::with_travel(a_table_with(Some("b_head")), "B", (-120.0, 120.0));
    let still = (false, 3.0);
    for kind in KINDS {
        let over = swing(kind, &[[2.0, 180.0], [-2.0, 180.0]]);
        let steel = on_the_tool(15.0, 0.0, 0.0);
        assert_eq!(struck_as(&m, &over, steel, still, true), vec![1], "{kind:?}: the joints turn back");
        assert_eq!(struck_as(&m, &over, steel, still, false), Vec::<usize>::new(), "{kind:?}: A counts on");
        let past = swing(kind, &[[70.0, 0.0], [110.0, 0.0]]);
        assert_eq!(struck_as(&m, &past, on_the_tool(15.0, 90.0, 0.0), still, false), vec![1], "{kind:?}: through A 90");
    }
}

/// The fixture clause of the gate, with the mounted post and with a script that is given at the post. The refusal
/// names the fixture.
#[test]
fn the_fixture_clause_reads_the_script_that_writes_the_program() {
    use crate::commands::{GenerateOperation, ImportModel, SelectPost, TagFixture};
    let (world, mut h, _) = seam_world();
    let steel = on_the_tool(15.0, 0.0, 0.0);
    h.execute(&world, ImportModel::from_mesh("jaw", crate::geometry::cube(steel.min, steel.max)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    let m = crate::pole_swing::tests::with_travel(a_table_with(Some("b_head")), "B", (-120.0, 120.0));
    machine::set(&world, "m.mch", Some(&m));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let path = swing(MoveKind::Feed, &[[2.0, 180.0], [-2.0, 180.0]]);
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    let struck = |gate: crate::posting::GateReport| {
        let kinds = gate.kind_names();
        gate.problems.iter().zip(kinds).filter(|(_, k)| *k == Some("fixture")).map(|(p, _)| p.clone()).collect::<Vec<_>>()
    };
    let given = |name: &str| {
        let voice = crate::post::dialect::script_voice(crate::posting::builtin_post_text(name).expect("built in")).expect("loads");
        struck(crate::posting::verification_report_by(&world, &|_| voice))
    };
    for (post, holds) in [("Haas", false), ("Tormach PathPilot", false), ("Fanuc", true)] {
        h.execute(&world, SelectPost::new(&world, crate::schema::PostRef::Named(post.into())).expect("post"));
        let says = struck(crate::posting::verification_report(&world));
        assert_eq!(says.len(), usize::from(holds), "{post}: {says:?}");
        assert!(says.iter().all(|p| p.contains("(jaw")), "{post}: {says:?}");
        assert_eq!(given("Haas"), Vec::<String>::new(), "Haas is given, {post} is mounted");
        assert!(matches!(&given("Fanuc")[..], [one] if one.contains("(jaw")), "Fanuc is given, {post} is mounted: {:?}", given("Fanuc"));
    }
}

/// The clearance report measures the stated way only, so it does not pass a turn that the machine makes on its own way.
/// A strike on the stated way is still named. The reason follows the mounted post.
#[test]
fn the_clearance_report_says_that_a_way_of_the_machine_is_not_checked() {
    use crate::commands::{GenerateOperation, ImportModel, SelectPost, TagFixture};
    let (world, mut h, _) = seam_world();
    let far = on_the_tool(400.0, 90.0, 0.0);
    h.execute(&world, ImportModel::from_mesh("jaw", crate::geometry::cube(far.min, far.max)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut why = |to: [f64; 2]| {
        machine::set(&world, "m.mch", Some(&endless_b_table()));
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        e.entity_view(&world).set(crate::schema::Toolpath::new(swing(MoveKind::Feed, &[[0.0, 0.0], to]), Vec::new()));
        let report = crate::fixture_clearance::for_setup(&world, None);
        let op = report.operations.iter().find(|o| o.key == "OP").expect("the row of the operation");
        assert!(!op.entries.is_empty(), "the distances of the stated way stay: {op:?}");
        (op.not_checked_reason.clone().unwrap_or_default(), report.status)
    };
    let (said, status) = why([90.0, 90.0]);
    assert_ne!(status, crate::fixture_clearance::ClearanceStatus::Pass);
    assert!(said.starts_with("OP: ") && said.contains("on its own way is not computed"), "{said}");
    let (said, _) = why([45.0, 0.0]);
    assert!(!said.contains("on its own way") && !said.contains("not current"), "the table turns as stated: {said}");
    // Off the YZ plane a post that writes A alone refuses the poses by name, so there is no way of its own.
    machine::set(&world, "m.mch", Some(&endless_b_table()));
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let across = swing(MoveKind::Feed, &[[20.0, 170.0], [20.0, -170.0]]);
    for (post, own) in [("Haas", false), ("Fanuc", true)] {
        h.execute(&world, SelectPost::new(&world, crate::schema::PostRef::Named(post.into())).expect("post"));
        let said = crate::fixture_clearance::own_way_not_checked(&world, &op, &across, "OP");
        assert_eq!(said.is_some(), own, "{post}: {said:?}");
    }
}
