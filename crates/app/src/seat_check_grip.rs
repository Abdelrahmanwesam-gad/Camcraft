//! The small grip of #8587: how much stock a fixture still holds, read from the
//! stock's own geometry in the fixture's own frame and its contact Z band (#9489
//! review, Class A). Provenance: our own design over the faces and heights of
//! `held_stock`, with the fixture figures of `accessory::chuck` and `vise_grip`.

use super::{Finding, Level, Scene, finding};
use crate::accessory::{Accessory, chuck};
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::schema::Location;
use crate::vise_grip::around;

/// #8587: a grip that is still in the stock but at most this small, mm, gets the
/// warning that names its length. Above it the grip is taken as it is.
pub(super) const SMALL_GRIP: f64 = 1.0;
/// The kind of a grip too small to hold the part.
pub(super) const GRIP_SMALL: &str = "fixture_grip_small";

/// #8587: the warning for a small grip. `left` mm of the stock is still `in_the`
/// it; it is said when `left` is positive and at most [`SMALL_GRIP`], so that no
/// positive grip length falls into a silent dead band (#9489 review, Class B).
pub(super) fn small(s: &Scene, fixture: &str, left: f64, in_the: &str) -> Option<Finding> {
    (left > 0.0 && left <= SMALL_GRIP).then(|| {
        finding(fixture, &s.setup, &s.held.from, Level::Unchecked, GRIP_SMALL, format!("only {left:.3} mm of the stock is still {in_the}: the grip is too small to hold the part"))
    })
}

/// The frame turned a quarter from `plan`: its along is `plan`'s across, and its
/// across is `plan`'s along run the other way.
fn turned_of(plan: &Plan) -> Option<Plan> {
    Plan::through(plan.world(0.0, 0.0), plan.world(0.0, 1.0))
}

/// The length of the stock between the jaws of the frame `plan` at the heights
/// `z`: the stock's extent along `plan` where it stands within the jaws' across
/// band, read from the stock's own faces (#9489 review, Class A).
pub(super) fn jaw_span(s: &Scene, plan: &Plan, z: Range, across: Range) -> Option<Range> {
    let on = s.held.faces(&turned_of(plan)?, z, across).ok()??;
    Some((-on.1, -on.0))
}

/// The stock's extent along and across `plan` at the contact band around `z`,
/// read from the stock's own faces (#9489 review, Class A).
pub(super) fn spans_at(s: &Scene, plan: &Plan, z: f64) -> Option<(Range, Range)> {
    let band = (z - s.held.tol, z + s.held.tol + 4.0 * TOL);
    let across = s.held.faces(plan, band, ALL).ok()??;
    let on = s.held.faces(&turned_of(plan)?, band, ALL).ok()??;
    Some(((-on.1, -on.0), across))
}

/// How much of the piece still lies on the feet of a top at the height `top_z`,
/// mm: the largest overlap of one foot, read from the stock's own faces in the
/// band of the contact. A foot that lies wholly within the stock across reports
/// the overlap along; a stock that lies wholly within a foot along reports the
/// overlap across; else the smaller of the two (#9489 review, SHOULD-FIX 1).
pub(super) fn on_feet(s: &Scene, plan: &Plan, top_z: f64, feet: &[Foot]) -> f64 {
    let Some((su, sv)) = spans_at(s, plan, top_z) else { return 0.0 };
    let touch = |stock: Range, foot: Range| (stock.1.min(foot.1) - stock.0.max(foot.0)).max(0.0);
    feet.iter()
        .map(|f| {
            let (ou, ov) = (touch(su, f.0), touch(sv, f.1));
            if ov >= f.1.1 - f.1.0 - s.held.tol {
                ou
            } else if ou >= su.1 - su.0 - s.held.tol {
                ov
            } else {
                ou.min(ov)
            }
        })
        .fold(0.0, f64::max)
}

/// The length of the stock still in the jaws of chuck `a` at `at`, over the
/// heights from `low` up: the smallest of the per-jaw grips, each read from the
/// stock's own heights in a strip at the wall of the bore (#9489 review, Class A).
pub(super) fn chuck_span(s: &Scene, a: &Accessory, at: &Location, low: f64) -> Option<f64> {
    let deep = chuck::hold_length(a)?;
    let own = Plan::of(at)?;
    let (jaws, wide, r) = match a {
        Accessory::ThreeJawChuck(c) => (3_u32, c.jaw_width, 0.5 * c.grip_diameter),
        Accessory::FourJawChuck(c) => (4, c.jaw_width, 0.5 * c.grip_diameter),
        // A collet closes all round.
        Accessory::ColletChuck(c) => (24, 1.0, 0.5 * c.collet_bore),
        _ => return None,
    };
    // The strip at the wall of the bore: inside the flats a round model can
    // stand, and no further out than the bore itself. Each side is one TOL
    // wide more, so the film of `inside` leaves the band from the flats to the
    // wall of the bore: a narrow jaw still reads the stock where its band
    // meets the wall.
    let strip = (r - super::other::flats_of(a) - s.held.tol, r + s.held.tol);
    let grips = (0..jaws).filter_map(|k| {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(jaws)).sin_cos();
        // The frame that has this jaw on its far side.
        let plan = Plan::through(own.world(0.0, 0.0), own.world(sin, -cos))?;
        let span = s.held.heights(&plan, (strip, around(0.0, wide)))?;
        let grip = span.1.min(low + deep) - span.0.max(low);
        (grip > 0.0).then_some(grip)
    });
    grips.reduce(f64::min)
}
