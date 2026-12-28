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
    /// How far its bottom stands over the vise floor: the origin of a pair of
    /// parallels, the real Z span bottom of a block (#9669 review, BLOCKER 1).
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
    /// `plan`: none when the block stands tilted, with no upright plan of its
    /// own; its eight corners still read its place (#9669 review).
    Block { plan: Option<Plan>, foot: Foot },
}

impl Shim<'_> {
    /// Where the part lies on it, with the jaws of the vise on `plan` at `on`.
    fn feet(&self, plan: &Plan, on: Range) -> Vec<(Plan, Foot)> {
        match &self.kind {
            Kind::Bars { rails, .. } => rails.feet(on).iter().map(|f| (*plan, *f)).collect(),
            // A tilted block keeps no feet in the vise plan: it carries nothing
            // (#9669 review, BLOCKER 2).
            Kind::Block { plan, foot } => plan.iter().map(|q| (*q, *foot)).collect(),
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
/// the blocks there. `jaw_top` is the top of the steel that can meet a block,
/// over the vise floor: the vise's own jaw, or the top of a soft jaw where the
/// caller has them (#9733).
///
/// A pair counts while any of its span stands between the jaws (#9447): its
/// middle can be on a jaw face or past it, and a bar still stands in the vise
/// then. `jaw` tells how far one of its bars stands in a jaw of the vise.
///
/// A block counts by its footprint (#9674), as a pair counts by its span: the
/// spans of its eight corners turned with it, not its centre and not its
/// nominal length (#9669 review). It stays while its height range meets the
/// vise - the question is whether the range meets the vise, not where the
/// range starts (#9733) - and it reaches a jaw steel band, the opening, or
/// stock over its footprint. `jaw` reads how far its steel stands inside a jaw
/// band, clamped to the finite depth of the band (#9721). One that only stands
/// in a jaw says nothing of the height of the part (#9674), and the stock over
/// its footprint decides only what it carries, never what is read of its place
/// (#9669 review).
pub(super) fn between<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan, jaw_top: f64) -> Vec<Shim<'a>> {
    let jaws = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let own = Plan::of(&o.at);
            let (along, across) = plan.local(o.at.pos.x, o.at.pos.y);
            // #9669 review, BLOCKER 1: the height reading comes from the real
            // Z span of the accessory, not from its origin: an upside-down
            // block has its origin over the part while its steel stands on
            // the vise floor.
            let over = o.at.pos.z - v.at.pos.z;
            let (height, kind, jaw, inside, zsel, carries) = match *o.def.accessory.as_ref()? {
                Accessory::Parallels { height, thickness, length, spacing } => {
                    let rails = Rails { thickness, length, along };
                    // The outer faces of its bars, and how far they reach past
                    // a jaw face: the steel of a jaw is where a bar cannot stand.
                    let half = 0.5 * (spacing + 2.0 * thickness);
                    let (lo, hi) = (across - half, across + half);
                    let deep = (jaws.0 - lo).max(hi - jaws.1);
                    let jaw = if deep > TOL && lo < jaws.1 && hi > jaws.0 { deep } else { 0.0 };
                    let stands = lo < jaws.1 && hi > jaws.0;
                    let inside = along.abs() < 0.5 * (p.width + length) && stands;
                    // Under the vise, or over the part, they are not in it.
                    let level = over > -p.base_height && over < p.jaw_height + (s.all.max.z - s.all.min.z);
                    (height, Kind::Bars { rails, spacing, along: own.is_some_and(|q| q.parallel_to(plan)) }, jaw, inside && level, over, true)
                }
                Accessory::Block { length, width, height } => {
                    let foot = (around(0.0, length), around(0.0, width));
                    // #9674: the place of a block is read by its footprint, as
                    // the bars of a pair are read (#9447): the steel of a jaw
                    // is where a block cannot stand. #9669 review: the spans
                    // are the eight corners turned with the block, so a
                    // rotated block is read by its real box, and the along-jaw
                    // selection reads spans[0], not the centre and the nominal
                    // length (BLOCKER 1). A tilted block stays in the reading
                    // with no plan of its own (BLOCKER 2).
                    let spans = block_spans(o, foot, height, plan);
                    let (lo, hi) = (spans[1].0, spans[1].1);
                    let (zbot, ztop) = (spans[2].0 - v.at.pos.z, spans[2].1 - v.at.pos.z);
                    // #9721 pre-check, cause 1: the steel of a jaw is a finite
                    // band jaw_body_depth deep behind its face, and the reading
                    // is the overlap of the footprint with the band, clamped to
                    // it: a block that only straddles the back face says how
                    // far it stands in, not how far its far edge reaches.
                    let into = |a: f64, b: f64| (b.min(hi) - a.max(lo)).max(0.0);
                    let (deep_lo, deep_hi) = (into(jaws.0 - p.jaw_body_depth, jaws.0), into(jaws.1, jaws.1 + p.jaw_body_depth));
                    // #9733: the selection asks whether the height range of the
                    // block meets the vise, not where the range starts: a block
                    // that stands on the table and reaches up into the vise is
                    // in it; one that is fully under it carries nothing and
                    // stays out.
                    let meets = zbot < jaw_top && ztop > TOL;
                    // The steel of the vise's own jaw is where a block cannot
                    // stand, and it is only jaw_height high: a block above it
                    // stands over the vise, not in it (#9721 pre-check, cause 3).
                    let in_steel = (deep_lo > TOL || deep_hi > TOL) && zbot < p.jaw_height && ztop > TOL;
                    let stands = lo < jaws.1 && hi > jaws.0;
                    // #9721: the along-jaw gate is the width of the vise alone.
                    // The across position is one of the three readings below,
                    // not a gate of its own: a block that lies wholly past a jaw
                    // face still stands in the steel of that jaw (the
                    // back_overlap rows of the pre-check), and gating it out
                    // here would silence exactly those.
                    let inside = spans[0].0 < 0.5 * p.width && spans[0].1 > -0.5 * p.width;
                    let carries = own.is_some_and(|q| s.held.heights(&q, foot).is_some());
                    let jaw = if in_steel { deep_lo.max(deep_hi) } else { 0.0 };
                    // #9721: the block stays in the reading while it meets the
                    // vise in height and reaches a jaw steel band, the opening,
                    // or stock over its footprint (#9674).
                    let keep = inside && meets && (in_steel || stands || carries);
                    (height, Kind::Block { plan: own, foot }, jaw, keep, zbot, carries)
                }
                _ => return None,
            };
            inside.then_some(Shim { steel: o, height, over: zsel, jaw, carries, kind })
        })
        .collect()
}

/// The (along, across, Z) spans of a block's eight corners through its own
/// rotation, in the plan `plan` (#9669). The selection of what stands between
/// the jaws, the reading of its place and its height range share this one
/// rule, so a rotated block that reaches the jaws is kept whichever of the
/// three reads it, and a block that lies on its side is read by its real box.
/// The pattern is `Soft::steel_box`'s.
pub(super) fn block_spans(steel: &Steel, foot: Foot, height: f64, plan: &Plan) -> [Range; 3] {
    let at = &steel.at;
    let mut spans = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for k in 0..8 {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, foot.0.0, foot.0.1), pick(2, foot.1.0, foot.1.1), pick(4, 0.0, height));
        let d = quat_rotate_point(at.rot, corner);
        let (along, across) = plan.local(at.pos.x + d.x, at.pos.y + d.y);
        for (r, v) in spans.iter_mut().zip([along, across, at.pos.z + d.z]) {
            *r = (r.0.min(v), r.1.max(v));
        }
    }
    spans
}

/// The highest ones that carry the part: the part lies on these. A block that
/// only stands in a jaw of the vise carries nothing, and it says nothing of
/// the height at which the part lies (#9674, #9721).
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