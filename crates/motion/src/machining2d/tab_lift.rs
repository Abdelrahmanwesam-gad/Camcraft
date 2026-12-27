//! #8648: the rapids across beside the tabbed levels of a 2D Contour clear the
//! stock that the tabbed levels leave. A tabbed level drops its leads (#8369),
//! and a window between two tabs has none, so no level opened the way that such
//! a rapid takes.
//!
//! The emitters do not know this rule. They make the path, its "Do not touch"
//! links and their refusals first. Then [`TabLift::raise`] replaces a low
//! rapid across by up, across and down. The plane only rises, each other move
//! stays, and the feed after it starts where it did. The application plans its
//! links over the fixtures between the two steps: it asks for the path without
//! the lift (`Approach::tab_lift_held`) and raises the rapids after its links.
//!
//! Provenance: our own plane rule (lift over the stock, cross, come down);
//! general machining practice, no vendor material consulted.

use crate::approach::Approach;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

use super::contour_params::ContourParams;

/// The note of the rapids that the lift had to leave low.
pub const TAB_LIFT_LEFT: &str = "tabs: a rapid beside a tabbed level stays at its own plane - raised over the stock, the tool would hit an item or a fixture there";

/// The planes of the lift for one 2D Contour with tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabLift {
    /// A level under this plane is a tabbed one.
    tab_top: f64,
    /// The retract plane, under clearance.
    hop: f64,
    /// The plane of the raised rapids.
    plane: f64,
    /// The top of the stock that can stand here: a rapid down stops on it.
    stock: f64,
    plunge_feed: f64,
}

impl TabLift {
    /// `None` without tabs, or where a height is not a number.
    #[must_use]
    pub fn new((clearance, retract): (f64, f64), (top, bottom): (f64, f64), (tabs, tab_height): (u32, f64), plunge_feed: f64, ap: &Approach) -> Option<Self> {
        let entry = ap.entry_top(top);
        let height = if ap.plunge_height.is_finite() { ap.plunge_height.max(0.0) } else { 0.0 };
        let stated = ap.feed_start.rapid_stop(height, entry, clearance).ok().flatten().filter(|z| z.is_finite());
        // Also the stock that is not stated as the material's top: it can stand
        // here. To cross higher, and to feed down to it, is never wrong. So the
        // read over the whole box counts too (#7370): a rapid across can leave
        // the sweep of the cuts.
        let stock = [ap.stock_top, ap.stay_down_top].into_iter().flatten().filter(|s| s.is_finite()).fold(entry, f64::max);
        let lift = Self {
            tab_top: bottom + tab_height,
            hop: retract.min(clearance),
            plane: stated.map_or(stock + height, |z| z.max(stock + height)).min(clearance),
            stock,
            plunge_feed,
        };
        (tabs > 0 && [lift.tab_top, lift.hop, lift.plane, lift.stock].iter().all(|z| z.is_finite())).then_some(lift)
    }

    /// `None` also where the caller raises the rapids itself.
    pub(super) fn of(p: &ContourParams) -> Option<Self> {
        let a = &p.links.approach;
        Self::new((p.clearance_z, p.retract_z), (p.top_z, p.bottom_z), (p.tab_count, p.tab_height), p.plunge_feed, a).filter(|_| !a.tab_lift_held)
    }

    /// Raise each rapid across that comes from a tabbed level or goes to one.
    /// `bad` judges the moves in its place: where they hit something, the rapid
    /// stays and a note says so.
    pub fn raise(&self, path: &mut Toolpath, bad: impl Fn(&[Move]) -> bool) {
        let mut swaps = Vec::new();
        let mut left = false;
        for i in self.beside(path) {
            let Some(legs) = path.moves.get(i).and_then(|m| self.legs(m)) else { continue };
            if bad(&legs) {
                left = true;
            } else {
                swaps.push((i, legs));
            }
        }
        splice(path, swaps);
        if left && !path.notes.iter().any(|n| n == TAB_LIFT_LEFT) {
            path.notes.push(TAB_LIFT_LEFT.into());
        }
    }

    /// The rapids across with a cut under the top of the tabs between them and
    /// the rapid across before or after them.
    fn beside(&self, path: &Toolpath) -> Vec<usize> {
        let cross: Vec<usize> = path.moves.iter().enumerate().filter(|(_, m)| across(m)).map(|(i, _)| i).collect();
        let tabbed = |from: usize, to: usize| path.moves.get(from..to).unwrap_or_default().iter().any(|m| m.from.z.min(m.to.z) < self.tab_top);
        let mut at = Vec::new();
        let mut before = 0;
        for (k, &i) in cross.iter().enumerate() {
            if tabbed(before, i) || tabbed(i + 1, cross.get(k + 1).copied().unwrap_or(path.moves.len())) {
                at.push(i);
            }
            before = i + 1;
        }
        at
    }

    /// Up, across and down in the place of `m`. `None` where `m` is not lower
    /// than the plane. Also `None` under the retract plane: the one rapid across
    /// there is the low hop over a tab, which the cuts of the levels above
    /// cleared (#3685, `contour_tab_hop`).
    fn legs(&self, m: &Move) -> Option<Vec<Move>> {
        let z = m.from.z;
        if z >= self.plane || z < self.hop {
            return None;
        }
        let (up, over) = (Point3::new(m.from.x, m.from.y, self.plane), Point3::new(m.to.x, m.to.y, self.plane));
        let mut legs = vec![Move { to: up, ..*m }, Move { from: up, to: over, ..*m }];
        // Never a rapid down into the stock: the rest is a feed.
        let stop = Point3::new(m.to.x, m.to.y, self.stock.clamp(z, self.plane));
        if stop.z < self.plane {
            legs.push(Move { from: over, to: stop, ..*m });
        }
        if stop.z > z {
            legs.push(Move { from: stop, to: m.to, kind: MoveKind::Plunge, feed: Some(self.plunge_feed), ..*m });
        }
        Some(legs)
    }
}

/// A straight, flat rapid that moves in XY.
fn across(m: &Move) -> bool {
    m.kind == MoveKind::Rapid && m.arc.is_none() && m.from.z == m.to.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
}

/// Replace each of these moves by its new ones and move the indices of the spans
/// that the control compensates. No span holds a rapid across.
fn splice(path: &mut Toolpath, swaps: Vec<(usize, Vec<Move>)>) {
    let moved = |i: usize| swaps.iter().filter(|(at, _)| *at < i).fold(i, |i, (_, new)| i + new.len() - 1);
    for c in &mut path.comps {
        (c.first, c.last) = (moved(c.first), moved(c.last));
    }
    let old = std::mem::take(&mut path.moves);
    let mut swaps = swaps.into_iter().peekable();
    for (i, m) in old.into_iter().enumerate() {
        match swaps.next_if(|(at, _)| *at == i) {
            Some((_, new)) => path.moves.extend(new),
            None => path.moves.push(m),
        }
    }
}

#[cfg(test)]
#[path = "tab_lift_tests.rs"]
mod tests;
