//! #9909: the tap-drill credit on synthetic M8 x 1.25 holes (ISO 724:
//! D1 6.647). Our own fixtures.

use super::*;
use crate::geometry::Point3;
use crate::stock_sim::deviate;

const TOP: f64 = 15.0;
/// The foot of a blind wall; the part goes on down to 0.
const FOOT: f64 = 5.0;
const D1: f64 = 3.3235;
const DRILL: f64 = 3.4;
/// Half of TD1 (6H at 1.25 mm pitch: 0.265).
const HALF_BAND: f64 = 0.1325;
const TOL: f64 = 0.01;

/// A round part of radius 6 with a hole that follows `profile`, (r, z)
/// pairs from the mouth down; `through` leaves it open at its last pair.
fn part(profile: &[(f64, f64)], through: bool) -> Vec<Triangle> {
    let n = 96;
    let at = |r: f64, k: usize, z: f64| {
        let t = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let (r_low, z_low) = profile[profile.len() - 1];
    let mut f = Vec::new();
    for k in 0..n {
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        let r_top = profile[0].0;
        quad(at(6.0, k, TOP), at(6.0, k + 1, TOP), at(r_top, k + 1, TOP), at(r_top, k, TOP));
        for w in profile.windows(2) {
            let ((r0, z0), (r1, z1)) = (w[0], w[1]);
            quad(at(r1, k + 1, z1), at(r1, k, z1), at(r0, k, z0), at(r0, k + 1, z0));
        }
        if through {
            quad(at(r_low, k, z_low), at(r_low, k + 1, z_low), at(6.0, k + 1, z_low), at(6.0, k, z_low));
        } else {
            f.push(Triangle::new(Point3::new(0.0, 0.0, z_low), at(r_low, k, z_low), at(r_low, k + 1, z_low)));
            f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), at(6.0, k + 1, 0.0), at(6.0, k, 0.0)));
        }
    }
    f
}

fn bore(drill: f64, tip: f64) -> TapBore {
    TapBore { x: 0.0, y: 0.0, wall: D1, drill, reach: drill - HALF_BAND, cot: 0.0, tip }
}

/// The verdict on a flat drill of radius `drill` down to `tip`: the gouge
/// cells before the credit, and the verdict after it.
fn judged(facets: &[Triangle], drill: f64, tip: f64, bores: &[TapBore]) -> (usize, Deviation) {
    let mut dex = Dexel::block(-5.0, -5.0, 5.0, 5.0, TOP, 0.02).expect("lattice");
    dex.cut_chord(Point3::new(0.0, 0.0, tip), Point3::new(0.0, 0.0, tip), drill);
    let mut dev = deviate(&dex, facets, TOL).expect("verdict");
    let before = dev.gouge_cells;
    credit_tap_bores(&mut dev, &dex, facets, bores);
    (before, dev)
}

#[test]
fn a_tap_drill_in_a_wall_at_d1_is_the_hole_the_thread_needs() {
    for (through, tip) in [(false, FOOT), (true, FOOT - 3.0)] {
        let facets = part(&[(D1, TOP), (D1, FOOT)], through);
        let (before, dev) = judged(&facets, DRILL, tip, &[bore(DRILL, tip)]);
        assert!(before > 0, "through {through}: convicted without the credit");
        assert_eq!(dev.gouge_cells, 0, "through {through}: {:?}", dev.max_gouge_at);
    }
}

#[test]
fn a_wall_that_is_drawn_wider_gets_no_credit() {
    // A Ø6.8 pilot hole and a Ø6.9 drill, in the 6H band of the thread.
    let facets = part(&[(3.4, TOP), (3.4, FOOT)], false);
    let (before, dev) = judged(&facets, 3.45, FOOT, &[bore(3.45, FOOT)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before);
    // The same where only the lower half of the hole is drawn wider.
    let facets = part(&[(D1, TOP), (D1, 10.0), (3.4, 10.0), (3.4, FOOT)], false);
    let (before, dev) = judged(&facets, 3.45, FOOT, &[bore(3.45, FOOT)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before);
}

#[test]
fn a_cut_under_the_foot_of_a_blind_wall_is_charged_from_the_foot() {
    let facets = part(&[(D1, TOP), (D1, FOOT)], false);
    let (_, dev) = judged(&facets, DRILL, FOOT - 1.0, &[bore(DRILL, FOOT - 1.0)]);
    assert!(dev.gouge_cells > 0 && (dev.max_gouge - 1.0).abs() < 1e-6, "{}", dev.max_gouge);
}

#[test]
fn a_chamfer_at_the_mouth_is_part_of_the_hole() {
    let facets = part(&[(D1 + 0.7, TOP), (D1, TOP - 0.7), (D1, FOOT)], false);
    let (before, dev) = judged(&facets, DRILL, FOOT, &[bore(DRILL, FOOT)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, 0, "{:?}", dev.max_gouge_at);
}

#[test]
fn a_bore_off_the_axis_or_insane_credits_nothing() {
    let facets = part(&[(D1, TOP), (D1, FOOT)], false);
    let good = bore(DRILL, FOOT);
    for b in [TapBore { x: 1.0, ..good }, TapBore { drill: good.reach, ..good }, TapBore { tip: f64::NAN, ..good }, TapBore { cot: -1.0, ..good }] {
        let (before, dev) = judged(&facets, DRILL, FOOT, &[b]);
        assert!(before > 0);
        assert_eq!(dev.gouge_cells, before, "{b:?}");
    }
}

#[test]
fn a_cut_past_the_drill_keeps_its_verdict() {
    let facets = part(&[(D1, TOP), (D1, FOOT)], false);
    let (_, dev) = judged(&facets, 3.6, FOOT, &[bore(DRILL, FOOT)]);
    let at = dev.max_gouge_at.expect("located");
    assert!(dev.gouge_cells > 0 && at.x.hypot(at.y) > DRILL, "{at:?}");
}
