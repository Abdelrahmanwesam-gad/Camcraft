//! #9408, review: the work on one side of `Body::side_reach` has a limit. The pins count
//! the steps of the work, not the time. That the side holds the metal has its pins in
//! `tests/stock_carry/side_reach.rs`.
//! Provenance: plain geometry of round passes; no vendor material consulted.

use super::super::{Body, CarriedStock, CarryTurn, Dexel, SimOp};
use super::WORK;
use crate::cl::{ArcMove, ArcPlane, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// `(x, y, z) -> (x, z, -y)`: the old top is the side at +Y.
const X_M90: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
const FLOOR: f64 = 8.0;

/// A block of 24 mm that round passes with a cutter of 12 mm cut to [`FLOOR`], on its edge:
/// half circles of 3 mm radius, `pitch` apart in rows of 4 mm, as an Adaptive makes them. Each one goes `rise` mm up or down.
fn cut_round(corner: f64, pitch: f64, rise: f64) -> Body {
    let block = Dexel::block(-12.0, -12.0, 12.0, 12.0, 9.0, 0.75).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    let half = |x: f64, y: f64, side: f64| {
        let end = |s: f64| Point3::new(x + 3.0 * s, y, FLOOR + 0.5 * rise * (1.0 + s));
        let arc = Some(ArcMove { center: Point2::new(x, y), ccw: true, plane: ArcPlane::Xy });
        Move { arc, ..Move::new(MoveKind::Feed, end(side), end(-side), Some(600.0)) }
    };
    let mut moves = Vec::new();
    for row in 0..8 {
        for i in 0..=(30.0 / pitch) as i32 {
            let (x, y) = (-15.0 + pitch * f64::from(i), -15.0 + 4.0 * f64::from(row));
            moves.extend([half(x, y, 1.0), half(x, y, -1.0)]);
        }
    }
    stock.simulate(&[SimOp { moves: &moves, radius: 6.0, ball: false, cone: None, corner: Some(corner) }]).expect("cuts");
    let turn = CarryTurn::from_matrix(X_M90, [0.0; 3]).expect("on its edge");
    stock.carry_through(&turn).expect("turned").into_body().expect("body")
}

/// The level parts of round passes cover the face: one read finds it, and the cuts show
/// that nothing stands past it. Without that, 20,000 reads were done here, each with more
/// than 10,000 steps.
#[test]
fn a_face_that_round_passes_cut_level_needs_few_reads() {
    for pitch in [4.0, 1.5] {
        let ((_, hi), (work, floors)) = cut_round(1.0, pitch, 0.0).side_reach_counted().expect("a body with its record");
        // A read beside an arc ends up to 0.004 mm past the metal.
        assert!(hi.y >= FLOOR && hi.y <= FLOOR + 0.0045, "pitch {pitch}: side {}", hi.y);
        assert!(work < 2_500_000 && floors < 100_000, "pitch {pitch}: {work} steps, {floors} floors");
    }
}

/// Round passes that also go up and down leave ridges over all of the face, and a ray beside
/// them is slow: the reads come to their limit. What is open then counts as metal up to the
/// limit of the cuts, so the side holds the ridges and does not go to the uncut stock.
#[test]
fn the_work_on_a_side_of_ridges_has_a_limit() {
    let body = cut_round(3.0, 6.0, 0.3);
    let ((_, hi), (work, _)) = body.side_reach_counted().expect("a body with its record");
    // The read that comes to the limit is still finished: 25 rays at the most.
    assert!((WORK..WORK + 40_000_000).contains(&work), "{work} steps");
    // The tool profiles on a grid of 0.25 mm, in the plane of the first setup.
    let cuts = &body.dex.history.as_ref().expect("a record").cuts;
    let left = |x: f64, y: f64| cuts.iter().map(|c| c.profile.floor(x, y)).fold(9.0, f64::min);
    let at = |i: i32| -12.0 + 0.25 * f64::from(i);
    let metal = (0..=96).flat_map(|i| (0..=96).map(move |j| left(at(i), at(j)))).fold(f64::NEG_INFINITY, f64::max);
    assert!(metal > FLOOR + 0.01 && hi.y >= metal - 1e-9 && hi.y <= metal + 0.1, "side {}, metal to {metal}", hi.y);
}
