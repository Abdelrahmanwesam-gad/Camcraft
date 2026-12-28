//! The places of an open operation page follow the part as the places of the
//! stored operation do: the page and the operation that it was read from
//! belong to one lie of the part.
//! Provenance: our own turn and paste laws of the stored places (#8412).

use flecs_ecs::prelude::World;

use super::bodies::{self, Part};
use super::ground::Ground;
use super::holes::{Recognised, on_its_source, onto_stored, other_axes, owners};
use super::lays::Lays;
use super::carry_points;
use crate::geo2d::Point2;
use crate::operation::{JetTabsOp, OpParams, SinkerSideBurnOp, SrcRef, Tilt};
use crate::project::params_to_json;
use crate::schema::{Location, Operation};

/// The source on which the places of a page were made, and how each of its bodies
/// lies, in the two frames that a place can be in: the page can switch the tilted
/// plane on or off before it is applied. Each `op` here is the stored operation with that
/// source, but for [`Self::of`] and [`Self::owns`].
#[derive(Clone, Debug)]
pub struct PagePlaces {
    src: SrcRef,
    lays: Lays,
    part: Part,
    /// A new version of the part has the pose of the old one (#8811).
    ground: Ground,
}

impl PagePlaces {
    #[must_use]
    pub fn of(world: &World, op: &Operation) -> Self {
        let part = bodies::part_of(world, op, op.setup.as_deref());
        Self { src: op.src.clone(), lays: Lays::of(world, op, &part), part, ground: Ground::of(world, op) }
    }

    fn now(&self, world: &World, op: &Operation) -> Self {
        let part = bodies::part_now(world, op, &self.part);
        Self { src: op.src.clone(), lays: self.lays.now(world, op, &part), part, ground: Ground::of(world, op) }
    }

    #[must_use]
    pub fn src(&self) -> &SrcRef {
        &self.src
    }

    /// Whether the source of `op` is the same part by another name: a stock round
    /// it, or its edges. Another part that has a hole at the same place is not.
    #[must_use]
    pub fn owns(&self, world: &World, op: &Operation) -> bool {
        matches!(self.part, Part::One(_)) && bodies::part_of(world, op, op.setup.as_deref()) == self.part
    }

    /// Whether the page has a place that `base` does not have, or has not.
    #[must_use]
    pub fn pending(base: &OpParams, mine: &OpParams) -> bool {
        let mut same = mine.clone();
        take_places(&mut same, base);
        same != *mine
    }

    /// Whether a body of the source lies in another way now, or has other outlines, or the
    /// tilted plane of the stored operation is not the one of `base`.
    #[must_use]
    pub fn moved(&self, world: &World, op: &Operation, base: &OpParams) -> bool {
        let now = self.now(world, op);
        self.part != now.part || self.lays != now.lays || self.ground.differs(&now.ground) || base.tilt() != op.params.tilt()
    }

    /// The bodies on which the places of the page lie, and the one move that they
    /// made. `None`: a place is on none of them, or the bodies went apart.
    fn way(&self, now: &Self, world: &World, op: &Operation, mine: &OpParams) -> Option<(Vec<String>, Location)> {
        let (all, tilted) = (self.lays.names(), mine.tilt().is_some());
        if let Some(step) = self.lays.together(&now.lays, &all, tilted) {
            return Some((all, step));
        }
        let mut names = Vec::new();
        for p in points(mine)? {
            let under = self.ground.under(&self.lays, p);
            if under.is_empty() {
                return None;
            }
            names.extend(under.into_iter().map(str::to_owned));
        }
        let steps: Vec<_> = all.iter().filter_map(|n| Some((n.clone(), self.lays.step(&now.lays, n, tilted)?))).collect();
        names.extend(owners(world, op, mine, &steps)?);
        names.sort_unstable();
        names.dedup();
        // The user took every place off the page: nothing has to go along.
        if names.is_empty() {
            return Some((all, Location::default()));
        }
        self.lays.together(&now.lays, &names, tilted).map(|step| (names, step))
    }

    /// THE QUESTION of each pending place: does it lie on its source as it is
    /// now? `there` has the places after the carry. A body or a drawing that did
    /// not change answers yes; else each hole has to be a hole of it, and the
    /// outline nearest to each point has to be the one that was there.
    fn lies(&self, now: &Self, world: &World, op: &Operation, there: &OpParams) -> bool {
        now.part == self.part
            && (!self.ground.differs(&now.ground)
                || on_its_source(world, &Operation { params: there.clone(), ..op.clone() })
                    && points(there).is_some_and(|at| self.ground.holds(&now.ground, &now.lays, &at)))
    }

    /// Move the page (`mine`) to where its source lies now. The places of a page
    /// are one: when one of them is pending, all of them are the page's, and
    /// `base`, the operation that the page was read from, says so to the merge.
    /// The answer names the pending places that do not lie on their source any
    /// more: the page has the stored ones, and its edit makes the post wait.
    #[must_use]
    pub fn follow(&self, world: &World, op: &Operation, base: &mut OpParams, mine: &mut OpParams) -> Lost {
        let stored = &op.params;
        // Another kind of operation: the merge drops the edits by itself.
        if mine.kind() != stored.kind() || base.kind() != stored.kind() {
            return Lost::default();
        }
        let mut lost = Lost::default();
        if Self::pending(base, mine) {
            let now = self.now(world, op);
            let way = self.way(&now, world, op, mine);
            let carried = |p: &OpParams| {
                let (names, delta) = way.as_ref()?;
                let mut p = p.clone();
                if *delta != Location::default() {
                    let whole = Recognised::on(world, op, names, &p, *delta).carry(&mut p, *delta) && carry_points(&mut p, *delta).is_ok();
                    onto_stored(&mut p, stored);
                    return whole.then_some(p);
                }
                Some(p)
            };
            let read = carried(base);
            // In another plane a number is another place. A plane that went along
            // with its part is the same one.
            let same_plane = base.tilt() == stored.tilt() || read.as_ref().is_some_and(|r| near_tilt(r.tilt(), stored.tilt()));
            if let Some(there) = same_plane.then(|| carried(mine)).flatten().filter(|there| self.lies(&now, world, op, there)) {
                *mine = there;
                // The stored places went the same way: each one that the user
                // did not touch is no edit.
                match read.filter(|read| same_places(read, stored)) {
                    Some(read) => *base = read,
                    None => take_places(base, stored),
                }
                return lost;
            }
            lost = Lost::between(base, mine);
        }
        take_places(mine, stored);
        take_places(base, stored);
        lost
    }
}

/// Which pending places a page lost. Each one has a review note of its own, and
/// only the same thing answers it: an exit is no answer to a lost start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost([bool; 4]);

impl Lost {
    /// The notes, in the order of the four kinds of places.
    pub const NOTES: [&'static str; 4] = [
        "the holes that you chose on the page do not lie on the part any more and were dropped: pick them again, or check the stored ones and confirm the review",
        "the start point that you picked on the page does not lie on the part any more and was dropped: pick it again, or check the start and confirm the review",
        "the exit point that you picked on the page does not lie on the part any more and was dropped: pick it again, or check the exit and confirm the review",
        "the points or tabs that you gave on the page do not lie on the part any more and were dropped: give them again, or check them and confirm the review",
    ];

    /// The kinds of places that `mine` has in another way than `base`.
    #[must_use]
    pub fn between(base: &OpParams, mine: &OpParams) -> Self {
        let (x, y) = (base.path_picks(), mine.path_picks());
        let mut rest = mine.clone();
        take_holes(&mut rest, base);
        let holes = rest != *mine;
        if let Some(picks) = rest.path_picks_mut() {
            (picks.start, picks.exit) = (x.start.clone(), x.exit.clone());
        }
        Self([holes, x.start != y.start, x.exit != y.exit, PagePlaces::pending(base, &rest)])
    }

    /// The kinds that `mine` picks anew: an answer to a lost one.
    #[must_use]
    pub fn again(base: &OpParams, mine: &OpParams) -> Self {
        let Self([_, start, exit, rest]) = Self::between(base, mine);
        Self([other_axes(base, mine), start, exit, rest])
    }

    #[must_use]
    pub fn any(self) -> bool {
        self.0.contains(&true)
    }

    /// Whether a place that is no hole is one of them.
    pub(super) fn beside_holes(self) -> bool {
        self.0[1..].contains(&true)
    }

    /// These, and the ones of `more`.
    #[must_use]
    pub fn and(self, more: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] || more.0[i]))
    }

    /// Without the ones that were given again.
    #[must_use]
    pub fn without(self, again: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] && !again.0[i]))
    }

    pub(super) fn notes(self) -> impl Iterator<Item = &'static str> {
        Self::NOTES.into_iter().zip(self.0).filter_map(|(note, lost)| lost.then_some(note))
    }
}

/// The points that lie on an outline, or beside one. `None`: a place that is no
/// point of the upright plane.
pub(super) fn points(p: &OpParams) -> Option<Vec<Point2>> {
    let picks = p.path_picks();
    let mut at: Vec<Point2> = picks.start.iter().chain(&picks.exit).chain(&picks.tabs).map(|pick| pick.xy).collect();
    let mut add = |more: &[[f64; 2]]| at.extend(more.iter().map(|p| Point2::new(p[0], p[1])));
    let sheet = match p {
        OpParams::Circular { center, .. } => {
            add(&[[center.x, center.y]]);
            None
        }
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => {
            add(&[[a.x, a.y], [b.x, b.y]]);
            None
        }
        OpParams::SlotUndercut(s) => {
            add(&[[s.a.x, s.a.y], [s.b.x, s.b.y]]);
            None
        }
        OpParams::Trace { edge: Some(e), .. } => {
            add(e.keep.as_ref().map_or(&[], |k| k.as_slice()));
            None
        }
        OpParams::WireContour(w) => {
            add(w.tabs.as_ref().map_or(&[], |t| t.at.as_slice()));
            let pairs = w.four_axis.iter().flat_map(|f| &f.sync).flat_map(|s| [s.upper, s.lower]).flatten();
            add(&pairs.collect::<Vec<_>>());
            None
        }
        OpParams::PlasmaProfile(o) => Some((&o.tabs, &o.rules.actions)),
        OpParams::LaserProfile(o) => Some((&o.tabs, &o.rules.actions)),
        OpParams::WaterjetProfile(o) => Some((&o.tabs, &o.rules.actions)),
        OpParams::Probe { .. } | OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) | OpParams::RotaryGuided { axial_window: Some(_), .. } => return None,
        OpParams::Pocket { corner_relief, .. } | OpParams::Offset2D { corner_relief, .. } | OpParams::Adaptive2D { corner_relief, .. }
            if !corner_relief.overrides.is_empty() => return None,
        _ => None,
    };
    if let Some((tabs, actions)) = sheet {
        add(&actions.iter().map(|a| [a.at.x, a.at.y]).collect::<Vec<_>>());
        if let Some(t) = tabs {
            add(&t.at);
            add(&t.suppress);
            add(&t.overrides.iter().map(|o| o.near).collect::<Vec<_>>());
        }
    }
    let typed = p.links().is_some_and(|l| l.approach.typed_hole.is_some());
    (p.tilt().is_none() && !typed).then_some(at)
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
pub(super) fn take_places(p: &mut OpParams, now: &OpParams) {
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
