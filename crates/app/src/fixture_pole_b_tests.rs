//! A swing between the upright and A 90 is read at the B that the post writes (#9840).
//! Provenance: the numbers of the issue; the machines of the tests of #9778 and #8085.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::fixture::FixtureBox;
use crate::fixture_table_head::tests::endless_b_table;
use crate::fixture::a_turn_tests::{machine as a_table_with, seam_world};
use crate::geometry::Point3;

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
    let steel = [steel];
    let (turning, fixed) = if stands_still { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
    struck_on(m, path, (turning, fixed), holder).0
}

/// The moves of `path` that strike the steel that rides the part or the steel that stands still, and
/// those of them that only the other way round of the table has.
fn struck_on(m: &Machine, path: &Toolpath, (turning, fixed): (&[FixtureBox], &[FixtureBox]), holder: f64) -> (Vec<usize>, Vec<usize>) {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: holder, holder_len: 20.0 };
    let wh = Workholding { a_turn_short: false, turning, fixed, axis: None, chain: None };
    let (hits, other) = swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0)).expect("judged");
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

/// One job that needs the two laws. The swing to the pole strikes the steel that rides the part at the
/// posted B 0 only (#9840). The turn from A 120 to A -120 goes through A 0 as posted, past the same steel at
/// A 45 (#9934), and a control that wraps the table goes through A 180, where a clamp stands still (#9841).
#[test]
fn the_posted_b_and_the_other_way_round_are_both_judged() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let clamp = [at_a180()];
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [90.0, 60.0], [120.0, 0.0], [-120.0, 0.0]]);
        for rollover in [Some(true), None] {
            let m = a_table_b_head(rollover);
            assert_eq!(struck_on(&m, &path, (&rides, &clamp), 3.0), (vec![1, 3], vec![]), "{kind:?} {rollover:?}");
            assert_eq!(struck_on(&m, &path, (&rides, &[]), 3.0), (vec![1, 3], vec![]), "{kind:?} {rollover:?}: no clamp");
            assert_eq!(struck_on(&m, &path, (&[], &clamp), 3.0), (vec![3], vec![3]), "{kind:?} {rollover:?}: the clamp alone");
        }
        assert_eq!(struck_on(&a_table_b_head(Some(false)), &path, (&rides, &clamp), 3.0), (vec![1, 3], vec![]), "{kind:?}: one way");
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

/// An A head over a B table, with the `rollover` of its B as given.
fn a_head_b_table(rollover: Option<bool>) -> Machine {
    let mut m = endless_b_table();
    m.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B").rollover = rollover;
    m
}

/// The two machines of #9929, each with a turn from 120 to -120 of its table and the place of a jaw that
/// rides the part, on the shank of the tool at the table angle `at`. As posted the table goes through 0.
fn half_turns(rollover: Option<bool>, kind: MoveKind, at: f64) -> [(&'static str, Machine, Toolpath, FixtureBox); 2] {
    [
        ("A table", a_table_b_head(rollover), swing(kind, &[[120.0, 0.0], [-120.0, 0.0]]), on_the_tool(15.0, at, 0.0)),
        ("B table", a_head_b_table(rollover), swing(kind, &[[30.0, 120.0], [30.0, -120.0]]), on_the_tool(15.0, 30.0, at)),
    ]
}

/// #9929: a table that can wrap takes the tool round the part through 180. A jaw there that rides the
/// part is found, as one of the other way only. With `rollover: false` the verdict stays clear. A jaw off
/// the ways is clear on each machine.
#[test]
fn a_jaw_that_rides_the_part_is_judged_on_the_other_way_round() {
    for kind in KINDS {
        for rollover in [Some(true), None, Some(false)] {
            let other = if rollover == Some(false) { vec![] } else { vec![1] };
            // A feed that stands at 120 or 240 is read as a column too, and that column is on the jaw at 150 or 210.
            let places = if kind == MoveKind::Rapid { &[150.0, 180.0, 210.0][..] } else { &[180.0][..] };
            for at in places {
                for (what, m, path, jaw) in half_turns(rollover, kind, *at) {
                    assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (other.clone(), other.clone()), "{what} {kind:?} {rollover:?} at {at}");
                }
            }
            for (what, m, path, mut jaw) in half_turns(rollover, kind, 180.0) {
                // 10 mm to the side of the plane that the tool turns in, past its 3 mm.
                let side = if what == "A table" { &mut [&mut jaw.min.x, &mut jaw.max.x] } else { &mut [&mut jaw.min.y, &mut jaw.max.y] };
                side.iter_mut().for_each(|v| **v += 10.0);
                assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (vec![], vec![]), "{what} {kind:?} {rollover:?}: off the ways");
            }
        }
    }
}

/// A jaw that the posted way strikes is not called one of the other way, also where that way strikes it too.
#[test]
fn a_jaw_on_the_posted_way_is_not_called_one_of_the_other_way() {
    for (what, m, path, posted) in half_turns(None, MoveKind::Rapid, 0.0) {
        let [a, b] = half_turns(None, MoveKind::Rapid, 180.0).map(|(_, _, _, jaw)| jaw);
        let far = if what == "A table" { a } else { b };
        assert_eq!(struck_on(&m, &path, (&[posted], &[]), 3.0), (vec![1], vec![]), "{what}");
        assert_eq!(struck_on(&m, &path, (&[posted, far], &[]), 3.0), (vec![1], vec![]), "{what}: the two");
    }
}

/// The refusal of the post says that the strike is on the other way round, and names the table and the key.
#[test]
fn the_refusal_for_a_jaw_on_the_part_names_the_other_way() {
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    for (what, m, path, jaw) in half_turns(None, MoveKind::Rapid, 180.0) {
        machine::set(&world, "m.mch", Some(&m));
        let rides = [jaw];
        let hits = crate::fixture_struck::op_hits(&world, &op, &path, &rides, &[], &[]).expect("judged");
        assert_eq!(crate::fixture_struck::warned_moves(&hits), vec![1], "{what}");
        let said = crate::fixture_struck::live_messages(&world, (None, &op), &path, None, (&rides, &[]), &[], &hits).join("\n");
        assert!(said.contains(&format!("on the other way round of table {}", &what[..1])) && said.contains("rollover false"), "{said}");
    }
}

/// A turn that the gate cannot read is a refusal by name, and only where the table can wrap.
#[test]
fn a_jaw_on_the_part_is_refused_by_name_when_the_table_cannot_be_read() {
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let h = std::f64::consts::FRAC_1_SQRT_2;
    // The table is B and the head is A. A line 2.3 deg off is one that the solver of the post takes as exact.
    for (name, line) in [("B", [0.0, h, h]), ("B", [0.04, 0.9992, 0.0]), ("A", [0.9992, 0.04, 0.0])] {
        let said = |rollover: Option<bool>, to: f64| {
            let [_, (_, mut m, mut path, jaw)] = half_turns(rollover, MoveKind::Rapid, 180.0);
            path.moves[1].axis = angles_to_axis([30.0, to, 0.0]);
            m.axes.iter_mut().find(|a| a.rotary && a.name == name).expect("a rotary").axis = Some(line);
            machine::set(&world, "m.mch", Some(&m));
            crate::fixture_struck::op_hits(&world, &op, &path, &[jaw], &[], &[])
        };
        let why = said(None, -120.0).expect_err("a line off X and Y");
        assert!(why.starts_with("a fixture that rides the part is not judged") && why.contains("table B") && why.contains("rollover false"), "{why}");
        assert!(said(Some(false), -120.0).is_ok(), "{name} {line:?}: one way, as before");
        if line[2] == 0.0 {
            assert!(said(None, 60.0).is_ok(), "{name} {line:?}: a turn with one way, as before");
        }
    }
}

/// The head tilts while the table turns: halfway, at A 40 B 180, the jaw is on the shank. And from B 160
/// to B -160 the posted way is 320 deg, and the other one is 40 deg through B 180.
#[test]
fn a_jaw_is_found_in_a_turn_that_tilts_and_in_a_short_one() {
    for (poses, jaw) in [([[30.0, 120.0], [50.0, -120.0]], on_the_tool(15.0, 40.0, 180.0)), ([[30.0, 160.0], [30.0, -160.0]], on_the_tool(15.0, 30.0, 180.0))] {
        let path = swing(MoveKind::Rapid, &poses);
        for (rollover, struck) in [(None, vec![1]), (Some(false), vec![])] {
            let got = struck_on(&a_head_b_table(rollover), &path, (&[jaw], &[]), 3.0);
            assert_eq!(got, (struck.clone(), struck), "{poses:?} {rollover:?}");
        }
    }
}

/// #9934: the posted turn of an A table under a B head, from A 120 to A -120 through A 0. The letters of the
/// two ends are A 60 B 180 and A -60 B 180, and they do not go that way: they swing over +X
/// while A is positive and over -X while it is negative. That older reading still holds a jaw there, so the
/// control stands on the other side.
#[test]
fn a_jaw_on_the_posted_turn_of_an_a_table_is_found() {
    for kind in KINDS {
        let path = swing(kind, &[[120.0, 0.0], [-120.0, 0.0]]);
        for rollover in [Some(false), Some(true), None] {
            let m = a_table_b_head(rollover);
            for at in [-90.0, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0] {
                let mut jaw = on_the_tool(15.0, at, 0.0);
                assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (vec![1], vec![]), "{kind:?} {rollover:?} at A{at}");
                if at == 0.0 {
                    continue;
                }
                let side = -10.0 * f64::signum(at);
                (jaw.min.x, jaw.max.x) = (jaw.min.x + side, jaw.max.x + side);
                assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (vec![], vec![]), "{kind:?} {rollover:?} beside A{at}");
            }
        }
        let far = on_the_tool(15.0, 180.0, 0.0);
        assert_eq!(struck_on(&a_table_b_head(Some(false)), &path, (&[far], &[]), 3.0), (vec![], vec![]), "{kind:?} at A180");
    }
}

/// #9934: the table and the head turn together, from the upright to A 60 B 60. Halfway the tool is at A 30 B 30
/// of the joints, and the letters are on another way there. A table line that is a little off X is refused by
/// name, with one way round too, and a turn of the table alone is not.
#[test]
fn a_turn_of_an_a_table_and_its_head_is_read_by_the_joints() {
    let axis = |a: f64, b: f64| {
        let ((sa, ca), (sb, cb)) = (a.to_radians().sin_cos(), b.to_radians().sin_cos());
        [sb, -sa * cb, ca * cb]
    };
    let mut path = swing(MoveKind::Rapid, &[[0.0, 0.0], [60.0, 0.0]]);
    let alone = path.clone();
    path.moves[1].axis = Some(axis(60.0, 60.0));
    let [a, b, _] = axis_to_angles(axis(30.0, 30.0));
    let jaw = on_the_tool(28.0, a, b);
    let mut m = a_table_b_head(Some(false));
    assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (vec![1], vec![]));

    m.axes.iter_mut().find(|x| x.rotary && x.name == "A").expect("the A").axis = Some([0.9992, 0.04, 0.0]);
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    machine::set(&world, "m.mch", Some(&m));
    let said = |path: &Toolpath| crate::fixture_struck::op_hits(&world, &op, path, &[jaw], &[], &[]);
    let why = said(&path).expect_err("a line off X");
    assert!(why.starts_with("a fixture that rides the part is not judged") && why.contains("table rotary is not along"), "{why}");
    assert!(said(&alone).is_ok(), "the table alone, as before");
}

/// The B along each path, by the machine: held, zero, or as stated.
#[test]
fn the_pole_takes_the_b_that_the_solver_writes() {
    let b_of = |m: &Machine, poses: &[[f64; 2]]| {
        posted(m, &swing(MoveKind::Rapid, poses)).map(|p| p.moves.iter().map(|mv| axis_to_angles(mv.axis.expect("stated"))[1].round()).collect::<Vec<_>>())
    };
    let endless = endless_b_table();
    assert_eq!(b_of(&endless, &[[0.0, 0.0], [90.0, 45.0]]), Some(vec![0.0, 0.0]));
    assert_eq!(b_of(&endless, &[[60.0, 30.0], [-90.0, 70.0], [90.0, 100.0]]), Some(vec![30.0, 30.0, 30.0]), "held from the lean before");
    // The sign of a half turn is the one that the table holds.
    assert_eq!(b_of(&endless, &[[20.0, 180.0], [90.0, -180.0]]), Some(vec![180.0, 180.0]));
    assert_eq!(b_of(&endless, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]), Some(vec![0.0, 0.0, -180.0]));
    // One and a half turns on, the table at B 540 still comes from B 170: it stays B 180.
    let round = [[20.0, 90.0], [20.0, 180.0], [20.0, -90.0], [20.0, 0.0], [90.0, 0.0], [20.0, 170.0], [20.0, 180.0]];
    assert_eq!(b_of(&endless, &round), None, "one and a half turns");
    // The post writes these as stated: no second reading.
    assert_eq!(b_of(&endless, &[[90.0, 45.0]]), None, "nothing is held yet");
    assert_eq!(b_of(&endless, &[[0.0, 0.0], [60.0, 45.0]]), None, "no pole");
    let mut limited = endless_b_table();
    limited.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B").travel = Some((-360.0, 360.0));
    for (what, m) in [("a lone A", a_table_with(None)), ("a B on an A", a_table_with(Some("b_on_a"))), ("a B with a travel", limited)] {
        assert_eq!(b_of(&m, &[[0.0, 0.0], [90.0, 45.0]]), None, "{what}");
    }
}
