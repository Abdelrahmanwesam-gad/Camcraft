//! What the flutes left of a column (#9716), for law (c4) and its re-reads. Our own reading of the shop rule that the axial depth
//! of cut stays within the flute length (machine-tool handbooks), on the verifier's rest model; no vendor source consulted.
//!
//! [`Rest::surface_before`] reads a column that the cutter passed as cleared from the tip to the sky. The flutes clear it only
//! from the tip up to their own length. In stock that stands higher, the rest of the column stays over them, and a neck thinner
//! than the cutter meets it one move later: the edge of the cutter passes a column first, and the neck comes to it only when the
//! path has gone on by the gap between the two. In a path of moves shorter than that gap no move met both, and none was named.
//!
//! Here each earlier cut takes one span out of the column: from the height it proves ([`Rest::cut`]) to the flute length over the
//! highest point of the tip while the column was within its radius. A move that goes down cuts from its high end, so a plunge or a
//! ramp from over the stock clears the column whole. What no span takes still stands. The spans do not depend on the order of the
//! cuts, and a path gives the same answer in long moves and in short ones. Each span is a true one or is too short: against
//! `surface_before` a column can only stand higher, so a verdict can gain a conviction from it, never lose one.

use super::super::rest::{Cut, Rest};
use crate::cl::{Move, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The cuts of `path` before the move `at`, with the length of their flutes.
pub(in crate::verify) struct Left<'r, 'c, 'a> {
    pub rest: &'r Rest<'c, 'a>,
    pub path: &'r Toolpath,
    pub at: usize,
    pub tol: f64,
}

impl Left<'_, '_, '_> {
    /// Whether material stands in q's column more than the tolerance over `limit`, with `cap` the top of the column before the
    /// first cut.
    pub(in crate::verify) fn stands(&self, q: Point2, cap: f64, limit: f64) -> bool {
        let tool = self.rest.cx().tool;
        let r = tool.radius + 1e-9;
        let more = tool.flute_len + self.tol;
        // The column is clear from the limit up to here.
        let mut clear = limit + self.tol;
        if cap <= clear || cap.is_nan() {
            return false; // no cut is read: over air no section of the part is asked
        }
        let (cuts, floor) = (self.rest.cut(), self.rest.island_threshold(q));
        // Each step looks for a cut that starts under `clear` and ends over it, from the highest start down: in a ladder of levels
        // that is the level next under it. When there is none, what is over `clear` stands.
        while cap > clear {
            let end = cuts.partition_point(|c| c.2 <= clear);
            let next = self.rest.index.near_down(q, floor, end).find_map(|k| {
                let c = cuts.get(k)?;
                let m = self.path.moves.get(c.3).filter(|_| c.3 < self.at)?;
                // The ends hold the highest point of a move: no reading of the column for a cut that is too low.
                let over = |high: f64| high + more > clear;
                (over(m.from.z.max(m.to.z)) && self.rest.clears(c, q)).then(|| high_over(m, c, q, r, self.tol)).filter(|&h| over(h))
            });
            match next {
                Some(high) => clear = high + more,
                None => return true,
            }
        }
        false
    }

    /// The reading before #9716, each cut column cleared whole: whether law (c4) named a move without the length of the flutes.
    pub(in crate::verify) fn stands_if_cut_whole(&self, q: Point2, limit: f64) -> bool {
        self.rest.surface_before(q, self.at) > limit + self.tol
    }
}

/// The highest point of the tip with q within `r`, on the move `m` of the cut `c`. The cut at the deeper end of a sloped move
/// counts only the stay that holds that end: in a stay before it the tool may have stood higher by more than the flutes.
fn high_over(m: &Move, c: &Cut, q: Point2, r: f64, chord_tol: f64) -> f64 {
    let (z0, z1) = (m.from.z, m.to.z);
    if z0 == z1 || !(z0.is_finite() && z1.is_finite()) {
        return c.2;
    }
    let mut chords = if m.arc.is_some() { m.segments3(chord_tol) } else { vec![(m.from, m.to)] };
    let low = z0.min(z1);
    if c.2 != low {
        return chords.iter().filter_map(|&(a, b)| stay(a, b, q, r)).map(|s| s.2).fold(low, f64::max);
    }
    // From the deeper end back.
    if z1 < z0 {
        chords.reverse();
        chords.iter_mut().for_each(|s| *s = (s.1, s.0));
    }
    let mut high = low;
    for (a, b) in chords {
        match stay(a, b, q, r) {
            Some((t0, t1, z)) if t0 <= 0.0 => {
                high = high.max(z);
                if t1 < 1.0 {
                    break;
                }
            }
            _ => break,
        }
    }
    high
}

/// The part of the chord `a` to `b` with q within `r`: `(start, end, highest Z)`, the first two as fractions of the chord.
fn stay(a: Point3, b: Point3, q: Point2, r: f64) -> Option<(f64, f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (wx, wy) = (a.x - q.x, a.y - q.y);
    let (l2, half, c) = (dx * dx + dy * dy, wx * dx + wy * dy, wx * wx + wy * wy - r * r);
    let (t0, t1) = if l2 > 0.0 {
        let disc = half * half - l2 * c;
        if disc < 0.0 || disc.is_nan() {
            return None;
        }
        let root = disc.sqrt();
        (((-half - root) / l2).max(0.0), ((-half + root) / l2).min(1.0))
    } else {
        // Straight down or up: the whole chord or nothing.
        if c > 0.0 || c.is_nan() {
            return None;
        }
        (0.0, 1.0)
    };
    let z = |t: f64| a.z + (b.z - a.z) * t;
    (t0 <= t1).then(|| (t0, t1, z(t0).max(z(t1))))
}

#[cfg(test)]
#[path = "kerf_left_tests.rs"]
mod tests;
