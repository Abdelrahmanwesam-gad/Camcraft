//! #8946: is the column under the FULL disc of the tool open down to a
//! height - may the tool come down it from over the stock with no part of
//! its end in material? The way down after a link that crosses over
//! carried stock asks this, for each tool, centre-cutting or not: the rim
//! decides, not the core.
//!
//! Two proofs, each sufficient, neither an estimate:
//! - the tool stood there: an earlier cutting move of the path ended on
//!   this very axis at or below the height. The flat end of the tool was
//!   in that place, so its whole disc is cut there, whatever the move was
//!   (a straight, an arc, a helix turn);
//! - [`plunge_law::disc_cleared`]: the disc is covered by earlier cuts at
//!   depth, with the slack of its grid.
//!
//! A miss costs the link of before, never a feed of the rim into stock.
//! Provenance: plane geometry of a flat-ended cutter; the shop rule never
//! to plunge into uncut stock. No vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::plunge_law;

/// Two places on the path's micron lattice are the same place (mm).
const SAME: f64 = 1e-9;

/// Has the path `moves` opened the full disc of a tool of radius `tool_r`
/// at `xy` down to `z` (see the module text)?
#[must_use]
pub fn disc_open(moves: &[Move], xy: Point2, z: f64, tool_r: f64) -> bool {
    stood_at(moves, xy, z) || plunge_law::disc_cleared(moves, xy, z, tool_r)
}

/// Did a cutting move of `moves` end on the axis `xy` at or below `z`?
/// A rapid cuts nothing, and the start of a move proves nothing: the tool
/// can have come there by a rapid.
fn stood_at(moves: &[Move], xy: Point2, z: f64) -> bool {
    [xy.x, xy.y, z].iter().all(|v| v.is_finite())
        && moves.iter().any(|m| m.kind != MoveKind::Rapid && (m.to.x - xy.x).abs() <= SAME && (m.to.y - xy.y).abs() <= SAME && m.to.z <= z + SAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    fn mv(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
        Move::new(kind, Point3::new(from.0, from.1, from.2), Point3::new(to.0, to.1, to.2), (kind != MoveKind::Rapid).then_some(100.0))
    }

    /// A quarter arc of radius 5 about the origin that ends at (0, 5): the
    /// grid proof has no slack on a rim that touches the wall of that cut,
    /// the tool's own stand proves the disc.
    #[test]
    fn the_end_of_an_arc_cut_opens_its_own_disc() {
        let mut arc = mv(MoveKind::Feed, (5.0, 0.0, 10.0), (0.0, 5.0, 10.0));
        arc.arc = Some(crate::cl::ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: crate::cl::ArcPlane::Xy });
        let at = Point2::new(0.0, 5.0);
        assert!(!plunge_law::disc_cleared(&[arc], at, 10.0, 3.0), "the grid proof misses the rim on the wall");
        assert!(disc_open(&[arc], at, 10.0, 3.0));
        assert!(disc_open(&[arc], at, 12.0, 3.0), "over the cut");
        assert!(!disc_open(&[arc], at, 9.5, 3.0), "under the cut");
        assert!(!disc_open(&[arc], Point2::new(0.0, 5.01), 10.0, 3.0), "beside the stand");
        // The stand is that very point: a few micrometres beside it, or
        // under it, no skin of stock is taken for cut.
        assert!(!disc_open(&[arc], Point2::new(0.0, 5.004), 10.0, 3.0), "0.004 mm beside the stand");
        assert!(!disc_open(&[arc], Point2::new(0.004, 5.0), 10.0, 3.0), "0.004 mm beside the stand, along X");
        assert!(!disc_open(&[arc], at, 9.96, 3.0), "0.04 mm under the cut");
    }

    /// A rapid that ended there cut nothing, and the start of a cut is no
    /// stand: only the grid proof speaks for them.
    #[test]
    fn a_rapid_and_the_start_of_a_cut_open_nothing() {
        let at = Point2::new(0.0, 0.0);
        assert!(!disc_open(&[mv(MoveKind::Rapid, (0.0, 0.0, 20.0), (0.0, 0.0, 10.0))], at, 10.0, 3.0));
        assert!(!disc_open(&[mv(MoveKind::Plunge, (0.0, 0.0, 10.0), (0.0, 0.0, 8.0))], at, 7.0, 3.0), "a plunge that ended higher");
        assert!(disc_open(&[mv(MoveKind::Plunge, (0.0, 0.0, 10.0), (0.0, 0.0, 8.0))], at, 8.0, 3.0));
    }
}
