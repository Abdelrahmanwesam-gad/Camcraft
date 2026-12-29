//! A tap drill's bore in the program verdict (#9909): the thin ring between
//! the thread's basic minor diameter, where the model draws the wall, and
//! the wider drill that the thread needs.
//!
//! Provenance: our own reading of ISO 724 (basic minor diameter D1) and
//! ISO 965-1 (its 6H tolerance TD1) onto this codebase's column deviation
//! (`deviate`) and the declared-floor walk of [`super::edge_break`]. No
//! vendor material consulted.
//!
//! The drill is swept at its true radius: the stock is what the machine
//! leaves. Only the verdict knows the thread. A convicted column is judged
//! against the bore's own floor, and not against the model's top, when ALL
//! hold:
//! - the model draws a steep round wall at the thread's own minor radius
//!   about the axis ([`WALL_FIT`]), and no other wall that the drill cuts.
//!   A hole that is drawn wider (a pilot hole at its real size) gets no
//!   credit: a drill wider than that wall cuts the part;
//! - the column's centre lies in the ring from `reach` to the drill;
//! - the model's top there is the mouth of that wall (or the chamfer round
//!   it), above the wall's foot.
//!
//! The floor is the foot of the wall where the part goes on under it (less
//! the height of the drill's point there), and the drill's tip where the
//! wall is open below. Everything else keeps the model's verdict.

use super::carry::mirror_z;
use super::deviate::Deviation;
use super::dexel::Dexel;
use super::edge_break::credit_floors;
use super::kernel::part_surface;

use crate::geometry::Triangle;

/// How far a wall vertex may stand off the thread's minor radius and still
/// be that wall, mm: the hole recogniser's own fit limit.
pub const WALL_FIT: f64 = super::true_bore::BORE_FIT_LIMIT;

/// The steepness of a wall facet: the most its unit normal may lean to Z.
const WALL_LEAN: f64 = 0.2;

/// The rise of a chamfer at the wall's mouth (or foot) per mm of radius
/// that is still read as the mouth: a half angle of 27 degrees or more.
const MOUTH_SLOPE: f64 = 2.0;

/// One tap-drilled bore, in the verdict's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapBore {
    /// The axis.
    pub x: f64,
    pub y: f64,
    /// The radius the model must draw the wall at: the thread's basic
    /// minor radius, or the nominal radius of a declared wire insert.
    pub wall: f64,
    /// The drill's true radius.
    pub drill: f64,
    /// The drill's radius less the thread's allowance: the credit starts
    /// here, so it never reaches further into the hole than the band.
    pub reach: f64,
    /// The rise of the drill's point per mm of radius (0 for a flat one).
    pub cot: f64,
    /// The lowest the drill's tip goes on this axis.
    pub tip: f64,
}

impl TapBore {
    /// Finite, and a drill wider than what the credit starts at.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        [self.x, self.y, self.wall, self.drill, self.reach, self.cot, self.tip].iter().all(|v| v.is_finite())
            && self.wall > 0.0
            && self.reach > 0.0
            && self.drill > self.reach
            && self.cot >= 0.0
    }

    /// The Z span of the model's wall at [`Self::wall`], or `None` when
    /// the model draws no such wall round at least half of the axis, or
    /// draws another wall that this drill cuts.
    fn span(&self, facets: &[Triangle], tol: f64) -> Option<(f64, f64)> {
        if other_wall(facets, [self.x, self.y], &[self.wall], self.drill - tol, self.tip) {
            return None;
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut angles = Vec::new();
        for t in facets {
            let Some(r) = steep_radii(t, self.x, self.y) else { continue };
            if r.iter().any(|r| (r - self.wall).abs() > WALL_FIT) {
                continue;
            }
            for p in [t.a, t.b, t.c] {
                (lo, hi) = (lo.min(p.z), hi.max(p.z));
                angles.push((p.y - self.y).atan2(p.x - self.x));
            }
        }
        angles.sort_by(f64::total_cmp);
        let wrap = angles.first()? + std::f64::consts::TAU - angles.last()?;
        let gap = angles.windows(2).map(|w| w[1] - w[0]).fold(wrap, f64::max);
        (gap <= std::f64::consts::PI + 1e-6 && hi > lo).then_some((lo, hi))
    }
}

/// The distances of a steep facet's three vertices from the axis at
/// `(x, y)`; `None` for a facet that is no wall, or is degenerate.
fn steep_radii(t: &Triangle, x: f64, y: f64) -> Option<[f64; 3]> {
    if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
        return None;
    }
    let u = [t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z];
    let v = [t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (len > 1e-12 && n[2].abs() <= WALL_LEAN * len).then(|| [t.a, t.b, t.c].map(|p| (p.x - x).hypot(p.y - y)))
}

/// Whether `facets` draw a steep wall about the axis `at` that a drill of
/// radius `drill`, its tip down to `tip`, cuts, and that stands wider than
/// each of the thread radii `walls`: a hole that is not drawn at its
/// thread's minor diameter.
#[must_use]
pub fn other_wall(facets: &[Triangle], at: [f64; 2], walls: &[f64], drill: f64, tip: f64) -> bool {
    let Some(least) = walls.iter().copied().reduce(f64::min) else { return false };
    facets.iter().any(|t| {
        t.a.z.max(t.b.z).max(t.c.z) > tip
            && steep_radii(t, at[0], at[1])
                .is_some_and(|r| r.iter().all(|r| *r > least + WALL_FIT && *r < drill && walls.iter().all(|w| (r - w).abs() > WALL_FIT)))
    })
}

/// Re-judge `dev`'s gouge columns that stand in a tap-drilled ring (module
/// doc) against that bore's floor; returns how many columns changed. `dex`
/// is the verdict's own lattice and `facets` the part it judged; a lattice
/// that does not match `dev` credits nothing.
pub fn credit_tap_bores(dev: &mut Deviation, dex: &Dexel, facets: &[Triangle], bores: &[TapBore]) -> usize {
    if dev.gouge_cells == 0 {
        return 0;
    }
    let drawn: Vec<(&TapBore, f64, f64)> =
        bores.iter().filter(|b| b.is_sane()).filter_map(|b| b.span(facets, dev.tol).map(|(lo, hi)| (b, lo, hi))).collect();
    if drawn.is_empty() {
        return 0;
    }
    // The underside of the part per column, as its mirrored top.
    let flipped: Vec<Triangle> = facets.iter().map(mirror_z).collect();
    let under = part_surface(&flipped, dex.x0, dex.y0, dex.cell, dex.nx, dex.ny);
    credit_floors(dev, dex, facets, |ix, iy, p, tol| {
        let c = dex.center(ix, iy);
        let bottom = under.get(ix + iy * dex.nx).map_or(f64::NEG_INFINITY, |z| -z);
        drawn
            .iter()
            .filter_map(|&(b, lo, hi)| {
                let d = (c.x - b.x).hypot(c.y - b.y);
                let mouth = MOUTH_SLOPE * (d - b.wall).max(0.0) + tol;
                if d < b.reach - tol || d > b.drill + tol || p > hi + mouth || p <= lo + tol {
                    return None;
                }
                Some(if bottom >= lo - mouth { b.tip.min(lo) } else { lo - (b.drill - d).max(0.0) * b.cot })
            })
            .fold(f64::INFINITY, f64::min)
    })
}

#[cfg(test)]
#[path = "tap_bore_tests.rs"]
mod tests;
