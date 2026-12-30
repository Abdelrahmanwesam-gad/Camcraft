//! #9421: a cut of a leaning tool gives credit only for what it surely took.
//! Provenance: our own synthetic tools.

use super::*;
use crate::verify::ToolGeom;

/// The tool leans by 40 degrees to +Y, with its tip at the origin.
const LEAN: f64 = 40.0;

/// Whether a cut that the real tool can stray from by `stray` took the point `side` beside the axis and `up` along it.
/// The allowance is 0.01.
fn took(corner_r: f64, (side, up): (f64, f64), stray: f64) -> bool {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 3.0, holder_len: 30.0 };
    let cutter = Cutter { corner_r, ..Cutter::flat(&tool) };
    let (s, c) = LEAN.to_radians().sin_cos();
    let mut cuts = PosedCuts { atoms: cutter.atoms().into_iter().filter(|a| a.z1 <= 10.0 + 1e-9).collect(), sweeps: Vec::new(), last: 0, reads: 0, pts: Vec::new() };
    cuts.push((Point3::ZERO, Point3::ZERO), [0.0, s, c], (0.01, stray), &cutter);
    cuts.took(&[Point3::new(side, up * s, up * c)])
}

/// A tool that strays by 0.1 can miss what is nearer than that to its skin: at the end of the cutting part, at the side, and at the tip.
#[test]
fn the_skin_of_a_turning_cut_gives_no_credit() {
    for (what, near, deep) in [("the top", (0.0, 9.95), (0.0, 9.85)), ("the side", (2.95, 5.0), (2.85, 5.0)), ("the tip", (0.0, 0.05), (0.0, 0.25))] {
        assert!(took(0.0, near, 0.0), "{what}: no stray");
        assert!(!took(0.0, near, 0.1), "{what}: near the skin");
        assert!(took(0.0, deep, 0.1), "{what}: deeper");
    }
}

/// Near the pole of a ball the depth to the side is far more than the true depth: 0.03 and 0.01 here.
#[test]
fn the_depth_to_the_side_of_a_ball_is_no_credit_for_its_stray() {
    assert!(took(3.0, (0.98, 0.175), 0.0), "no stray");
    assert!(!took(3.0, (0.98, 0.175), 0.01), "the true depth is under the stray and the allowance");
    assert!(took(3.0, (0.98, 0.25), 0.01), "deeper");
}
