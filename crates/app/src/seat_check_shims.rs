//! What lifts the part between the jaws of a vise (#8305, `seat_check`): a pair
//! of parallels, or a block under it. The part lies on the highest ones.
//! Provenance: our own geometry over `vise_grip`; a block in place of parallels
//! is plain shop practice.

use super::{Scene, Steel};
use crate::accessory::Accessory;
use crate::geometry::{Point3, quat_rotate_point};
use crate::held_stock::{Foot, Held, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// Parallels or a block between the jaws of a vise.
pub(super) struct Shim<'a> {
    pub(super) steel: &'a Steel,
    pub(super) height: f64,
    /// How far it stands over the vise floor.
    pub(super) over: f64,
    /// How far one of its bars, or one face of it, stands in a jaw of the
    /// vise, mm; 0.0 when none does (#9447, #9674).
    pub(super) jaw: f64,
    /// Does the part stand over it? Bars always do; a block says yes only
    /// when stock stands over its footprint (#9674).
    pub(super) carries: bool,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    /// `along`: do they run along the jaws?
    Bars { rails: Rails, spacing: f64, along: bool },
    Block { plan: Plan, foot: Foot },
}

impl Shim<'_> {
    /// Where the part lies on it, with the jaws of the vise on `plan` at `on`.
    fn feet(&self, plan: &Plan, on: Range) -> Vec<(Plan, Foot)> {
        match &self.kind {
            Kind::Bars { rails, .. } => rails.feet(on).iter().map(|f| (*plan, *f)).collect(),
            Kind::Block { plan, foot } => vec![(*plan, *foot)],
        }
    }

    /// Bars that run across the jaws.
    pub(super) fn across(&self) -> bool {
        matches!(self.kind, Kind::Bars { along: false, .. })
    }

    /// "the block 'B' is 2.000 mm off its floor"
    pub(super) fn off_the_floor(&self) -> String {
        let are = if matches!(self.kind, Kind::Bars { .. }) { "are" } else { "is" };
        format!("the {} '{}' {are} {:.3} mm off its floor", self.word(), self.steel.name, self.over.abs())
    }

    pub(super) fn word(&self) -> &'static str {
        if matches!(self.kind, Kind::Bars { .. }) { "parallels" } else { "block" }
    }

    /// Its sizes, for the word that the part hangs.
    pub(super) fn sizes(&self) -> [f64; 4] {
        match &self.kind {
            Kind::Bars { rails, spacing, .. } => [self.height, *spacing, rails.thickness, rails.length],
            Kind::Block { foot, .. } => [self.height, 0.0, foot.1.1 - foot.1.0, foot.0.1 - foot.0.0],
        }
    }
}

/// The parallels between the jaws of the vise `v` that stands on `plan`, and
/// the blocks there with the part over them.
///
/// A pair counts while any of its span stands between the jaws (#9447): its
/// middle can be on a jaw face or past it, and a bar still stands in the vise
/// then. `jaw` tells how far one of its bars stands in a jaw of the vise.
///
/// A block counts by its footprint (#9674), as a pair counts by its span: it
/// stays only while stock stands over it, or it stands in the steel of a jaw.
/// One that only stands in a jaw says nothing of the height of the part.
pub(super) fn between<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Shim<'a>> {
    let jaws = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let own = Plan::of(&o.at);
            let (along, across) = plan.local(o.at.pos.x, o.at.pos.y);
            let (height, length, kind, jaw, stands, carries) = match *o.def.accessory.as_ref()? {
                Accessory::Parallels { height, thickness, length, spacing } => {
                    let rails = Rails { thickness, length, along };
                    // The outer faces of its bars, and how far they reach past
                    // a jaw face: the steel of a jaw is where a bar cannot stand.
                    let half = 0.5 * (spacing + 2.0 * thickness);
                    let (lo, hi) = (across - half, across + half);
                    let deep = (jaws.0 - lo).max(hi - jaws.1);
                    let jaw = if deep > TOL && lo < jaws.1 && hi > jaws.0 { deep } else { 0.0 };
                    (height, length, Kind::Bars { rails, spacing, along: own.is_some_and(|q| q.parallel_to(plan)) }, jaw, lo < jaws.1 && hi > jaws.0, true)
                }
                Accessory::Block { length, width, height } => {
                    let (own_plan, foot) = (own?, (around(0.0, length), around(0.0, width)));
                    // #9674: the place of a block is read by its footprint, as
                    // the bars of a pair are read (#9447): the steel of a jaw
                    // is where a block cannot stand. The place is read before
                    // anything drops the block.
                    let spans = foot_spans(o, foot, plan);
                    let (lo, hi) = (spans[1].0, spans[1].1);
                    let (deep_lo, deep_hi) = (jaws.0 - lo, hi - jaws.1);
                    // The steel of a jaw goes jaw_body_depth behind its face:
                    // a block past that stands beyond the vise, and no finding
                    // of the vise names it.
                    let in_steel = if deep_lo >= deep_hi {
                        deep_lo > TOL && lo >= jaws.0 - p.jaw_body_depth
                    } else {
                        deep_hi > TOL && hi <= jaws.1 + p.jaw_body_depth
                    };
                    let jaw = if in_steel { deep_lo.max(deep_hi) } else { 0.0 };
                    let carries = s.held.heights(&own_plan, foot).is_some();
                    if !in_steel && !carries {
                        return None;
                    }
                    let stands = in_steel || (lo < jaws.1 && hi > jaws.0);
                    (height, length, Kind::Block { plan: own_plan, foot }, jaw, stands, carries)
                }
                _ => return None,
            };
            let inside = stands && along.abs() < 0.5 * (p.width + length);
            let over = o.at.pos.z - v.at.pos.z;
            // Under the vise, or over the part, they are not in it.
            let level = over > -p.base_height && over < p.jaw_height + (s.all.max.z - s.all.min.z);
            (inside && level).then_some(Shim { steel: o, height, over, jaw, carries, kind })
        })
        .collect()
}

/// The spans of a block's footprint in the plan of the vise, from the four
/// corners of the box turned with it. Only an upright block reaches here: a
/// tilted one has no plan, and `between` drops it (#9674).
fn foot_spans(o: &Steel, foot: Foot, plan: &Plan) -> [Range; 2] {
    let at = &o.at;
    let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 2];
    for k in 0..4 {
        let pick = |bit: i32, r: Range| if k & bit == 0 { r.0 } else { r.1 };
        let corner = Point3::new(pick(1, foot.0), pick(2, foot.1), 0.0);
        let d = quat_rotate_point(at.rot, corner);
        let (along, across) = plan.local(at.pos.x + d.x, at.pos.y + d.y);
        for (r, v) in out.iter_mut().zip([along, across]) {
            *r = (r.0.min(v), r.1.max(v));
        }
    }
    out
}

/// The highest ones that carry the part: the part lies on these. A block that
/// only stands in a jaw of the vise carries nothing, and it says nothing of
/// the height at which the part lies (#9674).
pub(super) fn highest<'s, 'a>(all: &'s [Shim<'a>]) -> Vec<&'s Shim<'a>> {
    let top = all.iter().filter(|t| t.carries).map(|t| t.height).fold(0.0, f64::max);
    all.iter().filter(|t| t.carries && top - t.height <= TOL).collect()
}

/// The lowest Z of the part over `on_top`, with the jaws at `on`.
pub(super) fn lowest(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range) -> Option<f64> {
    on_top.iter().flat_map(|t| t.feet(plan, on)).filter_map(|(q, f)| h.heights(&q, f)).map(|r| r.0).reduce(f64::min)
}

/// Does the part lie flat on `on_top`, and on `also` at the same time?
///
/// # Errors
/// It does not reach over both parallels, or it tips.
pub(super) fn seat(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range, also: &[(Plan, Foot)]) -> Result<f64, String> {
    if on_top.iter().any(|t| t.across()) {
        return Err("the parallels do not run along the jaws: place them again".into());
    }
    let feet = |skip: usize| on_top.iter().enumerate().filter(move |(k, _)| *k != skip).flat_map(|(_, t)| t.feet(plan, on));
    for (k, t) in on_top.iter().enumerate() {
        if let Kind::Bars { rails, .. } = &t.kind {
            let more: Vec<(Plan, Foot)> = feet(k).chain(also.iter().copied()).collect();
            return rails.seat(h, plan, on, &more);
        }
    }
    let low = lowest(h, on_top, plan, on).ok_or("nothing of the part stands over the block")?;
    vise_grip::flat(h, low, feet(usize::MAX).chain(also.iter().copied()).collect())
}
