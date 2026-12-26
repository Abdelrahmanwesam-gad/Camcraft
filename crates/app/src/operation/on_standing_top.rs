//! #9272: a first rapid at the exact height of the stock that an earlier setup
//! left standing. The laws hold a start that is under a top. A start on that
//! top slides on the stock, and the posted number is rounded, so it can go
//! under it.
//!
//! The same laws run a second time, on the standing stock alone and with the
//! start as low as the posted number can put it. The setup's own stock and the
//! steel are judged as before.
//!
//! #9330: the stock that a setup takes from the one before it is standing stock
//! too, with or without a block of its own in the chain. It is read in addition
//! to the other stock, because it can be higher.
//!
//! Provenance: our own reading of the shop rule "never traverse through uncut
//! stock"; no vendor material consulted.

use crate::cl::{TiltedFrame, Toolpath};
use crate::geometry::Point3;
use crate::verify::{POSTED_ROUNDING, Warning};

use super::OpParams;
use super::carried_top::Carried;
use super::first_traverse::{self, Over, Turned};
use super::first_traverse_posed::{self, Posed};

/// Adds the finding of a start on the standing stock or on the stock that is
/// `carried` in to `warns`. A first traverse that is held already has its
/// finding, so nothing is added to it. `path`, `over` and `posed` are the inputs
/// of the two laws before this one.
pub(super) fn judge(
    path: &Toolpath,
    params: &OpParams,
    mill: bool,
    frame: Option<&TiltedFrame>,
    laws: (&Over<'_>, &Posed<'_>),
    (standing, carried): (&[Point3], &Carried<'_>),
    warns: &mut Vec<Warning>,
) {
    if warns.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })) {
        return;
    }
    let Some(path) = lowered(path) else { return };
    let with = |carried: Vec<Point3>| {
        let stock: Vec<Point3> = standing.iter().copied().chain(carried).collect();
        on(&path, params, mill, frame, laws, &stock)
    };
    // No cut makes a block higher: with no finding on the uncut block, there is
    // none on what is left of it, and the cuts are not simulated.
    let uncut = carried.uncut();
    if !with(uncut.corners()).is_empty() {
        warns.extend(with(carried.left(&uncut)));
    }
}

/// The findings of `path`, which starts lower by the rounding, on `standing` alone.
fn on(
    path: &Toolpath,
    params: &OpParams,
    mill: bool,
    frame: Option<&TiltedFrame>,
    (over, posed): (&Over<'_>, &Posed<'_>),
    standing: &[Point3],
) -> Vec<Warning> {
    if standing.is_empty() {
        return Vec::new();
    }
    let height = |p: &Point3| frame.map_or(p.z, |f| f.z_local(*p));
    let clearance = over.clearance - POSTED_ROUNDING;
    let over = Over {
        stock_top: standing.iter().map(height).fold(f64::NEG_INFINITY, f64::max),
        fixtures: &[],
        names: &[],
        rotaries: over.rotaries,
        z_stroke: over.z_stroke,
        turned: over.turned.map(|t| Turned { axis: t.axis, rides: standing, turning: &[], fixed: &[] }),
        clearance,
    };
    let posed = Posed { turn: posed.turn, rides: standing, fixtures: &[], names: &[], clearance, rotaries: posed.rotaries };
    let mut found = Vec::new();
    // Its note is about the machine table, which this read does not have.
    let _ = first_traverse::judge(path, params, mill, frame, &over, &mut found);
    first_traverse_posed::judge(path, params, frame, &posed, &mut found);
    for w in &mut found {
        // The finding names the height that the user set.
        if let Warning::FirstTraverseLow { height_mm, .. } = w {
            *height_mm += POSTED_ROUNDING;
        }
    }
    found
}

/// The first move of `path`, with its start lower by the rounding: down in Z,
/// and down along the tool axis of the move.
fn lowered(path: &Toolpath) -> Option<Toolpath> {
    let mut m = path.moves.first().copied()?;
    let low = m.from.z - POSTED_ROUNDING;
    if let Some([x, y, z]) = m.axis {
        m.from = Point3::new(m.from.x - x * POSTED_ROUNDING, m.from.y - y * POSTED_ROUNDING, m.from.z - z * POSTED_ROUNDING);
    }
    m.from.z = m.from.z.min(low);
    Some(Toolpath::new(vec![m]))
}
