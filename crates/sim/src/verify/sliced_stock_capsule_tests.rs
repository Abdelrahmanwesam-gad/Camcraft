//! #9590: a low rapid passes the sharp corner of a leaning, turned block in
//! metal, between the stations and rim samples of law (d).
//! Provenance: our own synthetic 60 mm cube fixture; the job of the issue.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::cube;
use crate::verify::probe::Cutter;
use crate::verify::{Mode, ToolGeom, Warning, verify};

/// A 60 mm cube turned 45 degrees about X and then 45 degrees about Z.
fn leaning_turned_cube() -> Vec<Triangle> {
    let raw = cube(Point3::new(-30.0, -30.0, -30.0), Point3::new(30.0, 30.0, 30.0));
    let (sx, cx) = 45.0_f64.to_radians().sin_cos();
    let (sz, cz) = 45.0_f64.to_radians().sin_cos();
    let rot = |p: Point3| {
        let (x1, y1, z1) = (p.x, p.y * cx - p.z * sx, p.y * sx + p.z * cx);
        Point3::new(x1 * cz - y1 * sz, x1 * sz + y1 * cz, z1)
    };
    raw.facets.iter().map(|t| Triangle::new(rot(t.a), rot(t.b), rot(t.c))).collect()
}

/// The corner farthest in +Y and the top Z of `facets`.
fn corner_and_top(facets: &[Triangle]) -> (Point3, f64) {
    let pts = || facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let corner = pts().max_by(|a, b| a.y.total_cmp(&b.y)).expect("a corner");
    let top = pts().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    (corner, top)
}

/// A small sliced outline inside the block, missing the sharp corner past it.
fn inner_outline(corner: Point3) -> Region {
    let y = corner.y - 3.0;
    Region::new(vec![
        Loop::new(vec![Point2::new(-10.0, -10.0), Point2::new(10.0, -10.0), Point2::new(10.0, y), Point2::new(-10.0, y)])
            .expect("loop"),
    ])
    .expect("region")
}

fn tool_geom(dia: f64) -> ToolGeom {
    let r = dia * 0.5;
    ToolGeom { radius: r, nose_radius: 0.0, flute_len: 40.0, shank_radius: r, shank_len: 30.0, holder_radius: r, holder_len: 30.0 }
}

fn judged(moves: Vec<Move>, facets: &[Triangle], outline: &Region, top: f64, dia: f64, cutter: Option<Cutter>) -> Vec<Warning> {
    let tool = tool_geom(dia);
    let cx = VerifyContext {
        region: outline,
        stock: Some(outline),
        stock_facets: Some(facets),
        tool: &tool,
        cutter,
        mode: Mode::Area,
        stock_top_z: top,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    verify(&Toolpath { moves, ..Toolpath::default() }, &cx)
        .into_iter()
        .filter(|w| matches!(w, Warning::RapidInStock { .. }))
        .collect()
}

fn drill_cutter(dia: f64) -> Cutter {
    Cutter { tip_angle: 118.0, ..Cutter::flat(&tool_geom(dia)) }
}

#[test]
fn low_rapid_past_sharp_corner_is_held_across_tools_depths_and_stations() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);
    let z = corner.z - 20.0;
    for dia in [6.0, 20.0, 50.0] {
        let r = dia * 0.5;
        let cutter = Some(drill_cutter(dia));
        for deep in [0.05, 0.15, 0.3, 0.5, 1.5] {
            let y = corner.y + r - deep;
            for shift in [0.0, 0.37, 1.13, 2.41, 4.19, 6.73] {
                let m = Move::new(MoveKind::Rapid, Point3::new(-80.0 + shift, y, z), Point3::new(80.0 + shift, y, z), None);
                assert_eq!(
                    judged(vec![m], &block, &outline, top, dia, cutter),
                    vec![Warning::RapidInStock { at: 0 }],
                    "dia {dia}, deep {deep}, shift {shift}"
                );
            }
        }
        // 0.1 mm clear of the corner must post.
        let y_clear = corner.y + r + 0.1;
        let m_clear = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_clear, z), Point3::new(80.0, y_clear, z), None);
        assert_eq!(judged(vec![m_clear], &block, &outline, top, dia, cutter), vec![], "dia {dia}, 0.1 mm clear");
    }
}

#[test]
fn hop_over_corner_in_channel_or_under_drill_point_stays_clear() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);

    // Over the corner: at 0.5 mm past the corner in Y, the metal ends well under corner.z + 2.0.
    let y_over = corner.y + 10.0 - 0.5;
    let m_over = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_over, corner.z + 2.0), Point3::new(80.0, y_over, corner.z + 2.0), None);
    assert_eq!(judged(vec![m_over], &block, &outline, top, 20.0, None), vec![], "over the corner");

    // In a channel that an earlier cut of the same operation opened.
    let z = corner.z - 20.0;
    let y_cut = corner.y + 10.0 - 1.0;
    let cut = Move::new(MoveKind::Feed, Point3::new(-80.0, y_cut, z), Point3::new(80.0, y_cut, z), Some(500.0));
    let hop = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_cut, z), Point3::new(80.0, y_cut, z), None);
    assert_eq!(judged(vec![cut, hop], &block, &outline, top, 20.0, None), vec![], "in its own channel");

    // 20 mm drill with tip only 2 mm under the corner: its 118-degree point lifts ~6 mm at the rim, clear of the corner.
    let y_drill = corner.y + 10.0 - 0.5;
    let m_drill = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_drill, corner.z - 2.0), Point3::new(80.0, y_drill, corner.z - 2.0), None);
    assert_eq!(judged(vec![m_drill], &block, &outline, top, 20.0, Some(drill_cutter(20.0))), vec![], "20 mm drill point clears corner");
}

/// Inside the 2D sliced outline, a hair-thin chordal seam (~0.005 mm gap between
/// two parallel cuts) is acquitted by `rapids_capsule`'s slack and must not be
/// re-convicted by `SlicedStock::uncut_in_capsule`.
#[test]
fn chordal_seam_inside_outline_stays_clear_while_corner_outside_is_held() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);
    let z = -10.0;
    // Two 6 mm (r = 3.0) cuts along X at Y = -2.8125 and Y = +3.1925 leave a
    // 0.005 mm seam at Y = 0.19 (halfway between the center and ring 1 at d/8)
    // inside `outline`, acquitted by `rapids_capsule`'s `gouge_tol = 0.01` slack.
    let cut_a = Move::new(MoveKind::Feed, Point3::new(-9.0, -2.8125, z), Point3::new(9.0, -2.8125, z), Some(500.0));
    let cut_b = Move::new(MoveKind::Feed, Point3::new(-9.0, 3.1925, z), Point3::new(9.0, 3.1925, z), Some(500.0));
    // A rapid along Y = 0 inside the cleared pocket stays wholly inside `outline`.
    let rapid = Move::new(MoveKind::Rapid, Point3::new(-6.0, 0.0, z), Point3::new(6.0, 0.0, z), None);
    assert_eq!(judged(vec![cut_a, cut_b, rapid], &block, &outline, top, 6.0, None), vec![], "seam inside outline stays clear");

    // The same fixture still holds a sharp corner outside `outline`.
    let y_corner = corner.y + 3.0 - 0.05;
    let m_hit = Move::new(MoveKind::Rapid, Point3::new(-80.0 + 2.41, y_corner, corner.z - 20.0), Point3::new(80.0 + 2.41, y_corner, corner.z - 20.0), None);
    assert_eq!(
        judged(vec![m_hit], &block, &outline, top, 6.0, None),
        vec![Warning::RapidInStock { at: 0 }],
        "corner outside outline still held"
    );
}

/// A vertical rapid down (`a == b`, finite `below`) catches a sharp corner
/// sitting halfway between two rim samples of a 50 mm tool, and stays clear
/// when its Z span stops above the corner or stays below the overhang.
#[test]
fn vertical_rapid_down_catches_corner_between_rim_samples_and_clears_above_or_below() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);
    // Halfway between rim sample 12 (270 deg) and 13 (292.5 deg) of a 50 mm tool:
    // chord bulge is 0.48 mm > 0.2 mm incursion, so `samples(a)` alone misses it.
    let (s, c) = 11.25_f64.to_radians().sin_cos();
    let reach = 25.0 - 0.2;
    let (x, y) = (corner.x - reach * s, corner.y + reach * c);

    let hit = Move::new(MoveKind::Rapid, Point3::new(x, y, 100.0), Point3::new(x, y, corner.z - 20.0), None);
    assert_eq!(
        judged(vec![hit], &block, &outline, top, 50.0, None),
        vec![Warning::RapidInStock { at: 0 }],
        "vertical rapid down through corner between rim samples"
    );

    let above = Move::new(MoveKind::Rapid, Point3::new(x, y, 100.0), Point3::new(x, y, corner.z + 2.0), None);
    assert_eq!(judged(vec![above], &block, &outline, top, 50.0, None), vec![], "stops above corner");

    let under = Move::new(MoveKind::Rapid, Point3::new(x, y, corner.z - 5.0), Point3::new(x, y, corner.z - 20.0), None);
    assert_eq!(judged(vec![under], &block, &outline, top, 50.0, None), vec![], "starts below overhang");
}
