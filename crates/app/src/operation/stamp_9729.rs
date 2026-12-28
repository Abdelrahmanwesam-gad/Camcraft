//! The scoped salt of #9729. A leaning rapid whose B values are more than
//! 180 degrees apart is now read on the short way round too (#9056 follow-up).
//! A cache saved before this fix with a pose past 90 degrees from +Z can hold
//! such a turn with a clean verdict, so it reads Stale once and cannot post.
//! Only operations that can lean past 90 degrees (`max_tilt_deg > 90.0`, or
//! `Finish3D` with `holder_tilt > 90.0`) are salted; operations with
//! `max_tilt_deg <= 90.0` (whose poses stay in `B in [-90, 90]`), rotary kinds,
//! and upright operations keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9056
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::verify::Mode;

/// Whether this op can lean past 90 degrees in its own frame, so two poses can
/// lie more than 180 degrees apart in B.
fn can_turn_over_180_in_b(params: &OpParams) -> bool {
    match params {
        OpParams::Contour5D { max_tilt_deg, .. }
        | OpParams::Parallel5D { max_tilt_deg, .. }
        | OpParams::Swarf { max_tilt_deg, .. }
        | OpParams::Flow5D { max_tilt_deg, .. }
        | OpParams::MultiAxisContour { max_tilt_deg, .. }
        | OpParams::MultiAxisRough { max_tilt_deg, .. } => *max_tilt_deg > 90.0,
        OpParams::Finish3D { holder_tilt: Some(max_tilt_deg), .. } => *max_tilt_deg > 90.0,
        _ => false,
    }
}

/// Whether this op can hold a rapid that #9729 judges.
fn applies(params: &OpParams) -> bool {
    can_turn_over_180_in_b(params) && !matches!(params.kind().info().mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(params) {
        h.write(b"leaning-rapid-short-way-turn-9729");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SHORT_WAY_TURN_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SHORT_WAY_TURN_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn only_a_kind_that_can_lean_past_90_degrees_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let ball = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN6", ball).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        let salted_with = |params: &OpParams| {
            let stamp = |before: bool| {
                SKIP_SHORT_WAY_TURN_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, "BN6", &SrcRef::Stock, params, "Op", None).expect("digest");
                SKIP_SHORT_WAY_TURN_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let with_max_tilt = |kind: OpType, tilt: f64| {
            let mut p = seed_params(kind.ordinal());
            match &mut p {
                OpParams::Contour5D { max_tilt_deg, .. }
                | OpParams::Parallel5D { max_tilt_deg, .. }
                | OpParams::Swarf { max_tilt_deg, .. }
                | OpParams::Flow5D { max_tilt_deg, .. }
                | OpParams::MultiAxisContour { max_tilt_deg, .. }
                | OpParams::MultiAxisRough { max_tilt_deg, .. } => *max_tilt_deg = tilt,
                OpParams::RotaryContour { max_tilt_deg, .. } | OpParams::RotaryParallel { max_tilt_deg, .. } => {
                    *max_tilt_deg = tilt;
                }
                _ => panic!("unexpected op kind {kind:?}"),
            }
            p
        };
        for kind in [
            OpType::MultiAxisContour,
            OpType::Contour5D,
            OpType::Parallel5D,
            OpType::Swarf,
            OpType::Flow5D,
            OpType::MultiAxisRough,
        ] {
            assert!(salted_with(&with_max_tilt(kind, 110.0)), "{kind:?} over 90 deg leans past horizontal: stale");
            assert!(!salted_with(&with_max_tilt(kind, 90.0)), "{kind:?} at 90 deg stays in [-90, 90]: kept");
            assert!(!salted_with(&with_max_tilt(kind, 60.0)), "{kind:?} at 60 deg: kept");
        }
        assert!(!salted_with(&with_max_tilt(OpType::RotaryContour, 110.0)), "rotary mode is not read: kept");
        assert!(!salted_with(&seed_params(OpType::Pocket.ordinal())), "upright pocket: kept");
    }
}
