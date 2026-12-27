//! #9392: `Body::side_reach` holds the metal of a side also where its furthest place
//! stands between two grid lines: cusps, ridges and slopes that an earlier setup cut.
//! The true place comes from the shape of the cutter.
//! Provenance: plain geometry of a row of grooves; no vendor material consulted.
//!
//! Gate map (#9392): covers camcraft_sim::stock_sim (side_reach).
//! Lane shape: all tests here run in seconds.

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, SimOp};

/// `(x, y, z) -> (x, z, -y)`: the old top is the side at +Y.
const X_M90: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
/// `(x, y, z) -> (x, -z, y)`: the old top is the side at -Y.
const X_P90: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
const CELL: f64 = 0.75;
/// Half the width of the block, and its top.
const HALF: f64 = 12.0;
const TOP: f64 = 9.0;

#[derive(Clone, Copy, Debug)]
enum Cutter {
    Flat,
    Ball,
    /// The flank rises this much on 1 mm.
    Cone(f64),
}

/// The block with a groove along Y at each of `at`, its bottom at `z`, on its edge.
fn grooved(cutter: Cutter, at: &[f64], z: f64, turn: [[f64; 3]; 3]) -> Body {
    let lines: Vec<_> = at.iter().map(|x| (Point3::new(*x, -20.0, z), Point3::new(*x, 20.0, z))).collect();
    cut_along(cutter, &lines, turn)
}

/// The block with one cut along each of `lines`, on its edge.
fn cut_along(cutter: Cutter, lines: &[(Point3, Point3)], turn: [[f64; 3]; 3]) -> Body {
    cut_each(&lines.iter().map(|(from, to)| (cutter, *from, *to)).collect::<Vec<_>>(), turn)
}

/// The same with a cutter for each cut.
fn cut_each(cuts: &[(Cutter, Point3, Point3)], turn: [[f64; 3]; 3]) -> Body {
    let block = Dexel::block(-HALF, -6.0, HALF, 6.0, TOP, CELL).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    for (cutter, from, to) in cuts {
        let moves = [Move::new(MoveKind::Feed, *from, *to, Some(600.0))];
        let cone = if let Cutter::Cone(slope) = cutter { Some(*slope) } else { None };
        let op = SimOp { moves: &moves, radius: 6.0, ball: matches!(cutter, Cutter::Ball), cone, corner: None };
        stock.simulate(&[op]).expect("groove");
    }
    let turn = CarryTurn::from_matrix(turn, [0.0; 3]).expect("on its edge");
    stock.carry_through(&turn).expect("turned").into_body().expect("body")
}

/// The highest metal that the grooves leave: between two of them, or at the edge.
fn highest(cutter: Cutter, at: &[f64], z: f64) -> f64 {
    let over = |far: f64| match cutter {
        _ if far >= 6.0 => f64::INFINITY,
        Cutter::Flat => 0.0,
        Cutter::Ball => 6.0 - (36.0 - far * far).sqrt(),
        Cutter::Cone(slope) => far * slope,
    };
    let height = |x: f64| at.iter().map(|g| z + over((x - g).abs())).fold(TOP, f64::min);
    let between = at.windows(2).map(|w| 0.5 * (w[0] + w[1])).filter(|x| x.abs() < HALF);
    between.chain([-HALF, HALF]).map(height).fold(f64::NEG_INFINITY, f64::max)
}

/// Grooves `pitch` apart over the whole block, all moved by `shift`.
fn row(pitch: f64, shift: f64) -> Vec<f64> {
    let n = (15.0 / pitch).ceil() as i32;
    (-n..=n).map(|i| shift + pitch * f64::from(i)).collect()
}

/// The side is never in the metal, and at most `past` mm out of it.
fn holds(cutter: Cutter, at: &[f64], z: f64, past: f64) {
    let real = highest(cutter, at, z);
    for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
        let (lo, hi) = grooved(cutter, at, z, turn).side_reach().expect("a body with its record");
        let side = if sign > 0.0 { hi.y } else { -lo.y };
        let what = format!("{cutter:?}, first at {}, bottom Z{z}: side {side}, metal to {real}", at[0]);
        assert!(side >= real - 1e-6, "in the metal: {what}");
        assert!(side <= real + past, "too far out: {what}");
        let other = if sign > 0.0 { lo.y } else { hi.y };
        assert!(other.abs() < 1e-5 && (lo.x + HALF).abs() < 1e-5 && (hi.x - HALF).abs() < 1e-5, "an uncut side moved: {lo:?}, {hi:?}");
    }
}

fn tops_are_held(cutter: Cutter, shifts: &[f64]) {
    for pitch in [0.75, 1.5, 2.0, 3.0] {
        for shift in shifts {
            holds(cutter, &row(pitch, *shift), 4.1 + shift, 0.006);
        }
    }
}

#[test]
fn the_tops_of_cusps_are_held() {
    tops_are_held(Cutter::Ball, &[0.0, 0.1, 0.25, 0.4, 0.55, 0.7]);
}

#[test]
fn the_tops_of_ridges_are_held() {
    tops_are_held(Cutter::Cone(1.0), &[0.1, 0.4]);
}

#[test]
fn the_tops_of_steep_ridges_are_held() {
    tops_are_held(Cutter::Cone(3.0), &[0.25, 0.55]);
}

/// The highest place is the edge of the stock: the last groove ends 2 mm inside it.
#[test]
fn a_slope_at_the_edge_of_the_stock_is_held() {
    for slope in [0.2, 1.0, 2.0] {
        for z in [4.0, 4.2, 4.45, 4.6] {
            let at: Vec<f64> = (0..12).map(|i| 10.0 - 2.0 * f64::from(i)).collect();
            holds(Cutter::Cone(slope), &at, z, 0.006);
        }
    }
}

/// The valleys end inside the last column here, and the reads at three places miss
/// each ridge that stands past it: they do not make a level face (#9408, pre-read).
#[test]
fn ridges_past_the_last_column_are_held() {
    let rows = [
        (Cutter::Cone(3.0), -13.795, 1.25, 3.91),
        (Cutter::Cone(2.0), -13.567, 2.49, 3.25),
        (Cutter::Cone(1.0), -14.0, 1.75, 3.34),
        (Cutter::Cone(3.0), -14.32, 1.58, 3.3),
        (Cutter::Ball, -13.489, 4.24, 3.01),
    ];
    for (cutter, first, pitch, z) in rows {
        let at: Vec<f64> = (0..40).map(|i| first + pitch * f64::from(i)).filter(|x| *x < 15.0).collect();
        holds(cutter, &at, z, 0.006);
    }
}

/// A rib with upright walls on a level floor, thinner than the space between two
/// reads, at places over one cell.
#[test]
fn a_thin_rib_on_a_level_floor_is_held() {
    let (floor, rib) = (5.9, 6.1);
    let along = |x: f64, z: f64| (Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
    for wide in [0.05, 0.1, 0.2] {
        for i in 0..8 {
            let middle = 0.11 + CELL * f64::from(i) / 8.0;
            let mut lines: Vec<_> = row(5.0, 0.0).into_iter().map(|x| along(x, rib)).collect();
            for side in [-1.0, 1.0] {
                lines.extend((0..4).map(|k| along(middle + side * (0.5 * wide + 6.0 + 5.0 * f64::from(k)), floor)));
            }
            for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
                let (lo, hi) = cut_along(Cutter::Flat, &lines, turn).side_reach().expect("a body with its record");
                let side = if sign > 0.0 { hi.y } else { -lo.y };
                assert!((side - rib).abs() < 0.006, "rib {wide} wide at {middle}: side {side}, metal to {rib}");
            }
        }
    }
}

/// A tooth with one upright wall and one steep flank: the flank rises over all of the
/// space between two reads, up to the wall (#9408, second pre-read).
#[test]
fn a_tooth_beside_one_upright_wall_is_held() {
    let tip = 6.03;
    let groove = |cutter: Cutter, x: f64, z: f64| (cutter, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
    let places = (0..8).map(|i| 0.013 + CELL * f64::from(i) / 8.0).chain([0.463, 0.707, 0.726, 0.744]);
    for wall in places {
        for (slope, under) in [(2.75, 0.2), (3.5, 0.2), (3.5, 0.5), (3.9, 0.2), (3.9, 0.5)] {
            let mut cuts = vec![groove(Cutter::Cone(slope), wall - 1.5, tip - 1.5 * slope)];
            cuts.extend([6.0, 11.0, 16.0].map(|far| groove(Cutter::Flat, wall + far, 1.0)));
            cuts.extend([8.0, 13.0, 18.0].map(|far| groove(Cutter::Flat, wall - far, tip - under)));
            for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
                let (lo, hi) = cut_each(&cuts, turn).side_reach().expect("a body with its record");
                let side = if sign > 0.0 { hi.y } else { -lo.y };
                assert!(side >= tip - 1e-6 && side <= tip + 0.006, "slope {slope}, {under} under, wall {wall}: side {side}, metal to {tip}");
            }
        }
    }
}

/// Grooves along X: each ray crosses the ridges. Their tips thinner than a film
/// ([`Body::FILM`]) are no metal, here as in each other read of a body.
#[test]
fn ridges_that_a_ray_crosses_are_held_to_a_film() {
    for slope in [1.0, 3.0] {
        for shift in [0.1, 0.4] {
            let (pitch, z) = (1.5, 4.1 + shift);
            let lines: Vec<_> = row(pitch, shift).into_iter().map(|y| (Point3::new(-20.0, y, z), Point3::new(20.0, y, z))).collect();
            let real = z + 0.5 * pitch * slope;
            let (_, hi) = cut_along(Cutter::Cone(slope), &lines, X_M90).side_reach().expect("a body with its record");
            let tip = 0.5 * Body::FILM * slope;
            assert!(hi.y >= real - tip - 1e-6 && hi.y <= real + 0.006, "slope {slope}, shift {shift}: side {}, metal to {real}", hi.y);
        }
    }
}

/// A level face keeps its exact place at each height.
#[test]
fn a_level_face_is_exact() {
    for i in 0..8 {
        holds(Cutter::Flat, &row(4.0, 0.3), 4.0 + 0.1 * f64::from(i), 2e-6);
    }
}

/// Without the record of its cuts, a body gives no answer.
#[test]
fn a_body_without_a_record_has_no_reach() {
    let mut lowered = Dexel::block(-4.0, -4.0, 4.0, 4.0, 2.0, 1.0).expect("block");
    lowered.lower(0, 1.0);
    assert_eq!(Body::on_floor(lowered, 0.0).side_reach(), None);
}
