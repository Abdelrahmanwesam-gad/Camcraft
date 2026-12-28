//! The places of an open operation page follow the part as the places of the
//! stored operation do: the page and the operation that it was read from
//! belong to one lie of the part.
//! Provenance: our own turn and paste laws of the stored places (#8412).

use flecs_ecs::prelude::World;

use super::bodies::{self, Part};
use super::frame::{plane_pose, upright_pose};
use super::holes::{Recognised, onto_stored};
use super::shapes::Shapes;
use super::{Frame, carry_points};
use crate::operation::{JetTabsOp, OpParams, SinkerSideBurnOp, SrcRef};
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};

/// How the part lies under a page, in the two frames that a place can be in:
/// the page can switch the tilted plane on or off before it is applied.
#[derive(Clone, Debug)]
pub struct PagePlaces {
    /// The frame of the stored operation.
    frame: Frame,
    /// `None`: a DXF profile with no face to lie on.
    upright: Option<Location>,
    plane: Location,
    part: Part,
    /// A new version of the part has the pose of the old one, and nothing says
    /// where a place went in it (#8811).
    shapes: Shapes,
}

/// What a page can change of the places: the source and the parameters.
pub struct PageSide<'a> {
    pub src: &'a mut SrcRef,
    pub params: &'a mut OpParams,
}

impl PagePlaces {
    #[must_use]
    pub fn of(world: &World, op: &Operation) -> Self {
        Self::with(world, op, bodies::part_of(world, op, op.setup.as_deref()))
    }

    fn with(world: &World, op: &Operation, part: Part) -> Self {
        Self { frame: Frame::of(world, op), upright: upright_pose(world, op, &part), plane: plane_pose(world, &part), part, shapes: Shapes::of(world, op) }
    }

    fn now(&self, world: &World, op: &Operation) -> Self {
        Self::with(world, op, bodies::part_now(world, op, &self.part))
    }

    /// Whether the page has a place that `base` does not have, or has not.
    #[must_use]
    pub fn pending(base: &OpParams, mine: &OpParams) -> bool {
        let mut same = mine.clone();
        take_places(&mut same, base);
        same != *mine
    }

    /// Whether the part lies in another way under `op` now, or has another shape.
    #[must_use]
    pub fn moved(&self, world: &World, op: &Operation) -> bool {
        let now = self.now(world, op);
        self.upright != now.upright || self.plane != now.plane || self.shapes.changed(world)
    }

    /// How the places of `p` moved, each in its own frame.
    fn delta(&self, now: &Self, p: &OpParams) -> Option<Location> {
        let (from, to) = if p.tilt().is_some() { (self.plane, now.plane) } else { self.upright.zip(now.upright)? };
        Some(if from == to { Location::default() } else { compose(to, inverse(from)) })
    }

    /// Move both sides of the edit to where the part lies now: the operation
    /// that the page was read from (`base`), and the page (`mine`). `op` is the
    /// stored operation now, which its command carried. True when a pending
    /// place cannot follow: the page then has the stored one.
    #[must_use]
    pub fn follow(&self, world: &World, op: &Operation, base: PageSide, mine: PageSide) -> bool {
        let stored = &op.params;
        // Another kind of operation: the merge drops the edits by itself.
        if !self.moved(world, op) || mine.params.kind() != stored.kind() || base.params.kind() != stored.kind() {
            return false;
        }
        // A page that changed no place shows the stored ones.
        if !Self::pending(base.params, mine.params) {
            take_places(mine.params, stored);
            take_places(base.params, stored);
            return false;
        }
        // With another body on one of the sides, another shape, or another frame
        // of the stored operation, nothing says how the places get there.
        let now = self.now(world, op);
        if *mine.src == *base.src && now.part == self.part && now.frame == self.frame && !self.shapes.changed(world)
            && let Some((to_mine, to_base)) = self.delta(&now, mine.params).zip(self.delta(&now, base.params))
        {
            // Both sides whole, or none: never half of the places that moved,
            // also where the other half is on good holes there.
            let carried = |p: &OpParams, delta: Location| {
                let mut p = p.clone();
                if delta == Location::default() {
                    return Some(p);
                }
                let whole = Recognised::before(world, op, &p, delta).carry(&mut p, delta) && carry_points(&mut p, delta).is_ok();
                onto_stored(&mut p, stored);
                whole.then_some(p)
            };
            if let (Some(a), Some(b)) = (carried(mine.params, to_mine), carried(base.params, to_base)) {
                (*mine.params, *base.params) = (a, b);
                return false;
            }
        } else {
            mine.src.clone_from(&op.src);
            base.src.clone_from(&op.src);
        }
        take_places(mine.params, stored);
        take_places(base.params, stored);
        true
    }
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
