//! The places of an open operation page follow the part as the places of the
//! stored operation do: the page and the operation that it was read from
//! belong to one lie of the part.
//! Provenance: our own turn and paste laws of the stored places (#8412).

use flecs_ecs::prelude::World;

use super::bodies::{self, Part};
use super::carry_points;
use super::frame::{plane_pose, upright_pose};
use super::holes::{Recognised, onto_stored};
use super::shapes::Shapes;
use crate::operation::{JetTabsOp, OpParams, SinkerSideBurnOp, SrcRef, Tilt};
use crate::project::params_to_json;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};

/// How the source of a page lies, in the two frames that a place can be in: the
/// page can switch the tilted plane on or off before it is applied. Each `op`
/// here is the stored operation with the source that the page shows.
#[derive(Clone, Debug)]
pub struct PagePlaces {
    src: SrcRef,
    /// `None`: a DXF profile with no face to lie on.
    upright: Option<Location>,
    plane: Location,
    part: Part,
    /// A new version of the part has the pose of the old one, and nothing says
    /// where a place went in it (#8811).
    shapes: Shapes,
}

impl PagePlaces {
    #[must_use]
    pub fn of(world: &World, op: &Operation) -> Self {
        Self::with(world, op, bodies::part_of(world, op, op.setup.as_deref()))
    }

    fn with(world: &World, op: &Operation, part: Part) -> Self {
        Self { src: op.src.clone(), upright: upright_pose(world, op, &part), plane: plane_pose(world, &part), part, shapes: Shapes::read_by(world, op) }
    }

    /// The page shows another source than the one that was read here.
    #[must_use]
    pub fn of_another(&self, op: &Operation) -> bool {
        self.src != op.src
    }

    fn now(&self, world: &World, op: &Operation) -> Self {
        Self::with(world, op, bodies::part_now(world, op, &self.part))
    }

    /// Whether the page has a place that `base` does not have, or has not.
    fn pending(base: &OpParams, mine: &OpParams) -> bool {
        let mut same = mine.clone();
        take_places(&mut same, base);
        same != *mine
    }

    /// Whether the source lies in another way now, or has another shape, or the
    /// tilted plane of the stored operation is not the one of `base`.
    #[must_use]
    pub fn moved(&self, world: &World, op: &Operation, base: &OpParams) -> bool {
        let now = self.now(world, op);
        self.upright != now.upright || self.plane != now.plane || self.shapes.differ(&now.shapes) || base.tilt() != op.params.tilt()
    }

    /// Move the page (`mine`) to where its source lies now. The places of a page
    /// are one: when one of them is pending, all of them are the page's, and
    /// `base`, the operation that the page was read from, says so to the merge.
    /// True when a pending place cannot follow: the page has the stored ones. Under
    /// `another` source than the stored one a hole list is empty then: the stored
    /// list is not of that source, and can have a hole that the user took off.
    #[must_use]
    pub fn follow(&self, world: &World, op: &Operation, another: bool, base: &mut OpParams, mine: &mut OpParams) -> bool {
        let stored = &op.params;
        // Another kind of operation: the merge drops the edits by itself.
        if mine.kind() != stored.kind() || base.kind() != stored.kind() {
            return false;
        }
        let mut lost = false;
        if Self::pending(base, mine) {
            let now = self.now(world, op);
            // A stock has no hole: they are read on the part in it.
            let src = if let Part::One(part) = &now.part { SrcRef::Entity(part.clone()) } else { op.src.clone() };
            let on_part = Operation { src, ..op.clone() };
            let carried = |p: &OpParams| {
                let (from, to) = if p.tilt().is_some() { (self.plane, now.plane) } else { self.upright.zip(now.upright)? };
                let mut p = p.clone();
                if from != to {
                    let delta = compose(to, inverse(from));
                    let whole = Recognised::before(world, &on_part, &p, delta).carry(&mut p, delta) && carry_points(&mut p, delta).is_ok();
                    onto_stored(&mut p, stored);
                    return whole.then_some(p);
                }
                Some(p)
            };
            let read = carried(base);
            // Another plane, another body or another shape: nothing says how
            // the places get there. A plane that went along is the same one.
            let same_plane = base.tilt() == stored.tilt() || read.as_ref().is_some_and(|r| near_tilt(r.tilt(), stored.tilt()));
            let sure = same_plane && now.part == self.part && !self.shapes.differ(&now.shapes);
            if let Some(there) = sure.then(|| carried(mine)).flatten() {
                *mine = there;
                // The stored places went the same way: each one that the user
                // did not touch is no edit.
                match read.filter(|read| same_places(read, stored)) {
                    Some(read) => *base = read,
                    None => take_places(base, stored),
                }
                return false;
            }
            lost = true;
        }
        take_places(mine, stored);
        take_places(base, stored);
        if lost && another {
            clear_holes(mine);
        }
        lost
    }
}

fn clear_holes(p: &mut OpParams) {
    if let OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } = p {
        holes.clear();
    }
    if let OpParams::Drill { cross, .. } = p {
        cross.clear();
    }
}

fn near_tilt(a: Option<Tilt>, b: Option<Tilt>) -> bool {
    a.zip(b).is_some_and(|(a, b)| Tilt { origin: b.origin, ..a } == b && a.origin.iter().zip(b.origin).all(|(a, b)| (a - b).abs() <= 1e-6))
}

/// Whether the places are equal, but for the hair of two carries.
fn same_places(a: &OpParams, stored: &OpParams) -> bool {
    fn near(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::{Array, Number, Object};
        match (a, b) {
            (Number(a), Number(b)) => a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| (a - b).abs() <= 1e-6),
            (Array(a), Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b)),
            (Object(a), Object(b)) => a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| near(a, b))),
            _ => a == b,
        }
    }
    let mut there = a.clone();
    take_places(&mut there, stored);
    near(&params_to_json(a), &params_to_json(&there))
}

/// Each place as the stored operation has it; the numbers of the page stay.
fn take_places(p: &mut OpParams, now: &OpParams) {
    take_holes(p, now);
    clear_refused(p, now);
    if let Some(tilt) = p.tilt_slot() {
        *tilt = now.tilt();
    }
    if let Some(picks) = p.path_picks_mut() {
        *picks = now.path_picks();
    }
    take_points(p, now);
}

fn take_holes(p: &mut OpParams, now: &OpParams) {
    match (p, now) {
        (OpParams::Drill { holes, cross, .. }, OpParams::Drill { holes: h, cross: c, .. }) => {
            holes.clone_from(h);
            cross.clone_from(c);
        }
        (OpParams::Bore { holes, .. }, OpParams::Bore { holes: h, .. }) | (OpParams::Thread { holes, .. }, OpParams::Thread { holes: h, .. }) => holes.clone_from(h),
        _ => {}
    }
}

/// The places that `carry_points` refuses by name, as the stored operation has
/// them.
fn clear_refused(p: &mut OpParams, now: &OpParams) {
    if let (Some(a), Some(b)) = (p.links_mut(), now.links())
        && a.approach.typed_hole.is_some()
    {
        a.approach.typed_hole = b.approach.typed_hole;
        a.approach.predrilled = b.approach.predrilled;
    }
    match (p, now) {
        (OpParams::Trace { edge: Some(edge), .. }, OpParams::Trace { edge: b, .. }) => edge.keep = b.as_ref().and_then(|e| e.keep),
        (OpParams::RotaryGuided { axial_window: a, .. }, OpParams::RotaryGuided { axial_window: b, .. }) => a.clone_from(b),
        (OpParams::Pocket { corner_relief: a, .. }, OpParams::Pocket { corner_relief: b, .. })
        | (OpParams::Offset2D { corner_relief: a, .. }, OpParams::Offset2D { corner_relief: b, .. })
        | (OpParams::Adaptive2D { corner_relief: a, .. }, OpParams::Adaptive2D { corner_relief: b, .. }) => a.overrides.clone_from(&b.overrides),
        // The widths, the tolerances and the conditions beside them stay.
        (OpParams::WireContour(a), OpParams::WireContour(b)) => {
            if let Some(tabs) = a.tabs.as_mut().filter(|t| !t.at.is_empty()) {
                tabs.at = b.tabs.as_ref().map_or_else(Vec::new, |t| t.at.clone());
            }
            if let Some(four) = a.four_axis.as_mut().filter(|f| !f.sync.is_empty()) {
                four.sync = b.four_axis.as_ref().map_or_else(Vec::new, |f| f.sync.clone());
            }
        }
        (OpParams::PlasmaProfile(a), OpParams::PlasmaProfile(b)) => take_tabs(a.tabs.as_mut(), b.tabs.as_ref()),
        (OpParams::LaserProfile(a), OpParams::LaserProfile(b)) => take_tabs(a.tabs.as_mut(), b.tabs.as_ref()),
        (OpParams::WaterjetProfile(a), OpParams::WaterjetProfile(b)) => take_tabs(a.tabs.as_mut(), b.tabs.as_ref()),
        _ => {}
    }
}

fn take_tabs(page: Option<&mut JetTabsOp>, stored: Option<&JetTabsOp>) {
    if let Some(tabs) = page.filter(|t| t.carries_xy()) {
        let JetTabsOp { at, overrides, suppress, .. } = stored.cloned().unwrap_or_default();
        (tabs.at, tabs.overrides, tabs.suppress) = (at, overrides, suppress);
    }
}

/// The points that are fields of the kind.
fn take_points(p: &mut OpParams, now: &OpParams) {
    match (p, now) {
        (OpParams::Circular { center, .. }, OpParams::Circular { center: n, .. }) => *center = *n,
        (OpParams::Slot { a, b, .. }, OpParams::Slot { a: x, b: y, .. }) | (OpParams::TrochoidalSlot { a, b, .. }, OpParams::TrochoidalSlot { a: x, b: y, .. }) => (*a, *b) = (*x, *y),
        (OpParams::SlotUndercut(a), OpParams::SlotUndercut(b)) => (a.a, a.b, a.bulge) = (b.a, b.b, b.bulge),
        (OpParams::PlasmaProfile(a), OpParams::PlasmaProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::LaserProfile(a), OpParams::LaserProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::WaterjetProfile(a), OpParams::WaterjetProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::Probe { target, dir, .. }, OpParams::Probe { target: n, dir: d, .. }) => {
            target.clone_from(n);
            dir.clone_from(d);
        }
        (OpParams::SinkerBurn(a), OpParams::SinkerBurn(b)) | (OpParams::SinkerSideBurn(SinkerSideBurnOp { burn: a, .. }), OpParams::SinkerSideBurn(SinkerSideBurnOp { burn: b, .. })) => {
            (a.x, a.y) = (b.x, b.y);
            a.cavity_outline.clone_from(&b.cavity_outline);
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
