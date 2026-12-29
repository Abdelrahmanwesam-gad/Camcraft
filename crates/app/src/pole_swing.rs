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

use crate::cl::{Move, MoveKind, Toolpath, axis_to_angles};
use crate::machine::{Machine, tilt_chain};
use crate::swing_pieces::{self, Pieces, UP, differs};

/// An A this close to 90 is the pole, degrees: the solver's own limit, half
/// the step of an angle in a program.
const POLE: f64 = 5e-4;
/// Two angles closer than this are one, degrees: the step of an angle.
const SAME: f64 = 1e-3;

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
///
/// Not given: a turn between two leans of a chain with A outside where each has
/// the two letters, with no pole in it (the limit of #9840).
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
        let ends = [(from_axis, from), (to_axis, to)];
        if !(ends.iter().any(|&(axis, j)| at_pole(axis) || one_letter_off(axis, j)) || on_the_other_side(ends[0], ends[1])) {
            continue;
        }
        let axis = |s: f64| track.axis_at([0, 1].map(|k| from[k] + (to[k] - from[k]) * s));
        if differs(&axis, from_axis, to_axis) {
            let turn = (to[0] - from[0]).abs().max((to[1] - from[1]).abs());
            out.turn((i, mv), turn, &axis);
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

fn at_pole(axis: [f64; 3]) -> bool {
    (axis_to_angles(axis)[0].abs() - 90.0).abs() < POLE
}

/// Whether a pose has one letter at most and the joints do not hold it: the
/// tool along X with a held A, or a lean at its other solution.
fn one_letter_off(axis: [f64; 3], j: [f64; 2]) -> bool {
    let l = axis_to_angles(axis);
    (l[0].abs() < SAME || l[1].abs() < SAME) && ((j[0] - l[0]).abs() > SAME || (j[1] - l[1]).abs() > SAME)
}

/// Whether the joints are the letters at the two ends, but B turns a whole turn
/// more or less between them than the letters do: a turn across B 180.
fn on_the_other_side((a, from): ([f64; 3], [f64; 2]), (b, to): ([f64; 3], [f64; 2])) -> bool {
    let (la, lb) = (axis_to_angles(a), axis_to_angles(b));
    let is = |l: [f64; 3], j: [f64; 2]| {
        let off = j[1] - l[1];
        (j[0] - l[0]).abs() < SAME && (off - 360.0 * (off / 360.0).round()).abs() < SAME
    };
    is(la, from) && is(lb, to) && ((to[1] - from[1]) - (lb[1] - la[1])).abs() > SAME
}

#[cfg(test)]
#[path = "pole_swing_tests.rs"]
pub(crate) mod tests;
