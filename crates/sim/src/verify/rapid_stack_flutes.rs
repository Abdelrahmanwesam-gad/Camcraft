//! The flutes of law (d7) ([`super`], #9395): the cutter of a leaning tool as one solid of revolution with its real tip, and the space that the leaning feeds of the path cut before a rapid. Our own reading: a vertical line against a convex body, by bisection (textbook convexity), with the tip shapes of [`super::super::probe`]; no vendor material consulted.

use super::super::midpose::{self, Pose};
use super::super::probe::{Atom, Cutter};
use super::super::tilt_band::{line_meets, LineMeet};
use super::super::types::VerifyContext;
use super::super::upright::is_upright;
use super::At;

use crate::cl::{normalize_axis, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Halvings of a bracket: a flute of 100 mm to less than 1e-6 mm.
const HALVINGS: usize = 30;
/// The most poses of earlier feeds that one rapid is read against; past it the
/// feeds give no credit, so the rapid can only be named.
const MAX_POSES: usize = 2_000_000;

/// The cutter from the tip to the top of the flutes. Its profile is concave, so
/// it is one convex solid, except over a pilot.
#[derive(Clone, Debug)]
pub(super) struct Flutes {
    atoms: Vec<Atom>,
    /// What each radius is grown by.
    grow: f64,
    /// The largest radius, grown.
    pub(super) r: f64,
    pub(super) len: f64,
}

impl Flutes {
    /// The flutes of the judged cutter, each radius grown by `grow`. A pilot
    /// (a step in the profile) reads as the plain cylinder, which holds it.
    /// `None` is a tool with no flutes.
    pub(super) fn of(cutter: &Cutter, grow: f64) -> Option<Self> {
        let len = cutter.flute_len;
        if len <= 0.0 {
            return None;
        }
        let atoms = if cutter.read_pilot().is_some() { Vec::new() } else { cutter.atoms() };
        let atoms = atoms.into_iter().filter(|a| a.z1 <= len + 1e-9).collect();
        // A radius that is no number can not be read, and the rapid is named.
        let r = if cutter.radius.is_finite() { (cutter.radius + grow).max(0.0) } else { f64::INFINITY };
        Some(Self { atoms, grow, r, len })
    }

    /// The radius at the height `s` over the tip, along the axis.
    fn rho(&self, s: f64) -> f64 {
        let at = self.atoms.iter().find(|a| s <= a.z1).or_else(|| self.atoms.last());
        at.map_or(self.r, |a| (a.rho(s) + self.grow).clamp(0.0, self.r))
    }

    /// The heights over the tip at which the vertical line `(dx, dy)` off the
    /// tip is in the flutes on the unit axis `a`; `None` where it misses them.
    /// An axis that is no direction gives NaN, which is in stock.
    pub(super) fn span(&self, a: &[f64; 3], dx: f64, dy: f64) -> Option<(f64, f64)> {
        let end = |a: &[f64; 3]| match line_meets(a, 0.0, self.r, self.len, dx, dy) {
            LineMeet::Miss => None,
            LineMeet::Hit { z_min } => Some(z_min),
            LineMeet::Enclosure { .. } => Some(f64::NAN),
        };
        // The cylinder about the flutes, and upside down for its high end.
        let (lo, hi) = (end(a)?, -end(&[a[0], a[1], -a[2]])?);
        if self.atoms.iter().all(Atom::is_flat) || !(lo.is_finite() && hi.is_finite()) {
            return Some((lo, hi));
        }
        // How far the line stands out of the profile at a height: convex.
        let out = |u: f64| {
            let s = dx * a[0] + dy * a[1] + u * a[2];
            (dx * dx + dy * dy + u * u - s * s).max(0.0).sqrt() - self.rho(s.clamp(0.0, self.len))
        };
        let inside = lowest_of(lo, hi, out);
        if out(inside) > 0.0 {
            return None;
        }
        let border = |mut air: f64| {
            if out(air) <= 0.0 {
                return air;
            }
            let mut metal = inside;
            for _ in 0..HALVINGS {
                let mid = 0.5 * (air + metal);
                if out(mid) <= 0.0 { metal = mid } else { air = mid }
            }
            metal
        };
        Some((border(lo), border(hi)))
    }

    /// The lowest point of the flutes with the tip at `tip`; `None` upright.
    pub(super) fn lowest(&self, (tip, a): At) -> Option<Point3> {
        let h = a[0].hypot(a[1]);
        // The rim toward the lean's low side, at each height: convex.
        let s = lowest_of(0.0, self.len, |s| s * a[2] - self.rho(s) * h);
        let out = s + self.rho(s) * a[2] / h;
        let p = Point3::new(tip.x + a[0] * out, tip.y + a[1] * out, tip.z + s * a[2] - self.rho(s) * h);
        (h > 0.0 && p.is_finite()).then_some(p)
    }
}

/// Where the convex `f` is lowest on `lo..=hi`, the ends included.
fn lowest_of(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut a, mut b) = (lo, hi);
    for _ in 0..2 * HALVINGS {
        let third = (b - a) / 3.0;
        if f(a + third) <= f(b - third) { b -= third } else { a += third }
    }
    [lo, hi, 0.5 * (a + b)].into_iter().min_by(|x, y| f(*x).total_cmp(&f(*y))).unwrap_or(lo)
}

/// What the leaning feeds before one rapid cut, as poses of the flutes. The
/// rest model reads such a feed as a vertical disc about its tip, and the
/// flutes of a leaning tool also cut beside that disc.
pub(super) struct Carved {
    flutes: Flutes,
    at: Vec<At>,
}

impl Carved {
    /// The feeds of `path` before move `upto` that lean, those alone that come
    /// into the plan box `lo..hi`.
    pub(super) fn before(path: &Toolpath, upto: usize, cx: &VerifyContext, (lo, hi): (Point2, Point2)) -> Option<Self> {
        let cutter = Cutter::judged(cx.tool, cx.cutter);
        // A pilot is read larger than it is, and that is no proof of a cut.
        if cutter.read_pilot().is_some() {
            return None;
        }
        let flutes = Flutes::of(&cutter, 0.0)?;
        let reach = flutes.len.hypot(flutes.r);
        if !reach.is_finite() {
            return None;
        }
        let unit = |a: Pose| a.map_or(Some([0.0, 0.0, 1.0]), normalize_axis);
        // Between two places the cut is short by step^2 / 8 r: under 0.002 r.
        let fine = (flutes.r / 8.0).clamp(0.02, 0.25);
        let mut at: Vec<At> = Vec::new();
        for (m, pose) in path.moves.iter().zip(midpose::poses(path)).take(upto) {
            let (Some(a), Some(b)) = (unit(pose.0), unit(pose.1)) else { continue };
            if m.kind == MoveKind::Rapid || is_upright(&a) && is_upright(&b) {
                continue;
            }
            let near = |p: Point3| p.x >= lo.x - reach && p.x <= hi.x + reach && p.y >= lo.y - reach && p.y <= hi.y + reach;
            for iv in midpose::intervals(m, a, b, reach, cx.gouge_tol) {
                // The interval is short: half a millimetre at the most.
                if !(near(iv.p0) || near(iv.p1)) {
                    continue;
                }
                at.push((iv.p0, iv.a0));
                if iv.a0 == iv.a1 {
                    let (p, q) = (iv.p0, iv.p1);
                    let run = (q.x - p.x).hypot(q.y - p.y).hypot(q.z - p.z);
                    let n = (run / fine).ceil().clamp(1.0, 32.0);
                    let mid = |t: f64| Point3::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t, p.z + (q.z - p.z) * t);
                    at.extend((1..n as usize).map(|k| (mid(k as f64 / n), iv.a0)));
                } else {
                    at.push((iv.pm, iv.am));
                }
                at.push((iv.p1, iv.a1));
                if at.len() > MAX_POSES {
                    return None;
                }
            }
        }
        (!at.is_empty()).then_some(Self { flutes, at })
    }

    /// Whether these feeds cut all of the column at `q` from `low` to `high`,
    /// but for `tol` at each end and between two cuts.
    pub(super) fn holds(&self, q: Point2, (low, high): (f64, f64), tol: f64) -> bool {
        let mut cut: Vec<(f64, f64)> = self
            .at
            .iter()
            .filter_map(|(tip, a)| self.flutes.span(a, q.x - tip.x, q.y - tip.y).map(|(lo, hi)| (tip.z + lo, tip.z + hi)))
            .filter(|(lo, hi)| lo.is_finite() && hi.is_finite())
            .collect();
        cut.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut done = low;
        let mut any = false;
        for (lo, hi) in cut.into_iter().filter(|c| c.1 >= low - tol) {
            if lo > done + tol {
                break;
            }
            any = true;
            done = done.max(hi);
        }
        any && done >= high - tol
    }
}

#[cfg(test)]
#[path = "rapid_stack_flutes_tests.rs"]
mod tests;
