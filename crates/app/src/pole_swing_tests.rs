//! The way of a swing to the pole, by the machine (#9840, #9846).
//! Provenance: the machines of the tests of #9778 and #8085; the two joint solutions of a pole
//! from J. J. Craig, "Introduction to Robotics", ch. 4.

use super::*;
use crate::cl::{ArcMove, angles_to_axis};
use crate::fixture::a_turn_tests::machine as a_table_with;
use crate::fixture_table_head::tests::endless_b_table;
use crate::geometry::Point3;

/// A rapid on the spot for each pose [A, B]. A 0 B 0 is the upright as stated.
fn rapids(poses: &[[f64; 2]]) -> Toolpath {
    let p = Point3::new(1.0, 2.0, 3.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(MoveKind::Rapid, p, p, None) }).collect())
}

/// `m` with the travel of its rotary `name`.
pub(crate) fn with_travel(mut m: Machine, name: &str, travel: (f64, f64)) -> Machine {
    m.axes.iter_mut().find(|a| a.rotary && a.name == name).expect("the rotary").travel = Some(travel);
    m
}

/// The tool axis half way through each swing that has a way of its own, with its move.
fn half_way(m: &Machine, poses: &[[f64; 2]]) -> Vec<(usize, [f64; 3])> {
    let Some(swings) = of(m, &rapids(poses)) else { return Vec::new() };
    let mut out = Vec::new();
    for at in 0..poses.len() {
        let axes: Vec<[f64; 3]> =
            swings.posted.path.moves.iter().enumerate().filter(|(i, _)| swings.posted.source(*i) == Some(at)).map(|(_, mv)| mv.axis.expect("posed")).collect();
        if !axes.is_empty() {
            assert_eq!(axes.len() % 2, 0, "the half is the end of a piece");
            out.push((at, axes[axes.len() / 2 - 1]));
        }
    }
    out
}

fn near(got: [f64; 3], want: [f64; 3]) -> bool {
    (0..3).all(|k| (got[k] - want[k]).abs() < 1e-6)
}

#[test]
fn a_table_that_turns_without_end_holds_its_b_on_the_way() {
    let m = endless_b_table();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    for b in [-170.0, -90.0, 45.0, 100.0] {
        let way = half_way(&m, &[[0.0, 0.0], [90.0, b]]);
        assert!(matches!(way[..], [(1, axis)] if near(axis, [0.0, -s, s])), "B{b}: {way:?}");
    }
    // From a lean at B 30, B stays at 30 to the one pole and on to the other.
    let way = half_way(&m, &[[60.0, 30.0], [-90.0, 70.0], [90.0, 100.0]]);
    assert_eq!(way.iter().map(|w| w.0).collect::<Vec<_>>(), vec![1, 2]);
    assert!(way.iter().all(|(_, axis)| (axis_to_angles(*axis)[1] - 30.0).abs() < 1e-6), "{way:?}");
}

/// An A table under a B head: A 90 B 0 and A -90 B 180 hold one tool axis. The travel of A decides.
#[test]
fn a_chain_with_a_outside_turns_to_the_solution_inside_its_travel() {
    let open = a_table_with(Some("b_head"));
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let way = half_way(&open, &[[0.0, 0.0], [90.0, 60.0]]);
    assert!(matches!(way[..], [(1, axis)] if near(axis, [0.0, -s, s])), "to A 90 B 0: {way:?}");
    // The two signs of the word: one travel has A 90 inside, the other one has A -90.
    let ways: Vec<_> = [(-120.0, 30.0), (-30.0, 120.0)].map(|t| half_way(&with_travel(open.clone(), "A", t), &[[0.0, 0.0], [90.0, 0.0]])).into_iter().collect();
    let flipped: Vec<_> = ways.iter().filter(|w| !w.is_empty()).collect();
    assert_eq!(flipped.len(), 1, "the way to A 90 B 0 is the stated one: {ways:?}");
    assert!(near(flipped[0][0].1, [1.0, 0.0, 0.0]), "A -45 B 90 half way: {ways:?}");
}

/// B 180 and B -180 are one pose: the table takes the near one, with a pole in the path and without one.
#[test]
fn a_turn_across_b_180_goes_the_way_of_the_table() {
    let m = endless_b_table();
    let at = |a: f64, b: f64| angles_to_axis([a, b, 0.0]).expect("an axis");
    for (poses, half) in [
        ([[20.0, 180.0], [90.0, -180.0]], at(55.0, 180.0)),
        ([[20.0, 170.0], [20.0, -170.0]], at(20.0, 180.0)),
        ([[20.0, 0.0], [20.0, 180.0]], at(20.0, -90.0)),
    ] {
        let way = half_way(&m, &poses);
        assert!(matches!(way[..], [(1, axis)] if near(axis, half)), "{poses:?}: {way:?}");
    }
    // One and a half turns on, the table at B 540 comes from B 170: the letters say the same.
    let round = [[20.0, 90.0], [20.0, 170.0], [20.0, -90.0], [20.0, 0.0], [20.0, 90.0], [20.0, 170.0], [20.0, 180.0]];
    assert!(half_way(&m, &round).iter().all(|w| w.0 == 2), "only the turn from B 170 to B -90: {:?}", half_way(&m, &round));
}

/// A lone A table has no B: its turns are those of `swing_pieces` (#9863).
#[test]
fn a_lone_a_table_turns_about_x() {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let way = half_way(&a_table_with(None), &[[0.0, 0.0], [90.0, 45.0]]);
    assert!(matches!(way[..], [(1, axis)] if near(axis, [0.0, -s, s])), "{way:?}");
}

#[test]
fn a_swing_that_the_machine_makes_as_stated_has_no_second_way() {
    let endless = endless_b_table();
    assert_eq!(half_way(&endless, &[[90.0, 45.0]]), vec![], "the first pose is no swing");
    assert_eq!(half_way(&endless, &[[0.0, 0.0], [60.0, 45.0]]), vec![], "no pole");
    assert_eq!(half_way(&endless, &[[0.0, 0.0], [90.0, 0.0]]), vec![], "B 0 as stated");
    let limited = with_travel(endless, "B", (-360.0, 360.0));
    for (what, m) in [("a B on an A", a_table_with(Some("b_on_a"))), ("a B with a travel", limited)] {
        assert_eq!(half_way(&m, &[[0.0, 0.0], [90.0, 45.0]]), vec![], "{what}");
    }
}

/// The pieces of a move join, keep its kind and feed, follow its arc, and none turns more than a degree.
#[test]
fn the_pieces_of_a_move_join_from_end_to_end() {
    let (p, q) = (Point3::new(10.0, 0.0, 0.0), Point3::new(-10.0, 0.0, 0.0));
    let up = Move { axis: Some(UP), ..Move::new(MoveKind::Rapid, p, p, None) };
    let arc = ArcMove::xy(crate::geo2d::Point2::new(0.0, 0.0), true);
    for arc in [None, Some(arc)] {
        let lean = Move { axis: angles_to_axis([90.0, 45.0, 0.0]), arc, ..Move::new(MoveKind::Feed, p, q, Some(200.0)) };
        let swings = of(&endless_b_table(), &Toolpath::new(vec![up, lean])).expect("a way of its own");
        let (start, pieces) = swings.posted.path.moves.split_first().expect("moves");
        assert_eq!((swings.posted.source(0), start.to), (None, p));
        assert!(pieces.len() >= 90 && pieces.iter().all(|m| m.kind == MoveKind::Feed && m.feed == Some(200.0) && m.arc.is_none()));
        assert!(pieces.windows(2).all(|w| w[0].to == w[1].from) && pieces[0].from == p, "joined");
        let last = pieces.last().expect("a last one");
        assert!((last.to.x - q.x).abs() < 1e-9 && near(last.axis.expect("posed"), [0.0, -1.0, 0.0]), "{last:?}");
        for w in swings.posted.path.moves.windows(2) {
            let (a, b) = (w[0].axis.expect("posed"), w[1].axis.expect("posed"));
            let dot: f64 = (0..3).map(|k| a[k] * b[k]).sum();
            assert!(dot.clamp(-1.0, 1.0).acos().to_degrees() <= 1.0 + 1e-6);
        }
        let off = pieces.iter().map(|m| m.to.x.hypot(m.to.y)).fold(f64::INFINITY, f64::min);
        assert_eq!(off > 9.9, arc.is_some(), "{off}");
    }
}
