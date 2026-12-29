//! The placed built-in vises of a setup, with the parallels or blocks in them, against
//! the machined stock (#8305, `seat_check`).
//! Provenance: our own geometry over `vise_grip` and the vise frame.

use std::f64::consts::FRAC_PI_2;

use super::edge::{on_an_edge, DOVETAIL};
use super::shims::{self, Kind, Shim};
use super::{Finding, Level, Scene, Steel, Step};
use crate::accessory::Accessory;
use crate::geometry::{Point3, quat_from_axis_angle, quat_rotate_point};
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip::{self, Rails, around};

const SPARE: &str = "it holds nothing: no stock stands between its jaws";

/// What was seen of one vise.
struct Seen<'a> {
    steel: &'a Steel,
    /// One word per cause: a thin floor and a small grip can stand together.
    finding: Vec<Finding>,
    /// Nothing of the stock is over its jaw opening, at any height.
    spare: bool,
}

/// The findings on the vises, and the vises that have the piece. `other`: other
/// steel under the part, or a chuck. Without it, a vise at a wrong height is held.
pub(super) fn judge_all<'a>(s: &'a Scene, other: bool) -> (Vec<Finding>, Vec<&'a Steel>) {
    let mut seen: Vec<Seen> = s.tagged.iter().filter_map(|v| v.def.vise.as_ref().map(|p| judge(s, v, p))).collect();
    // A spare vise stands on the same table: it goes up with the one that
    // holds the part. Its own height says nothing when another one holds it.
    let holders: Vec<&Steel> = seen.iter().filter(|v| !v.spare).map(|v| v.steel).collect();
    // At the setup's own stock a vise that lost it is held by `seat_check_beside`.
    let own = s.held.is_own();
    if !holders.is_empty() || (own && other) {
        let mut spare: Vec<&Steel> = Vec::new();
        seen.retain_mut(|v| {
            if v.spare {
                spare.push(v.steel);
            }
            !v.spare
        });
        let mut notes: Vec<Finding> = spare.iter().map(|v| super::note(s, v, SPARE)).collect();
        for v in &mut seen {
            for f in v.finding.iter_mut().filter(|f| f.up != 0.0 && !f.steps.is_empty()) {
                for o in spare.iter().filter(|o| (o.at.pos.z - v.steel.at.pos.z).abs() <= TOL) {
                    let mut to = o.at;
                    to.pos.z += f.up;
                    f.steps.push(Step::Move(o.name.clone(), to));
                }
            }
        }
        notes.extend(seen.into_iter().flat_map(|v| v.finding));
        return (notes, holders);
    }
    if own {
        return (seen.into_iter().flat_map(|v| v.finding).collect(), holders);
    }
    // No vise has the part: other steel must hold it, or each of these is held.
    let held = !seen.is_empty() && super::alone::held(s);
    let alone = |v: Seen| {
        let level = v.finding.iter().any(|f| f.level == Level::Note);
        match (held && (level || other), level) {
            (true, _) => vec![super::note(s, v.steel, SPARE)],
            (false, true) => beside(s, v.steel).into_iter().collect(),
            (false, false) => v.finding,
        }
    };
    (seen.into_iter().flat_map(alone).collect(), holders)
}

/// The hold on vise `v` that stands beside the stock at the right height, when it is
/// the only workholding: it goes under the middle of the stock and closes on it.
fn beside(s: &Scene, v: &Steel) -> Option<Finding> {
    let p = v.def.vise.as_ref()?;
    let mut f = s.hold(&v.name);
    (f.kind, f.what) = (super::HOLDS_NOTHING, format!("{SPARE}, and nothing else holds the part"));
    if !s.held.exact() {
        f.what.push_str(&format!(" for sure: the side faces of that stock are read to {:.3} mm only", s.held.cell()));
    }
    if super::alone::soft_jaws_at_it(s) {
        f.refusal = Some("soft jaws stand at the stock, and they need the vise round them".into());
        return Some(f);
    }
    let v_at = along_the_stock(s, p, v.at).unwrap_or(v.at);
    let plan = Plan::of(&v_at)?;
    let mid = middle(s, &plan);
    let floor = v.at.pos.z;
    match s.held.faces(&plan, (floor, floor + vise_grip::jaw_reach(p)), around(mid.0, p.jaw_width)) {
        Ok(Some(on)) => {
            let (closed, mut at) = vise_grip::closed_on(p, &plan, &v_at, on);
            let (dx, dy) = (plan.world(mid.0, 0.0), plan.world(0.0, 0.0));
            (at.pos.x, at.pos.y) = (at.pos.x + dx.0 - dy.0, at.pos.y + dx.1 - dy.1);
            if (closed.opening - p.opening).abs() > TOL {
                f.opening = Some((p.opening, closed.opening));
            }
            f.refusal = closed.check().err();
            f.steps = vec![Step::Vise(v.name.clone(), Box::new(closed)), Step::Move(v.name.clone(), at)];
        }
        Ok(None) => f.refusal = Some("its jaws do not reach the stock at this height".into()),
        Err(why) => f.refusal = Some(why),
    }
    Some(f)
}

/// The middle of the stock, in the frame of `plan`.
fn middle(s: &Scene, plan: &Plan) -> (f64, f64) {
    plan.local(0.5 * (s.all.min.x + s.all.max.x), 0.5 * (s.all.min.y + s.all.max.y))
}

/// `at`, turned to the nearest quarter turn when the stock has no side along the jaws
/// as they are: a corner of it would stand in them.
fn along_the_stock(s: &Scene, p: &ViseParams, at: Location) -> Option<Location> {
    let plan = Plan::of(&at)?;
    let x = quat_rotate_point(at.rot, Point3::new(1.0, 0.0, 0.0));
    let quarter = (x.y.atan2(x.x) / FRAC_PI_2).round() * FRAC_PI_2;
    let z = (at.pos.z, at.pos.z + vise_grip::jaw_reach(p));
    let side = s.held.outline(&plan, z, around(middle(s, &plan).0, p.jaw_width)).ok()?;
    let (lo, hi) = side.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, f| (o.0.min(f.1), o.1.max(f.1)));
    if hi - lo <= s.held.tol {
        return Some(at);
    }
    Some(Location { rot: quat_from_axis_angle(2, quarter), ..at })
}

/// The floors of the other vises that have the piece between their jaws: the
/// part lies on all of them.
fn floors(s: &Scene, but: &Steel) -> Vec<(Plan, Foot)> {
    let others = s.tagged.iter().filter(|o| o.name != but.name);
    others
        .filter_map(|o| {
            let (p, plan) = (o.def.vise.as_ref()?, Plan::of(&o.at)?);
            let foot = (around(0.0, p.width), vise_grip::jaws(p));
            s.held.heights(&plan, foot).map(|_| (plan, foot))
        })
        .collect()
}

/// How far the faces `on` stand inside the jaws at `jaws`, on each side:
/// positive when the jaw does not touch.
fn gaps(jaws: Range, on: Range) -> (f64, f64) {
    (on.0 - jaws.0, jaws.1 - on.1)
}

fn touches(g: (f64, f64), tol: f64) -> bool {
    g.0.abs() <= tol && g.1.abs() <= tol
}

/// #9489 review 2, BLOCKER 4: the length of the stock that is still between the
/// jaws, as the least of the two jaw faces. Each face reads one thin strip
/// against it, the depth of the film plus one TOL, so a wide body cannot mask
/// the small contact of a tab at a face; the judge takes the minimum of the two.
fn jaw_left(s: &Scene, plan: &Plan, z: Range, wide: Range, jaws: Range) -> Option<f64> {
    let deep = s.held.tol + TOL;
    [(jaws.0, jaws.0 + deep), (jaws.1 - deep, jaws.1)]
        .into_iter()
        .filter_map(|strip| super::grip::jaw_span(s, plan, z, wide, strip))
        .reduce(f64::min)
}

/// #9505 row 1: the height of the stock that still stands in the Z band `z` at
/// the two jaw strips, mm: the least of the two strips. [`jaw_left`] reads the
/// width of the stock at a face; a stock that lies over the jaws holds its whole
/// width where the jaws touch a sliver of its height. This reads the other side
/// of the same contact: the material the strips hold in Z, clipped to the band.
fn jaw_high(s: &Scene, plan: &Plan, z: Range, wide: Range, jaws: Range) -> Option<f64> {
    let deep = s.held.tol + TOL;
    [(jaws.0, jaws.0 + deep), (jaws.1 - deep, jaws.1)]
        .into_iter()
        .filter_map(|strip| s.held.heights(plan, (wide, strip)))
        .map(|r| (r.1.min(z.1) - r.0.max(z.0)).max(0.0))
        .reduce(f64::min)
}

/// #8587 and #9505 row 1: the grip between the jaws, the least of the width
/// [`jaw_left`] reads and the height [`jaw_high`] reads. A face that holds a
/// wide but short piece of the stock says its smaller side, so a sliver of the
/// height is said with its length (#9505). A grip-step vise reads the width
/// only: it seats the stock on the ledge of the step and grips it over the
/// depth of the step (#1274), so the band over the seat is the step itself,
/// and a small step is a full grip for those jaws (#8461, also below 1 mm).
/// A read that fills the whole band says nothing either: the strips then hold
/// the stock over the full reach of the jaws, and a straight side gripped over
/// the whole height of the jaws is a full grip (#8461), also for a low vise
/// whose band is its own small height. Only a read the stock cuts below the
/// band — the sliver of row 1 — says a height.
fn jaw_grip(s: &Scene, plan: &Plan, z: Range, wide: Range, jaws: Range, p: &ViseParams) -> Option<f64> {
    let step = matches!(&p.style, ViseStyle::SelfCentering(sc) if sc.has_grip());
    let full = (z.1 - z.0) - s.held.tol;
    let high = if step { None } else { jaw_high(s, plan, z, wide, jaws).filter(|h| *h < full) };
    match (jaw_left(s, plan, z, wide, jaws), high) {
        (Some(left), Some(h)) => Some(left.min(h)),
        (left, h) => left.or(h),
    }
}

fn judge<'a>(s: &Scene, v: &'a Steel, p: &ViseParams) -> Seen<'a> {
    let seen = |finding, spare| Seen { steel: v, finding, spare };
    let mut f = s.hold(&v.name);
    let Some(plan) = Plan::of(&v.at) else {
        f.what = "its seat cannot be judged: it is tilted".into();
        f.refusal = Some("stand it upright, or give the setup its own stock".into());
        return seen(vec![s.unjudged(f)], false);
    };
    let (jaws, reach, floor, wide) = (vise_grip::jaws(p), vise_grip::jaw_reach(p), v.at.pos.z, around(0.0, p.jaw_width));
    let unread = |mut f: Finding, why: String| {
        f.what = format!("its seat cannot be judged: {why}");
        s.unjudged(f)
    };
    // In plan view, over the whole height: jaws that end under the stock
    // still grip it once it lies down on the floor.
    match s.held.faces(&plan, (s.all.min.z, s.all.max.z), wide) {
        Ok(Some(on)) if on.1.min(jaws.1) - on.0.max(jaws.0) > TOL => {}
        Ok(_) => {
            let up = s.all.min.z - floor;
            if up.abs() <= s.held.tol {
                return seen(vec![super::note(s, v, SPARE)], true);
            }
            f.what = format!("no stock stands between its jaws, and its floor is {:.3} mm {} the stock", up.abs(), if up > 0.0 { "under" } else { "over the lowest face of" });
            f.up = up;
            let mut to = v.at;
            to.pos.z += up;
            f.steps.push(Step::Move(v.name.clone(), to));
            return seen(vec![f], true);
        }
        Err(why) => return seen(vec![unread(f, why)], false),
    }

    let soft = super::soft::in_the_jaws(s, v, p, &plan);
    let shims = super::soft::shims_between(s, v, p, &plan, &soft);
    let on_top = shims::highest(&shims);
    if !soft.is_empty() {
        return seen(super::soft::judge(s, v, p, &plan, shims, &soft).into_iter().collect(), false);
    }
    let under = on_top.first().map_or(0.0, |t| t.height);
    // Where the vise floor goes: the part comes down on the floor or on the
    // parallels, and what then stands between the jaws can be another section.
    let mut to = s.held.heights(&plan, (around(0.0, p.width), ALL)).map_or(s.all.min.z, |r| r.0) - under;
    let mut on = jaws;
    for _ in 0..3 {
        on = match s.held.faces(&plan, (to, to + reach), wide) {
            Ok(Some(on)) => on,
            Ok(None) => {
                f.what = format!("its jaws do not reach {}", s.held.words());
                f.refusal = Some("the part stands higher than the jaws on what lies between them".into());
                return seen(vec![f], false);
            }
            Err(why) => return seen(vec![unread(f, why)], false),
        };
        let low = if on_top.is_empty() {
            s.held.heights(&plan, (around(0.0, p.width), on)).map(|r| r.0)
        } else {
            shims::lowest(&s.held, &on_top, &plan, on)
        };
        to = low.unwrap_or(s.all.min.z) - under;
    }
    let up = to - floor;
    let side = gaps(jaws, on);
    let loose: Vec<&Shim> = shims.iter().filter(|t| t.over.abs() > TOL || t.across()).collect();
    // #9447: a pair whose bar stands in a jaw steel cannot carry the part
    // where it is. It is a hold, and the text names the pair.
    let in_jaw: Vec<(&Shim, f64)> = shims.iter().filter(|t| t.jaw > TOL).map(|t| (t, t.jaw)).collect();
    let tol = s.held.tol;
    if up.abs() <= tol && touches(side, tol) && loose.is_empty() && in_jaw.is_empty() {
        let lip = matches!(&p.style, ViseStyle::SelfCentering(sc) if sc.lip_height > 0.0);
        // The flanks slope away from a lip: that can be its grip, or a floor.
        let thin = on_an_edge(s, &plan, (to, to + reach), wide, on).map(|what| if lip { format!("{what}. {DOVETAIL}") } else { what });
        let mut found: Vec<Finding> = thin.and_then(|what| super::unless_seen(s.unchecked(&v.name, what), s.word.as_ref(), v)).into_iter().collect();
        // #8587: the length of the stock that is still between the jaws: the
        // least of the two jaw faces, each read as the sum of the runs of the
        // material in one thin strip against it, never the outermost faces of
        // the section (#9489 review 2, BLOCKER 2 and BLOCKER 4), and the least
        // of it with the height the jaws hold of the stock (#9505 row 1). The
        // thin-floor word above already names the length of the steel the jaws
        // hold, with its way out; the small grip would say the same number
        // again, so it stands only where no word was said.
        if found.is_empty() && let Some(left) = jaw_grip(s, &plan, (to, to + reach), wide, jaws, p) {
            found.extend(super::grip_word::small(s, &v.name, left, "between its jaws"));
        }
        return seen(found, false);
    }

    let mut what = Vec::new();
    if up.abs() > tol {
        let on_what = on_top.first().map_or("its floor".to_owned(), |t| format!("the {} on its floor", t.word()));
        what.push(if up > 0.0 {
            format!("{} starts {up:.3} mm over {on_what}", s.held.words())
        } else {
            format!("{} reaches {:.3} mm under the top of {on_what}", s.held.words(), -up)
        });
    }
    for t in &loose {
        what.push(if t.across() {
            format!("the parallels '{}' do not run along its jaws", t.steel.name)
        } else {
            t.off_the_floor()
        });
    }
    for (t, deep) in &in_jaw {
        what.push(format!("the parallels '{}' stand {deep:.3} mm in a jaw", t.steel.name));
    }
    let (off, into) = (side.0.max(side.1), -side.0.min(side.1));
    if off > tol {
        what.push(format!("a jaw stands {off:.3} mm off the stock"));
    }
    if into > tol {
        what.push(format!("a jaw stands {into:.3} mm in the stock"));
    }
    f.what = what.join(", ");
    f.up = if up.abs() > tol { up } else { 0.0 };

    // The word that the part hangs: a gap under it, and jaws that touch it
    // where they stand now.
    let now = s.held.faces(&plan, (floor, floor + reach), wide).ok().flatten();
    // A pair in a jaw is never covered by the word that the part hangs: the
    // hold on the pair stands whatever the user says of the height (#9447).
    if up > tol && loose.is_empty() && in_jaw.is_empty() && let Some(now) = now.filter(|n| touches(gaps(jaws, *n), tol)) {
        let mut key = vec![now.0, now.1, reach, p.opening, p.jaw_width, under];
        key.extend(shims.iter().flat_map(Shim::sizes));
        let steel: Vec<&Steel> = std::iter::once(v).chain(shims.iter().map(|t| t.steel)).collect();
        f.hang = Some(s.hang(key, &steel));
    }
    steps::build(&mut f, v, p, &plan, &shims, on, (to, touches(side, tol)));
    let seat = if on_top.is_empty() {
        vise_grip::floor_seat(&s.held, p, &plan, 0.0, on, &floors(s, v))
    } else {
        shims::seat(&s.held, &on_top, &plan, on, &floors(s, v))
    };
    if let Err(why) = seat {
        f.refusal = Some(why);
    }
    // #8587: a small grip is said even where the user's word holds the post back
    // (#9489 review 2, BLOCKER 3, as the chuck judge does): the jaws still touch
    // the stock where they stand now, and the grip between them is read at that
    // band.
    let said = s.unless_said(f, v);
    let quiet = said.is_none();
    let mut out: Vec<Finding> = said.into_iter().collect();
    if quiet && now.is_some_and(|n| touches(gaps(jaws, n), tol))
        && let Some(left) = jaw_grip(s, &plan, (floor, floor + reach), wide, jaws, p) {
        out.extend(super::grip_word::small(s, &v.name, left, "between its jaws"));
    }
    seen(out, false)
}

#[path = "seat_check_vise_steps.rs"]
mod steps;
