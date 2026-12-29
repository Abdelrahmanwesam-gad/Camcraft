//! The grip of a chuck, read from the jaws of the bore: the stock that stands in
//! the window of each jaw at the wall of the bore (#8587; split from
//! `seat_check_grip` along the domain seam: the chuck jaws read a window at the
//! bore wall, the foot and jaw reads of `grip` read a contact Z band).
//! Provenance: our own design over the exact point reads of `held_stock` and the
//! fixture figures of `accessory::chuck` (#9489 review 2, SHOULD-FIX 1).

use super::Scene;
use crate::accessory::{Accessory, chuck};
use crate::held_stock::{Plan, TOL};
use crate::schema::Location;
use crate::vise_grip::around;

/// The length of the stock still in the jaws of chuck `a` at `at`, over the
/// heights from `low` up: the smallest of the per-jaw grips. Each grip is the
/// sum of the pieces of the stock that stand in the window of the jaws at the
/// wall of the bore, read by one exact point ray (#9489 review 2, SHOULD-FIX 1):
/// a groove between the pieces is no hold. Where the ray cannot be read, the
/// older heights read stands.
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
    // #9489 review 2, BLOCKER 1 (B2): the ray stands at the inner acceptance
    // bound of the strip, not at its middle; the middle falls into the air
    // inside a small bar when the flats of the model are under half the film.
    // B1: each jaw reads at its true radial vector, the first jaw at +x.
    let ray = r - super::other::flats_of(a).max(s.held.tol) - 0.5 * TOL;
    let grips = (0..jaws).filter_map(|k| {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(jaws)).sin_cos();
        let (x, y) = own.world(ray * cos, ray * sin);
        let grip = if let Ok(spans) = s.held.body().continuous_spans_at(x, y) {
            spans
                .iter()
                .map(|&(lo, hi)| (hi.min(low + deep) - lo.max(low)).max(0.0))
                .sum::<f64>()
        } else {
            // No exact read: the frame that has this jaw on its far side, and
            // the oldest read of the strip. The foot is (along, across) as the
            // frames of `worst_jaw` build it: along is the tangential jaw
            // width, across is the radial contact strip (#9489 review 2,
            // BLOCKER 1).
            let plan = Plan::through(own.world(0.0, 0.0), own.world(sin, -cos))?;
            let span = s.held.heights(&plan, (around(0.0, wide), strip))?;
            span.1.min(low + deep) - span.0.max(low)
        };
        (grip > 0.0).then_some(grip)
    });
    grips.reduce(f64::min)
}