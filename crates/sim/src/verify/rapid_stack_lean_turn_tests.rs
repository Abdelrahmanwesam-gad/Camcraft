//! Tests of law (d7) on a turn that a machine can make in B either way round (#9729);
//! our own fixtures.

use super::*;

/// A turn in place at `(0, 0, z)` from the axis `from` to the axis `to`.
fn turn_at(z: f64, from: [f64; 3], to: [f64; 3]) -> Vec<Move> {
    let at = (0.0, 0.0, z);
    vec![go(MoveKind::Rapid, at, at, Some(from)), go(MoveKind::Rapid, at, at, Some(to))]
}

/// The unit axis at `deg` in B.
fn axis_b(deg: f64) -> [f64; 3] {
    [deg.to_radians().sin(), 0.0, deg.to_radians().cos()]
}

/// #9729: B 90 to B -90 (lead 0 and lag 0 on two opposite walls) is a half turn,
/// and neither way is shorter. The rim of the holder is at `z - 25` at the two
/// ends, over the block from Z 55. Under the tip its corner comes down to
/// `z - 44.7`, over the block from Z 74.7. An axis Z of 1e-9 is rounding, on each
/// side of the horizontal.
#[test]
fn a_half_turn_in_b_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    let (right, left) = ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
    for z in [56.0, 60.0, 66.0] {
        assert_eq!(named(z, right, left), hit(1), "B90 to B-90 at Z{z}");
        assert_eq!(named(z, left, right), hit(1), "B-90 to B90 at Z{z}");
    }
    assert_eq!(named(80.0, right, left), vec![], "clear air each way");
    for e in [1e-9, -1e-9] {
        assert_eq!(named(56.0, [1.0, 0.0, e], [-1.0, 0.0, e]), hit(1), "an axis Z of {e}");
        assert_eq!(named(80.0, [1.0, 0.0, e], [-1.0, 0.0, e]), vec![], "an axis Z of {e} in clear air");
    }
    assert_eq!(named(60.0, right, axis_b(-89.0)), vec![], "179 degrees: one way only, over the block");
}

/// #9729: B 0 to B 180 goes through B 90 or through B -90. A wall that stands on
/// one side only is named, whichever side it is.
#[test]
fn a_half_turn_from_the_upright_meets_a_wall_on_each_side() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_b(0.0), [0.0, 0.0, -1.0]), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.x < 25.0), hit(1), "a wall at +X");
    assert_eq!(named(&|p| p.x > -25.0), hit(1), "a wall at -X");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// #9729: B 150 to B -60 is 210 degrees through B 0 and 150 degrees under the tip.
/// The long way passes the wall at +X, and the short way does not come near it
/// (its largest X is 27.2). Only the canonical walk can name this row.
#[test]
fn a_wall_on_the_way_through_b0_is_named_too() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_b(150.0), axis_b(-60.0)), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.x < 29.0), hit(1), "a wall on the way through B0");
    assert_eq!(named(&|_| true), vec![], "no wall");
}
