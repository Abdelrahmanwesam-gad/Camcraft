//! #9769 unit tests: leaning cuts keep stock standing above their tilted
//! flute volume and acquit leaning rapids only inside swept air.

use super::*;
use crate::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Mesh, Point3, cube};
use crate::tools::ToolGeom;
use crate::verify::probe::Cutter;
use crate::verify::rapid_stack_lean_sweep::READS;
use crate::verify::types::{Mode, VerifyContext, Warning};

fn block_30() -> (Mesh, Region) {
    let solid = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 30.0));
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-30.0, -30.0), corner(30.0, -30.0), corner(30.0, 30.0), corner(-30.0, 30.0)]).expect("loop");
    (solid, Region::new(vec![ring]).expect("region"))
}

fn tool_with(flute_len: f64, shank_len: f64, holder_d: f64, holder_len: f64) -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len,
        shank_radius: 3.0,
        shank_len,
        holder_radius: holder_d * 0.5,
        holder_len,
    }
}

fn lean_x(deg: f64) -> [f64; 3] {
    let r = deg.to_radians();
    [r.sin(), 0.0, r.cos()]
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), axis: [f64; 3]) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: Some(axis) }
}

/// What the law says of the holder. The flutes of the rapids here stand in raw metal
/// under the swath, and #9395 names that with a word of its own: `RapidInStock`.
fn verify_one(moves: Vec<Move>, tool: &ToolGeom, ball: bool) -> Vec<Warning> {
    let path = Toolpath::new(moves);
    let (solid, outline) = block_30();
    let cutter = Some(Cutter { corner_r: if ball { tool.radius } else { 0.0 }, ..Cutter::flat(tool) });
    let cx = VerifyContext {
        stock: Some(&outline),
        region: &outline,
        tool,
        cutter,
        mode: Mode::Boundary,
        stock_top_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w.retain(|w| !matches!(w, Warning::RapidInStock { .. }));
    w
}

#[test]
fn a_leaning_cut_leaves_standing_stock_above_the_tool() {
    let t = tool_with(10.0, 15.0, 50.0, 25.0);
    // Leaning cut along Y at X = 0, Z = 10, tilted 60 deg toward +X:
    // its 10 mm flutes stay below Z = 17.6 mm. The rapid at tip (-18, 0, 33)
    // leaning -60 deg puts its 50 mm holder rim into uncut metal around Z ~ 23.8 mm.
    let cut = go(MoveKind::Feed, (0.0, -20.0, 10.0), (0.0, 20.0, 10.0), lean_x(60.0));
    let rapid = go(MoveKind::Rapid, (-18.0, 0.0, 33.0), (-18.0, 0.0, 33.0), lean_x(-60.0));
    assert_eq!(verify_one(vec![cut, rapid], &t, false), vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }]);
}

#[test]
fn a_leaning_rapid_inside_air_swept_by_leaning_cuts_is_clear() {
    // 8 mm holder (r = 4 > cutter r = 3) at s = 22..26, 45 deg lean.
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    // Three parallel 45 deg cuts at X = -7, -5, -3, Z = 10 clear a swath
    // covering Z - X in [8.76, 21.24], leaving Z = 25..30 standing above.
    let cuts = [-7.0, -5.0, -3.0].map(|x| go(MoveKind::Feed, (x, -20.0, 10.0), (x, 20.0, 10.0), lean_x(45.0)));
    // Rapid tip at (-14, -5..5, 1) puts the 8 mm holder strictly inside Z - X in [9.34, 20.66].
    let rapid = go(MoveKind::Rapid, (-14.0, -5.0, 1.0), (-14.0, 5.0, 1.0), lean_x(45.0));
    let mut seq = cuts.to_vec();
    seq.push(rapid);
    assert_eq!(verify_one(seq, &t, false), vec![]);
    assert_eq!(verify_one(vec![rapid], &t, false), vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }]);
}

#[test]
fn a_ball_nose_leaning_cut_and_turning_cut_model_exact_flute_volume() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    // Overlapping turning cuts clear the swath around Z - X = 15, leaving Z = 25..30 standing.
    let cuts = vec![
        go(MoveKind::Feed, (-7.0, -10.0, 10.0), (-7.0, 10.0, 10.0), lean_x(45.0)),
        go(MoveKind::Feed, (-5.0, -10.0, 10.0), (-5.0, 10.0, 10.0), [0.705, -0.05, 0.707]),
        go(MoveKind::Feed, (-3.0, -10.0, 10.0), (-3.0, 10.0, 10.0), [0.705, 0.05, 0.707]),
    ];
    let rapid_in_kerf = go(MoveKind::Rapid, (-14.0, -2.0, 1.0), (-14.0, 2.0, 1.0), lean_x(45.0));
    let rapid_above_kerf = go(MoveKind::Rapid, (-14.0, 0.0, 10.0), (-14.0, 0.0, 10.0), lean_x(45.0));
    let mut clear = cuts.clone();
    clear.push(rapid_in_kerf);
    assert_eq!(verify_one(clear, &t, true), vec![]);
    let mut hit = cuts;
    hit.push(rapid_above_kerf);
    assert_eq!(verify_one(hit, &t, true), vec![Warning::ShankHit { at: 3, part: false, point: None, short_mm: 0.0 }]);
}

/// A cut clears a rapid after it, and no rapid before it.
#[test]
fn a_leaning_cut_after_the_rapid_clears_nothing() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    let cuts = [-7.0, -5.0, -3.0].map(|x| go(MoveKind::Feed, (x, -20.0, 10.0), (x, 20.0, 10.0), lean_x(45.0)));
    let rapid = go(MoveKind::Rapid, (-14.0, -5.0, 1.0), (-14.0, 5.0, 1.0), lean_x(45.0));
    let mut seq = vec![rapid];
    seq.extend(cuts);
    assert_eq!(verify_one(seq, &t, false), vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }]);
}

/// The pre-read of PR #9812: a leaning arc before a leaning rapid. Three arcs of a large
/// circle cut the swath that three lines cut above. A rapid in it is still clear, so the
/// law refuses no good program for the tolerance that an arc gives away. One 3 mm
/// higher up the tool is in metal.
#[test]
fn a_leaning_rapid_in_air_that_leaning_arcs_cut_is_clear() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    // Radius 200 about X 193, 195, 197: 0.13 mm from its line at Y 7.
    let arcs = [-7.0, -5.0, -3.0].map(|x: f64| {
        let dx = 200.0 - (200.0f64 * 200.0 - 100.0).sqrt();
        let arc = ArcMove { center: Point2::new(x + 200.0, 0.0), ccw: false, plane: ArcPlane::Xy };
        Move { arc: Some(arc), ..go(MoveKind::Feed, (x + dx, -10.0, 10.0), (x + dx, 10.0, 10.0), lean_x(45.0)) }
    });
    let with = |z: f64| {
        let mut seq = arcs.to_vec();
        seq.push(go(MoveKind::Rapid, (-14.0, -2.0, z), (-14.0, 2.0, z), lean_x(45.0)));
        verify_one(seq, &t, false)
    };
    assert_eq!(with(1.0), vec![], "in the swath");
    assert_eq!(with(4.0), vec![Warning::ShankHit { at: 3, part: false, point: None, short_mm: 0.0 }], "over it");
}

/// The pre-read of PR #9812: a corner of the lattice is read one time and not for each
/// of the four cells round it, with the same verdict.
#[test]
fn a_clear_rapid_reads_each_corner_of_its_lattice_one_time() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    let mut seq = [-7.0, -5.0, -3.0].map(|x| go(MoveKind::Feed, (x, -20.0, 10.0), (x, 20.0, 10.0), lean_x(45.0))).to_vec();
    seq.push(go(MoveKind::Rapid, (-14.0, -5.0, 1.0), (-14.0, 5.0, 1.0), lean_x(45.0)));
    READS.with(|r| r.set(0));
    assert_eq!(verify_one(seq, &t, false), vec![]);
    let reads = READS.with(std::cell::Cell::get);
    assert!(reads > 0 && reads <= 20_000, "{reads} readings");
}
