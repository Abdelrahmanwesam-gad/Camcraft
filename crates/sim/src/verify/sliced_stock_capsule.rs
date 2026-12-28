//! Issue #9590: sub-step facet check inside a rapid's capsule on a stock whose
//! sliced outline misses metal ([`super::SlicedStock`]).
//!
//! [`super::super::rapids`] marches a lateral rapid at spacing `d / RINGS` with
//! 16 samples on the rim. A sharp corner of a leaning, turned block can pass
//! between two stations or two rim samples. [`super::super::rapids_capsule`]
//! fills that gap for the 2D sliced outline; this module fills it for the raw
//! facets outside that outline.
//!
//! Each candidate facet near the capsule is clipped to `z >= low` and to the
//! rectangle enclosing the capsule of radius `d` about `a -> b`. Any clipped
//! triangle that enters the capsule and rises above `low + lift(min_rho) + GRAZE`
//! is tested at its centroid and then by a bounded quadtree over those clipped
//! triangles, pruning squares wholly cleared by a single earlier cut chord
//! (including model islands).
//!
//! Provenance: our own conservative rest-model geometry on the capsule sweep
//! and Sutherland-Hodgman facet clipping (textbook computational geometry); no
//! vendor material consulted.

use std::collections::HashMap;

use super::super::laws::dist2_seg;
use super::super::probe::Cutter;
use super::super::rapids_capsule::{
    IslandView, STOP_EVERY, Wall, along_cut, clear_of_island, highest, max_squares, piece_near, walls_near,
};
use super::super::rest::Rest;
use super::super::stock_top::{dist2_seg_tri, dist2_tri};
use super::super::thin_stock::GRAZE;
use super::super::traverse_solids::clip;
use super::{PAST, SlicedStock};

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// Smallest quadtree half-side, mm; half of [`GRAZE`] so any corner sliver
/// thick enough to fail [`super::super::thin_stock::metal_between`] is hit.
const MIN_HALF: f64 = 0.0025;

impl SlicedStock<'_> {
    /// Whether uncut metal of this stock stands inside the swept capsule of
    /// radius `d` along `a -> b`, above `low + cutter.lift_at(rho)` and below
    /// `rest.surface_before(q, i).min(below)`.
    pub(in crate::verify) fn uncut_in_capsule(
        &self,
        rest: &Rest,
        cutter: &Cutter,
        a: Point2,
        b: Point2,
        (low, below, d): (f64, f64, f64),
        i: usize,
    ) -> bool {
        if self.unread {
            return low.partial_cmp(&below).is_none_or(std::cmp::Ordering::is_lt);
        }
        let cx = rest.cx();
        if !(d.is_finite()
            && d > 0.0
            && low.is_finite()
            && !below.is_nan()
            && a.x.is_finite()
            && a.y.is_finite()
            && b.x.is_finite()
            && b.y.is_finite()
            && cx.stock_top_z.is_finite()
            && cx.tool.radius.is_finite()
            && cx.tool.radius > 0.0)
        {
            return false;
        }
        if below <= low + GRAZE {
            return false;
        }
        let max_lift = cutter.lift_at(d);
        if !max_lift.is_finite() {
            return false;
        }
        let (cap_x0, cap_x1) = (a.x.min(b.x) - d, a.x.max(b.x) + d);
        let (cap_y0, cap_y1) = (a.y.min(b.y) - d, a.y.max(b.y) + d);
        if cap_x1 < self.lo.x || cap_x0 > self.hi.x || cap_y1 < self.lo.y || cap_y0 > self.hi.y {
            return false;
        }

        let tris = self.clipped_in_capsule(cutter, a, b, (low, below, d), (cap_x0, cap_y0, cap_x1, cap_y1));
        if tris.is_empty() {
            return false;
        }

        // Fast path: test each clipped triangle's centroid directly (only
        // outside the sliced outline; `rapids_capsule` already decided inside).
        let d2_max = d * d;
        for tri in &tris {
            let c = Point2::new((tri.a.x + tri.b.x + tri.c.x) / 3.0, (tri.a.y + tri.b.y + tri.c.y) / 3.0);
            let d2 = dist2_seg(c, a, b);
            if d2 <= d2_max && !rest.in_stock(c) {
                let tip = low + cutter.lift_at(d2.sqrt());
                let top = rest.surface_before(c, i).min(below);
                if rest.law_failed() {
                    return false;
                }
                if self.metal(c, tip, top) {
                    return true;
                }
            }
        }

        // Bounding box of the clipped triangles, clamped to the capsule bbox.
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for t in &tris {
            for p in [t.a, t.b, t.c] {
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
        }
        let (x0, x1) = (x0.max(cap_x0), x1.min(cap_x1));
        let (y0, y1) = (y0.max(cap_y0), y1.min(cap_y1));
        if x0 > x1 || y0 > y1 {
            return false;
        }

        let r = cx.tool.radius;
        let cuts = rest.cut();
        let cap_hi_z = low + max_lift;
        let local: Vec<usize> = rest
            .near_capsule(a, b, d)
            .into_iter()
            .filter(|&k| {
                cuts.get(k).is_some_and(|c| {
                    c.3 < i
                        && c.2 <= cap_hi_z
                        && c.0.x.max(c.1.x) + r >= x0
                        && c.0.x.min(c.1.x) - r <= x1
                        && c.0.y.max(c.1.y) + r >= y0
                        && c.0.y.min(c.1.y) - r <= y1
                })
            })
            .collect();

        let tol = if cx.gouge_tol.is_finite() { cx.gouge_tol.max(0.0) } else { 0.0 };
        let min_half = (tol * 0.25).clamp(MIN_HALF, 0.005).min(d * 0.25).max(MIN_HALF * 0.5);
        let root_half = 0.5 * (x1 - x0).max(y1 - y0).max(min_half * 2.0);
        let root_cx = 0.5 * (x0 + x1);
        let root_cy = 0.5 * (y0 + y1);
        let cap_box = (Point2::new(x0, y0), Point2::new(x1, y1));
        let mut islands: HashMap<u64, Option<IslandView>> = HashMap::new();
        let all_tris: Vec<usize> = (0..tris.len()).collect();
        let mut all_walls: Vec<Wall> = Vec::new();
        for lp in cx.stock.unwrap_or(cx.region).loops() {
            let pts = lp.points();
            all_walls.extend(pts.iter().copied().zip(pts.iter().copied().cycle().skip(1)));
        }
        let root_walls = walls_near(&all_walls, Point2::new(root_cx, root_cy), root_half * std::f64::consts::SQRT_2);
        let mut stack = vec![(root_cx, root_cy, root_half, local, all_tris, root_walls)];

        let limit = max_squares((b.x - a.x).hypot(b.y - a.y));
        let mut squares = 0_usize;
        while let Some((px, py, half, chords, cell_tris, walls)) = stack.pop() {
            if squares.is_multiple_of(STOP_EVERY) && crate::stop::requested() {
                return false;
            }
            squares += 1;
            if squares > limit {
                return true;
            }
            let p = Point2::new(px, py);
            let hd = half * std::f64::consts::SQRT_2;
            let d2_seg = dist2_seg(p, a, b);
            let reach_cap = d + hd;
            if d2_seg > reach_cap * reach_cap {
                continue;
            }
            // A square wholly inside the 2D sliced outline was already decided
            // by `rapids` and `rapids_capsule`.
            let in_stock = rest.in_stock(p);
            if in_stock && walls.is_empty() {
                continue;
            }
            let d_seg = d2_seg.sqrt();
            let min_rho = (d_seg - hd).max(0.0);
            let min_tip = low + cutter.lift_at(min_rho);
            if below <= min_tip + GRAZE {
                continue;
            }
            let hd2 = (hd + 1e-9) * (hd + 1e-9);
            let near_tris: Vec<usize> = cell_tris
                .into_iter()
                .filter(|&k| {
                    tris.get(k).is_some_and(|t| {
                        t.a.z.max(t.b.z).max(t.c.z) > min_tip + GRAZE && dist2_tri(p, t) <= hd2
                    })
                })
                .collect();
            if near_tris.is_empty() {
                continue;
            }

            if d_seg <= d && !in_stock {
                let tip = low + cutter.lift_at(d_seg);
                let top = rest.surface_before(p, i).min(below);
                if rest.law_failed() {
                    return false;
                }
                if self.metal(p, tip, top) {
                    return true;
                }
            }
            if half <= min_half {
                continue;
            }

            let whole = if r > hd { highest(cuts, &chords, p, min_tip, (r - hd) * (r - hd)) } else { None };
            let cover = whole.or_else(|| along_cut(cuts, &chords, min_tip, piece_near(a, b, p, hd), r - d));
            let covered = cover.is_some_and(|c| clear_of_island(rest, c, p, hd, cap_box, &mut islands));
            if rest.law_failed() {
                return false;
            }
            if covered {
                continue;
            }

            let child_half = half * 0.5;
            let child_reach = r + child_half * std::f64::consts::SQRT_2 + 1e-9;
            let child_reach2 = child_reach * child_reach;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let cx_q = px + sx * child_half;
                let cy_q = py + sy * child_half;
                let q = Point2::new(cx_q, cy_q);
                let child_chords: Vec<usize> = chords
                    .iter()
                    .copied()
                    .filter(|&k| cuts.get(k).is_some_and(|c| dist2_seg(q, c.0, c.1) <= child_reach2))
                    .collect();
                let child_walls = walls_near(&walls, q, child_half * std::f64::consts::SQRT_2);
                stack.push((cx_q, cy_q, child_half, child_chords, near_tris.clone(), child_walls));
            }
        }
        false
    }

    /// Facets near the capsule clipped to `z >= low` and to the strip rectangle
    /// enclosing the capsule, keeping only triangles that enter the capsule and
    /// rise above `low + lift(min_rho) + GRAZE`.
    fn clipped_in_capsule(
        &self,
        cutter: &Cutter,
        a: Point2,
        b: Point2,
        (low, below, d): (f64, f64, f64),
        (cap_x0, cap_y0, cap_x1, cap_y1): (f64, f64, f64, f64),
    ) -> Vec<Triangle> {
        let (from, to) = (self.bin(cap_x0 - PAST, cap_y0 - PAST), self.bin(cap_x1 + PAST, cap_y1 + PAST));
        let mut cand = Vec::new();
        for iy in from.1..=to.1 {
            for ix in from.0..=to.0 {
                if let Some(bin) = self.bins.get(iy * self.n + ix) {
                    cand.extend_from_slice(bin);
                }
            }
        }
        cand.sort_unstable();
        cand.dedup();
        if below.is_finite()
            && !cand.iter().any(|&k| self.facets.get(k).is_some_and(|t| t.a.z.min(t.b.z).min(t.c.z) < below - GRAZE))
        {
            return Vec::new();
        }

        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        let (ux, uy) = if len > 0.0 { (dx / len, dy / len) } else { (1.0, 0.0) };
        let along = |p: &Point3| (p.x - a.x) * ux + (p.y - a.y) * uy;
        let across = |p: &Point3| (p.y - a.y) * ux - (p.x - a.x) * uy;
        let d2_max = d * d;
        let mut tris = Vec::new();
        for k in cand {
            let Some(t) = self.facets.get(k) else { continue };
            if t.a.z.max(t.b.z).max(t.c.z) <= low + GRAZE {
                continue;
            }
            let mut poly = clip(&[t.a, t.b, t.c], |p| p.z - low);
            if poly.len() < 3 {
                continue;
            }
            poly = clip(&poly, |p| along(p) + d);
            poly = clip(&poly, |p| len + d - along(p));
            poly = clip(&poly, |p| across(p) + d);
            poly = clip(&poly, |p| d - across(p));
            let Some((v0, rest_v)) = poly.split_first() else { continue };
            for w in rest_v.windows(2) {
                let [v1, v2] = *w else { continue };
                let tri = Triangle::new(*v0, v1, v2);
                let d2 = dist2_seg_tri(a, b, &tri);
                if d2 > d2_max {
                    continue;
                }
                let max_z = tri.a.z.max(tri.b.z).max(tri.c.z);
                if max_z <= low + cutter.lift_at(d2.sqrt()) + GRAZE {
                    continue;
                }
                tris.push(tri);
            }
        }
        tris
    }
}
