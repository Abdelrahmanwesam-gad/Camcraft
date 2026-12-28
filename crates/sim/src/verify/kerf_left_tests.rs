//! Our own synthetic fixtures for [`super`]: what earlier cuts left of one column of a block that stands to Z40.

use super::*;
use crate::cl::MoveKind;
use crate::tools::ToolGeom;
use crate::verify::VerifyContext;

/// A cutter of radius 5 with 10 mm of flute.
const TOOL: ToolGeom = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 35.0, holder_radius: 20.0, holder_len: 40.0 };

fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(500.0))
}

/// Whether the column at X0 Y0 stands over `limit` after `moves`.
fn stands(moves: &[Move], limit: f64) -> bool {
    let cx = VerifyContext { stock_top_z: 40.0, gouge_tol: 0.01, z_tol: 0.05, tool: &TOOL, ..Default::default() };
    let path = Toolpath { moves: moves.to_vec(), ..Toolpath::default() };
    let rest = Rest::new(&path, &cx, 0.01, &[]);
    Left { rest: &rest, path: &path, at: moves.len(), tol: 0.01 }.stands(Point2::new(0.0, 0.0), 40.0, limit)
}

fn level(z: f64) -> Move {
    feed((-20.0, 0.0, z), (20.0, 0.0, z))
}

#[test]
fn a_pass_takes_the_column_only_up_to_its_flutes() {
    assert!(stands(&[level(15.0)], 25.0), "Z25 to Z40 stands");
    assert!(stands(&[level(15.0)], 20.0), "and so does something over Z20");
    assert!(!stands(&[level(30.0)], 30.0), "the flutes reach the top");
    assert!(!stands(&[level(15.0)], 40.0), "nothing stands over the top");
}

#[test]
fn the_order_of_the_passes_does_not_matter_and_a_gap_between_them_stands() {
    for z in [[30.0, 20.0], [20.0, 30.0]] {
        assert!(!stands(&z.map(level), 20.0), "{z:?}");
    }
    assert!(stands(&[level(30.0), level(15.0)], 25.0), "Z25 to Z30 stands");
    assert!(!stands(&[level(30.0), level(15.0)], 30.0));
}

#[test]
fn a_move_down_cuts_from_its_high_end_and_only_in_reach() {
    assert!(!stands(&[feed((0.0, 0.0, 41.0), (0.0, 0.0, 5.0))], 5.0), "a plunge from over the block");
    assert!(stands(&[feed((0.0, 0.0, 25.0), (0.0, 0.0, 5.0))], 5.0), "one that starts 15 under the top");
    assert!(stands(&[feed((9.0, 0.0, 41.0), (9.0, 0.0, 5.0))], 5.0), "one that is out of reach");
    // A ramp down 20 in 20: the tip comes within the radius 15 along it, at Z26.
    assert!(stands(&[feed((-20.0, 0.0, 41.0), (0.0, 0.0, 21.0))], 21.0), "Z36 to Z40 stands");
    assert!(!stands(&[feed((-5.0, 0.0, 41.0), (0.0, 0.0, 21.0))], 21.0), "in reach from its start");
    // A ramp through the column, Z38 to Z20: the tip comes within the radius at Z31.25, so its flutes reach over the top.
    let through = [feed((-20.0, 0.0, 38.0), (20.0, 0.0, 20.0))];
    assert!(!stands(&through, 38.0), "nothing stands over its high end");
    assert!(stands(&through, 37.0), "it proves nothing under that");
}

#[test]
fn an_arc_down_counts_only_the_stay_at_its_deep_end() {
    // Almost a full turn of radius 20 from the column's place, down 30: in reach at both ends, with the rest of the turn away.
    let (x, y) = (20.0 - 20.0 * 0.05_f64.cos(), 20.0 * 0.05_f64.sin());
    let turn = |z0: f64, z1: f64| feed((0.0, 0.0, z0), (x, y, z1)).with_arc(Point2::new(20.0, 0.0), true);
    assert!(stands(&[turn(35.0, 5.0)], 16.0), "the second stay is at the deep end: its flutes end near Z17");
    assert!(!stands(&[turn(40.0, 38.0)], 38.0), "a flat turn");
    assert!(stands(&[turn(5.0, 35.0)], 16.0), "the same turn going up");
}
