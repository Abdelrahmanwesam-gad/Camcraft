//! What the carrier reading cannot resolve, and the word said instead: a part
//! that touches its carriers in a line only, and a fixture whose overlap is
//! smaller than the cells of the stock grid (#9505 row 2). Split from
//! `seat_check_carriers` along the domain seam at #9505: the carrier judge
//! reads who carries the part; this module says what the reading cannot
//! resolve. Provenance: our own geometry; a bar on parallels is plain shop
//! practice (machine-tool handbooks).

use super::*;

/// The part touches what carries it in a line only (a bar that lies on a
/// plate): it touches, and it rolls. Said, not held.
pub(super) fn on_a_line(s: &Scene, c: &Carriers, holders: &[&Steel]) -> Option<Finding> {
    if !holders.is_empty() || !c.perhaps.is_empty() {
        return None;
    }
    let touching: Vec<&Steel> = c.tops.iter().filter(|(_, gap)| gap.abs() <= s.held.tol).map(|(t, _)| *t).collect();
    let first = touching.first()?;
    let seats: Vec<f64> = touching.iter().filter_map(|t| top_of(t)).map(|t| t.z).collect();
    if !s.held.on_a_line(&seats) {
        return None;
    }
    let mut f = s.unchecked(&first.name, "the part touches it in a line only, as a round bar does: it does not carry the part alone. Hold the part in a vise or in a V-block".into());
    f.kind = "fixture_carrier_line";
    Some(f)
}

/// #9505 row 2: a fixture that may carry the piece, but whose overlap the grid
/// cannot read. Its top stands at the bottom face of the piece and its foot
/// lies under the extent of the piece, yet the columns of the stock read no
/// material over the foot: the overlap is smaller than what the cells resolve,
/// and the small-grip word needs a length to say. The word says the length
/// cannot be read, and names the cell; it is said, not held.
pub(super) fn supports(s: &Scene, holders: &[&Steel], said: &[String]) -> Vec<Finding> {
    // A holder carries the piece first, so the overlap says nothing then (#9489).
    if !holders.is_empty() {
        return Vec::new();
    }
    s.tagged
        .iter()
        .filter(|t| has_top(&t.def) && !said.contains(&t.name))
        .filter_map(|t| {
            let (plan, foot) = t.footprint()?;
            let top = top_of(t)?;
            // The top stands at the bottom face of the piece: it may carry it.
            if (top.z - s.all.min.z).abs() > s.held.tol {
                return None;
            }
            // The foot lies under the extent of the piece, in the frame of the fixture.
            if !over_the_stock(s, &plan, foot) {
                return None;
            }
            // The grid reads material over the foot: the ordinary path judges it.
            if s.held.heights(&plan, foot).is_some() {
                return None;
            }
            let mut f = s.unchecked(
                &t.name,
                format!(
                    "the stock is read in cells of {:.3} mm: the grid reads no material over this fixture under the part, so the overlap of the grip cannot be read; check the setup by hand",
                    s.held.cell()
                ),
            );
            f.kind = super::super::grip_word::GRIP_SMALL;
            Some(f)
        })
        .collect()
}

/// Does the foot of `plan` lie under the extent of the piece? The world box
/// of the piece, read in the frame of the fixture and bounded again. The box
/// is more than the material where the milling cut it away: the word says the
/// grid cannot read, not that the fixture carries the piece.
fn over_the_stock(s: &Scene, plan: &Plan, foot: Foot) -> bool {
    let corners = [(s.all.min.x, s.all.min.y), (s.all.min.x, s.all.max.y), (s.all.max.x, s.all.min.y), (s.all.max.x, s.all.max.y)];
    let local = corners.map(|(x, y)| plan.local(x, y));
    let (x0, x1) = local.iter().map(|p| p.0).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (y0, y1) = local.iter().map(|p| p.1).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    foot.0.0 < x1 && x0 < foot.0.1 && foot.1.0 < y1 && y0 < foot.1.1
}