//! The 3-D ladder's Ramp arm (split out of `descent.rs` by #10184): the
//! zig-zag along the first cut at its angle, and the one chord from where
//! the tool stands. A Ramp with no angle of its own takes 2D Pocket's law
//! (#5612): the chord stands only where it is no steeper than the default
//! ramp angle, else the ramp zig-zags along the first cut at that angle.
//! Behind it stand a helix by name and the refusal by name (`descent`'s
//! `fallback`), never a feed straight down into stock ([`dives`]).
//!
//! Provenance: standard CNC linear and zig-zag ramps per public G-code
//! manuals and machining handbooks; the laws are this crate's own
//! (`links::gentle_ramp`, `plunge_law`). No vendor material.

use super::descent::{Ask, from};
use super::level_ctx::LevelCtx;
use super::params::Entry3D;
use super::rest_standing::standing;

use crate::approach::NO_RAMP_NO_HELIX;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::links::{gentle_ramp, plan_zig_capped};
use crate::machining2d::{PocketStrategy, chord_clears};
use crate::plunge_law;

/// Height slack: stock on a plane does not stand over it.
const Z_EPS: f64 = 1e-6;

/// A planned zig-zag: the stretch, the out-and-back count, its top plane.
pub(super) type Zig = (Vec<Point2>, usize, f64);

/// Is `a` an entry Ramp with no angle of its own (#10184)? A level
/// transition has the level link's angle, the rotary wrap states one for
/// each level (`developed_entry`), and a rest pass keeps its own dive
/// through at most one stepdown, whatever the entry (#8610).
pub(super) fn no_angle(lvl: &LevelCtx, a: &Ask) -> bool {
    a.arm == Entry3D::Ramp && !a.transition && !a.rest && !lvl.p.links.approach.ramp_zigs()
}

/// The angle of the zig along the first pass: the entry's own, the default
/// ramp angle for a Ramp that sets none, else the level link's.
pub(super) fn zig_angle(lvl: &LevelCtx, a: &Ask) -> f64 {
    let ap = &lvl.p.links.approach;
    if ap.ramp_zigs() || no_angle(lvl, a) { ap.ramp_angle_or_default() } else { lvl.p.links.ramp_angle }
}

/// The ramp's zig-zag along the first pass, where the plain ladder can
/// hold it (a lifted shell has no proof for it): the transition's angle
/// for a transition, the entry's own otherwise.
pub(super) fn zig(lvl: &LevelCtx, a: &Ask, angle: f64, zf: f64) -> Result<(Vec<Point2>, usize), &'static str> {
    if lvl.field.is_some() {
        return Err("the zig-zag ramp is not proved onto a lifted shell");
    }
    plan_zig_capped(a.first_pass, zf - lvl.z, angle, lvl.p.links.approach.ramp_max_len)
        .ok_or("the first cut is too short to ramp at the angle")
}

/// The zig of a Ramp arm: a transition's from the plane above at the level
/// link's angle, or the entry's at its own (M11.3 B).
pub(super) fn ramp_zig(lvl: &LevelCtx, a: &Ask) -> Result<Zig, &'static str> {
    if a.transition {
        zig(lvl, a, lvl.p.links.ramp_angle, a.prev_z).map(|(p, n)| (p, n, a.prev_z))
    } else {
        zig_fallback(lvl, a)
    }
}

/// The fallback zig (M11.3), and the ramp of a Ramp entry: along the first
/// pass at [`zig_angle`].
pub(super) fn zig_fallback(lvl: &LevelCtx, a: &Ask) -> Result<Zig, &'static str> {
    let zf = from(lvl, a, true);
    zig(lvl, a, zig_angle(lvl, a), zf).map(|(p, n)| (p, n, zf))
}

/// Where the one chord of a Ramp with no angle starts, the tool standing
/// over `leg`: only where the chord is inside THIS level's center (islands
/// only grow downward, so the destination's room is a subset of every
/// corridor above it - one test covers the whole interpolated move, M8.1)
/// and no steeper than the default ramp angle. The leg limit takes the
/// chord's last stretch. Never on a lifted shell: the pass start there can
/// stand up to one stepdown under the level's plane, and that last drop
/// went down at up to 27 degrees or straight.
pub(super) fn chord_start(lvl: &LevelCtx, a: &Ask, leg: Point2) -> Option<Point2> {
    if lvl.field.is_some() || !no_angle(lvl, a) || !chord_clears(lvl.cen, leg, a.entry) {
        return None;
    }
    let s = lvl.p.links.approach.ramp_start(leg, a.entry);
    let s = if chord_clears(lvl.cen, s, a.entry) { s } else { leg };
    gentle_ramp((s.x - a.entry.x).hypot(s.y - a.entry.y), from(lvl, a, true) - lvl.z).then_some(s)
}

/// Is the whole tool disc at `xy` clear of stock down to `z`: by the first
/// `posted` moves of `b`, or by the stock that stands there now, where the
/// run knows it?
pub(super) fn open_column(b: &PathBuilder, lvl: &LevelCtx, posted: usize, xy: Point2, z: f64) -> bool {
    let known = lvl.rest.is_some() && lvl.now.is_some();
    plunge_law::disc_cleared(b.moves().get(..posted).unwrap_or(&[]), xy, z, lvl.p.tool_diameter * 0.5)
        || (known && standing(b, lvl, &[xy], 0.0, z) <= z + Z_EPS)
}

/// Does a feed straight down among the moves of `b` since `n0` take stock
/// that stands under `top`?
pub(super) fn dives(b: &PathBuilder, lvl: &LevelCtx, n0: usize, top: f64) -> bool {
    b.moves().iter().enumerate().skip(n0).any(|(i, m)| {
        m.kind == MoveKind::Plunge && m.to.z < top - Z_EPS && !open_column(b, lvl, i, Point2::new(m.to.x, m.to.y), m.to.z)
    })
}

/// What stays where the user leaves the Ramp with no angle: said in each
/// refusal of it, because most of those jobs then dive or feed steeply.
pub(super) const LOOK_FIRST: &str = "With another entry or a set ramp angle the tool can go straight down or steeply into the stock there, and the last levels of Rest roughing go straight down through at most one stepdown: look at the path first";

/// Refuse the operation: a Ramp with no angle finds no ramp and no helix at
/// `what`. The way out keeps this same Ramp, so it posts no dive of its own;
/// another entry does, and the text says so.
pub(super) fn refuse(b: &mut PathBuilder, lvl: &LevelCtx, what: &str) {
    let way = if lvl.field.is_some() {
        "turn Offset shells off"
    } else if lvl.p.strategy == PocketStrategy::Waterline {
        "try a smaller helix radius"
    } else {
        "try the Waterline strategy or a smaller helix radius"
    };
    b.note_once(&format!("{NO_RAMP_NO_HELIX} - {what}, onto Z {:.3}; {way}. {LOOK_FIRST}", lvl.z));
}

#[cfg(test)]
#[path = "descent_ramp_tests.rs"]
mod tests;
