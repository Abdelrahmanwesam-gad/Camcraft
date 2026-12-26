//! Sub-step uncut-core check inside a lateral rapid's capsule (#9318).
//!
//! [`super::rapids`] marches the rapid at spacing `d / RINGS` and samples
//! concentric rings at the same radial pitch. A narrow uncut core or rib
//! thinner than `d / RINGS` (such as the core left at the centre of a
//! Circular pocket before its inner pass) can fall between every station
//! and ring sample. Once the march passes, this backstop subdivides the
//! rapid's capsule (`dist <= d`) by quadtree, pruning any square wholly
//! cleared by one earlier chord (plus island clearance when a 3D model is
//! present) until any uncut core down to `MIN_HALF` is sampled.
//!
//! Provenance: our own conservative rest-model geometry on the capsule
//! sweep; no vendor material consulted.

use std::collections::HashMap;
use std::rc::Rc;

use super::laws::dist2_seg;
use super::probe::Cutter;
use super::rest::{Cut, Rest};
use super::slice_index::IndexedSlice;

use crate::geo2d::Point2;

/// Smallest quadtree half-side, mm; keeps leaf centers dense enough to hit
/// any core wider than `2 * MIN_HALF` while capping work on tangent seams.
const MIN_HALF: f64 = 0.01;

struct IslandView {
    slice: Rc<IndexedSlice>,
    edges: Vec<(Point2, Point2)>,
}

/// Returns `true` when the swept capsule of radius `d` along `a -> b` at
/// height `low` contains an in-stock point where `rest.surface_before(q, i)`
/// stands strictly above `low + cutter.lift_at(dist(q, a..b))`.
pub(super) fn uncut_in_capsule(
    rest: &Rest,
    cutter: &Cutter,
    a: Point2,
    b: Point2,
    low: f64,
    d: f64,
    i: usize,
) -> bool {
    let cx = rest.cx();
    if !(d.is_finite()
        && d > 0.0
        && low.is_finite()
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
    let max_lift = cutter.lift_at(d);
    if !max_lift.is_finite() {
        return false;
    }
    let stock_region = cx.stock.unwrap_or(cx.region);
    let Some((s_lo, s_hi)) = stock_region.bounds() else {
        return false;
    };
    let x0 = (a.x.min(b.x) - d).max(s_lo.x);
    let x1 = (a.x.max(b.x) + d).min(s_hi.x);
    let y0 = (a.y.min(b.y) - d).max(s_lo.y);
    let y1 = (a.y.max(b.y) + d).min(s_hi.y);
    if x0 > x1 || y0 > y1 {
        return false;
    }

    let r = cx.tool.radius;
    let r2 = (r + 1e-9) * (r + 1e-9);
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

    let min_half = cx.gouge_tol.max(MIN_HALF).min(d * 0.25).max(0.005);
    let root_half = 0.5 * (x1 - x0).max(y1 - y0).max(min_half * 2.0);
    let root_cx = 0.5 * (x0 + x1);
    let root_cy = 0.5 * (y0 + y1);
    let cap_box = (Point2::new(x0, y0), Point2::new(x1, y1));
    let mut islands: HashMap<u64, Option<IslandView>> = HashMap::new();
    let mut stack = vec![(root_cx, root_cy, root_half, local)];

    while let Some((px, py, half, chords)) = stack.pop() {
        let p = Point2::new(px, py);
        let hd = half * std::f64::consts::SQRT_2;
        let d2_seg = dist2_seg(p, a, b);
        let reach_cap = d + hd;
        if d2_seg > reach_cap * reach_cap {
            continue;
        }
        if px + half < s_lo.x || px - half > s_hi.x || py + half < s_lo.y || py - half > s_hi.y {
            continue;
        }

        let d_seg = d2_seg.sqrt();
        if d_seg <= d && rest.in_stock(p) {
            let tip = low + cutter.lift_at(d_seg);
            if tip < cx.stock_top_z {
                let cleared = chords.iter().any(|&k| {
                    let Some(c) = cuts.get(k) else { return false };
                    c.2 <= tip
                        && dist2_seg(p, c.0, c.1) <= r2
                        && cx.model.is_none_or(|f| !rest.island_holds(f, c.2, p, c.3))
                });
                if rest.law_failed() {
                    return false;
                }
                if !cleared {
                    return true;
                }
            }
        }

        let min_rho = (d_seg - hd).max(0.0);
        let min_tip = low + cutter.lift_at(min_rho);
        if min_tip >= cx.stock_top_z {
            continue;
        }
        if r > hd {
            let cover_r = r - hd;
            let cover_r2 = cover_r * cover_r;
            let covered = chords.iter().any(|&k| {
                let Some(c) = cuts.get(k) else { return false };
                c.2 <= min_tip
                    && dist2_seg(p, c.0, c.1) <= cover_r2
                    && clear_of_island(rest, c, p, hd, cap_box, &mut islands)
            });
            if rest.law_failed() {
                return false;
            }
            if covered {
                continue;
            }
        }

        if half <= min_half {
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
                .filter(|&k| {
                    cuts.get(k)
                        .is_some_and(|c| dist2_seg(q, c.0, c.1) <= child_reach2)
                })
                .collect();
            stack.push((cx_q, cy_q, child_half, child_chords));
        }
    }
    false
}

/// True when no part island at `c.2` intersects the disc of radius `hd` about `p`.
fn clear_of_island(
    rest: &Rest,
    c: &Cut,
    p: Point2,
    hd: f64,
    cap_box: (Point2, Point2),
    islands: &mut HashMap<u64, Option<IslandView>>,
) -> bool {
    let Some(f) = rest.cx().model else {
        return true;
    };
    let key = c.2.to_bits();
    let entry = islands.entry(key).or_insert_with(|| {
        let slice = rest.island_slice(f, c.2, c.3)?;
        let (lo, hi) = cap_box;
        let pad = (hi.x - lo.x).max(hi.y - lo.y);
        let mut edges = Vec::new();
        for lp in slice.region().loops() {
            let pts = lp.points();
            if pts.len() < 2 {
                continue;
            }
            for j in 0..pts.len() {
                let a = pts[j];
                let b = pts[(j + 1) % pts.len()];
                if a.x.max(b.x) >= lo.x - pad
                    && a.x.min(b.x) <= hi.x + pad
                    && a.y.max(b.y) >= lo.y - pad
                    && a.y.min(b.y) <= hi.y + pad
                {
                    edges.push((a, b));
                }
            }
        }
        Some(IslandView { slice, edges })
    });
    let Some(view) = entry.as_ref() else {
        return false;
    };
    if view.slice.contains(p) {
        return false;
    }
    let hd2 = hd * hd;
    !view.edges.iter().any(|&(e0, e1)| dist2_seg(p, e0, e1) <= hd2)
}
