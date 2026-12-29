//! The turns that a machine makes on a different way than the path states
//! (#9840, #9846). A path states a pose as an axis, and the laws turn the A and
//! B letters of that axis. The joints that the post writes can turn on a
//! different way:
//!
//! - At A 90 and A -90 each B gives the same axis. A table that turns without
//!   end keeps the B that it held. A chain with A outside goes to A 90 B 0, or
//!   to A -90 B 180 where the travel of A permits no other.
//! - At B 90 and B -90 a chain with A outside keeps the A that it held, and
//!   the travel of A can turn a lean to its other solution (A 45 B 0 is
//!   A -135 B 180).
//! - The same chain turns its joints evenly, and the letters of a lean with an A
//!   and a B do not turn evenly then. The two ways part between the ends (#9954).
//! - B 180 and B -180 are one pose. The table takes the near one.
//! - A lone A table has no B ([`crate::swing_pieces`], #9863).
//!
//! This module gives each such turn in short pieces along the joints, so that
//! a law that reads a path reads the real way.
//!
//! Provenance: RS-274 rotary letters and the singular pose of a two-rotary
//! chain (J. J. Craig, "Introduction to Robotics", ch. 2-4), through our own
//! joint solver; no vendor source consulted.

use std::collections::BTreeSet;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::machine::{Machine, tilt_chain};
use crate::swing_pieces::{self, Pieces, UP, differs};

/// The turns that the machine makes on a different way than the path states.
#[derive(Clone, Debug, Default)]
pub(crate) struct Swings {
    /// As the machine turns its joints.
    pub posted: Pieces,
    /// The same moves as the path states them, for a comparison.
    pub stated: Pieces,
}

/// The turns of `path` that machine `m` makes on a different way than the
/// letters of the path do. None when there is none. A pose that the solver
/// refuses gives no turn: the post refuses it by name.
pub(crate) fn of(m: &Machine, path: &Toolpath) -> Option<Swings> {
    let posted = swing_pieces::about_x(m, path).or_else(|| by_joints(m, path))?;
    let stated = as_stated(path, &posted);
    Some(Swings { posted, stated })
}

/// [`of`] on a machine with an A and a B, by the joint solver of the post.
fn by_joints(m: &Machine, path: &Toolpath) -> Option<Pieces> {
    if !path.moves.iter().any(|mv| mv.axis.is_some()) {
        return None;
    }
    let mut track = tilt_chain::JointTrack::new(m);
    if !track.has_pair() {
        return None;
    }
    let mut out = Pieces::default();
    // The first move starts on its own pose (`verify::midpose`).
    let mut held: Option<([f64; 3], Option<[f64; 2]>)> = None;
    for (i, mv) in path.moves.iter().enumerate() {
        let solved = track.step(mv).or_else(|| track.step_upright(mv));
        let (from_axis, from) = held.unwrap_or((UP, Some([0.0; 2])));
        let to_axis = mv.axis.unwrap_or(from_axis);
        let to = match solved {
            Some(step) => step.ok().map(|s| [s.joints[0], s.joints[1]]),
            None if mv.axis.is_some() => None,
            None => from,
        };
        let first = held.replace((to_axis, to)).is_none();
        let (Some(from), Some(to)) = (from, to) else { continue };
        if first || !(mv.from.is_finite() && mv.to.is_finite()) {
            continue;
        }
        if from == to {
            continue; // no turn
        }
        let turn = [to[0] - from[0], to[1] - from[1]];
        let axis = |s: f64| track.axis_at([0, 1].map(|k| from[k] + turn[k] * s));
        if differs(&axis, from_axis, to_axis, f64::INFINITY) {
            let mut poles = [-270.0, -90.0, 90.0, 270.0].map(|p| (p - from[0]) / turn[0]);
            poles.sort_by(f64::total_cmp);
            out.turn((i, mv), turn[0].abs().max(turn[1].abs()), &axis, &poles);
        }
    }
    (!out.path.moves.is_empty()).then_some(out)
}

/// The moves that `posted` has pieces of, whole and as `path` states them.
fn as_stated(path: &Toolpath, posted: &Pieces) -> Pieces {
    let read: BTreeSet<usize> = (0..posted.path.moves.len()).filter_map(|at| posted.source(at)).collect();
    let mut out = Pieces::default();
    let mut held = path.moves.first().and_then(|mv| mv.axis).unwrap_or(UP);
    for (i, mv) in path.moves.iter().enumerate() {
        if read.contains(&i) {
            out.push(Move { axis: Some(held), ..Move::new(MoveKind::Rapid, mv.from, mv.from, None) }, None);
            out.push(*mv, Some(i));
        }
        held = mv.axis.unwrap_or(held);
    }
    out
}

#[cfg(test)]
#[path = "pole_swing_tests.rs"]
pub(crate) mod tests;
