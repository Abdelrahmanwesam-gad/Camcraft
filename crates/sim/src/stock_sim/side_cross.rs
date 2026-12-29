//! Cut slope bounds, 2D boundary crossings, and narrow-gap midpoints for
//! `side_reach`, `carry_tilted`, and `holding_bounds` (#9670).
//!
//! Provenance: elementary 2D line/circle geometry and exact cone/turn bounds
//! over the simulation's own `History` cuts.

use super::carry::Body;
use super::carry_cut::Cut;
use super::carry_exact::Frame;
use super::carry_history::History;
use super::dexel::Dexel;
use super::side_cross_geom::{
    Bound2d, EPS, circle_circle_cross, collect_all_bounds, collect_flat_cuts, in_flat_air,
    same_frame, seg_circle_cross, seg_seg_cross,
};
use crate::geometry::Point3;

const PAIR_BUDGET: usize = 200_000;
const FEATURE_CAP: usize = 4_096;

/// Steepness classification for a cut overlapping a side interval (#9670).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SteepKind {
    Fixed(f64),
    Round { cr: f64, floor: f64 },
}

/// Outward slope bound for `cut` along the side (#9670). Returns `None` when
/// standard branch-and-bound (`4.0`) always holds for `cut`.
pub(super) fn cut_steep(cut: &Cut, along_x: bool, sign: f64) -> Option<SteepKind> {
    let q = cut.frame.q;
    let axis = [q[0][2], q[1][2], q[2][2]];
    let (a_out, a_at, a_ray) = if along_x { (axis[0], axis[1], axis[2]) } else { (axis[1], axis[0], axis[2]) };
    let level_in_plane = cut.profile.motion.from.z == cut.profile.motion.to.z && a_at.abs() < 1e-6 && a_ray.abs() < 1e-6 && a_out.abs() > 1e-6;
    if cut.profile.flat_endmill() {
        if q[2][2] == 0.0 && cut.profile.motion.from.z == cut.profile.motion.to.z && (a_at.abs() < 1e-6 || a_out.abs() < 1e-6) {
            return None;
        }
        if a_out.abs() > 1e-6 {
            let slope = (a_at.hypot(a_ray) / a_out.abs()).clamp(4.0, 64.0);
            return (slope > 4.0).then_some(SteepKind::Fixed(slope));
        }
        return Some(SteepKind::Fixed(32.0));
    }
    if let Some(cot) = cut.profile.cone {
        if level_in_plane && cut.profile.motion.arc.is_none_or(|a| a.plane.is_xy()) {
            return (cot > 4.0).then_some(SteepKind::Fixed(cot));
        }
        return Some(SteepKind::Fixed(cot.clamp(16.0, 64.0)));
    }
    if let Some(cr) = cut.profile.round_corner()
        && level_in_plane
        && a_out.abs() > 1.0 - 1e-6
        && cut.profile.motion.arc.is_none_or(|a| a.plane.is_xy())
    {
        let z_min = cut.profile.motion.from.z.min(cut.profile.motion.to.z);
        let tip = cut.frame.apply(Point3::new(0.0, 0.0, z_min));
        let floor = sign * if along_x { tip.x } else { tip.y };
        return Some(SteepKind::Round { cr, floor });
    }
    None
}

/// Pairwise 2D crossings and close-pair midpoints of `cuts` mapped into world 3D,
/// used for `Side::at_walls`, `widen_z`, and `carry_tilted` feature sampling.
pub(super) fn crossing_points_3d(cuts: &[&Cut], max_gap: f64) -> Vec<Point3> {
    let mut prims = collect_all_bounds(cuts);
    if prims.len() < 2 {
        return Vec::new();
    }
    let flats = collect_flat_cuts(cuts);
    prims.sort_by(|a, b| a.bound.bbox()[0].total_cmp(&b.bound.bbox()[0]));
    let mut raw: Vec<(Point3, [f64; 4])> = Vec::new();
    let mut checked = 0usize;
    'outer: for i in 0..prims.len() {
        let mi = prims[i];
        let bbi = mi.bound.bbox();
        for &mj in &prims[(i + 1)..] {
            let bbj = mj.bound.bbox();
            if bbj[0] > bbi[1] + max_gap {
                break;
            }
            checked += 1;
            if checked > PAIR_BUDGET || raw.len() >= FEATURE_CAP {
                break 'outer;
            }
            if mi.cut_id == mj.cut_id || !same_frame(mi.frame, mj.frame) || bbi[3] + max_gap < bbj[2] || bbj[3] + max_gap < bbi[2] {
                continue;
            }
            let mut local = Vec::new();
            match (mi.bound, mj.bound) {
                (Bound2d::Seg { .. }, Bound2d::Seg { .. }) => seg_seg_cross(mi, mj, max_gap, &mut local),
                (Bound2d::Seg { .. }, Bound2d::Circle { .. }) => seg_circle_cross(mi.bound, mj.bound, &mut local),
                (Bound2d::Circle { .. }, Bound2d::Seg { .. }) => seg_circle_cross(mj.bound, mi.bound, &mut local),
                (Bound2d::Circle { .. }, Bound2d::Circle { .. }) => circle_circle_cross(mi.bound, mj.bound, &mut local),
            }
            let z_ref = mi.z_hi.min(mj.z_hi);
            for (px, py, dirs) in local {
                if in_flat_air(&flats, mi.frame, px, py, z_ref) {
                    continue;
                }
                let wp = mi.frame.apply(Point3::new(px, py, z_ref));
                if !raw.iter().any(|(q, _)| (q.x - wp.x).abs() < 1e-5 && (q.y - wp.y).abs() < 1e-5 && (q.z - wp.z).abs() < 1e-5) {
                    raw.push((wp, dirs));
                }
            }
        }
    }
    let mut out: Vec<Point3> = raw.iter().map(|(p, _)| *p).collect();
    for i in 0..raw.len() {
        for j in (i + 1)..raw.len() {
            if out.len() >= FEATURE_CAP {
                return out;
            }
            let d = (raw[i].0.x - raw[j].0.x).hypot(raw[i].0.y - raw[j].0.y).hypot(raw[i].0.z - raw[j].0.z);
            if d > EPS && d < max_gap {
                out.push(Point3::new(0.5 * (raw[i].0.x + raw[j].0.x), 0.5 * (raw[i].0.y + raw[j].0.y), 0.5 * (raw[i].0.z + raw[j].0.z)));
            }
        }
    }
    for (p, [dx0, dy0, dx1, dy1]) in raw {
        for (sx, sy) in [(dx0 + dx1, dy0 + dy1), (dx0 - dx1, dy0 - dy1)] {
            let sl = sx.hypot(sy);
            if sl > 1e-6 && out.len() + 2 <= FEATURE_CAP {
                let (ux, uy) = (0.005 * sx / sl, 0.005 * sy / sl);
                out.push(Point3::new(p.x + ux, p.y + uy, p.z));
                out.push(Point3::new(p.x - ux, p.y - uy, p.z));
            }
        }
    }
    out
}

/// Additional `at` places on a side where cut walls cross or stand closer than `cell` (#9670).
pub(super) fn side_crossings(history: &History, along_x: bool, low: f64, sign: f64, (from, to): (f64, f64), cell: f64) -> Vec<f64> {
    let out_axis = usize::from(!along_x);
    let active: Vec<&Cut> = history
        .cuts
        .iter()
        .filter(|c| {
            let r = c.reach();
            let outermost = if sign > 0.0 { r[2 * out_axis + 1] } else { -r[2 * out_axis] };
            outermost >= low
        })
        .collect();
    let mut places: Vec<f64> = crossing_points_3d(&active, cell)
        .into_iter()
        .map(|p| if along_x { p.y } else { p.x })
        .filter(|v| *v > from && *v < to)
        .collect();
    places.sort_by(f64::total_cmp);
    places.dedup_by(|b, a| *b - *a < 1e-4);
    places
}

/// Probe critical 2D crossings and narrow-rib midpoints from `history` in the
/// turned frame and fold any missed solid spans directly into `body` (#9670).
pub(super) fn fold_tilted_features(body: &mut Body, history: &History, turn: Frame) {
    if !history.record || history.cuts.is_empty() {
        return;
    }
    let refs: Vec<&Cut> = history.cuts.iter().collect();
    let raw_pts: Vec<Point3> = crossing_points_3d(&refs, body.dex.cell);
    let mut pts: Vec<Point3> = Vec::with_capacity(raw_pts.len() * 4);
    let leans_z = turn.q[2][2].abs() < 1.0 - 1e-6;
    let step_z = (0.5 * body.dex.cell).max(0.1);
    for p in raw_pts {
        pts.push(p);
        pts.push(Point3::new(p.x, p.y, history.hi.z));
        pts.push(Point3::new(p.x, p.y, history.lo.z));
        if leans_z {
            let mut z = history.lo.z + step_z;
            while z < history.hi.z && pts.len() < FEATURE_CAP * 4 {
                pts.push(Point3::new(p.x, p.y, z));
                z += step_z;
            }
        }
    }
    for c in &history.cuts {
        let z = c.profile.motion.from.z.max(c.profile.motion.to.z);
        for p in [c.profile.motion.from, c.profile.motion.to] {
            pts.push(c.frame.apply(Point3::new(p.x, p.y, z)));
            pts.push(c.frame.apply(Point3::new(p.x, p.y, history.hi.z)));
        }
    }
    let turned = history.turned(turn);
    let (x0, y0, c, nx, ny) = (body.dex.x0, body.dex.y0, body.dex.cell, body.dex.nx, body.dex.ny);
    let n = nx * ny;
    let mut floor: Vec<f64> = (0..n).map(|k| body.floor_at(k)).collect();
    let mut top: Vec<f64> = (0..n).map(|k| body.dex.top_at(k)).collect();
    let mut changed = false;
    for wp in pts {
        let tp = turn.apply(wp);
        if !(tp.x >= x0 && tp.x <= x0 + nx as f64 * c && tp.y >= y0 && tp.y <= y0 + ny as f64 * c) {
            continue;
        }
        let Ok(spans) = turned.spans(tp.x, tp.y) else { continue };
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (a, b) in spans {
            lo = lo.min(a);
            hi = hi.max(b);
        }
        if hi - lo <= Body::FILM {
            continue;
        }
        let ix = (((tp.x - x0) / c).floor() as isize).clamp(0, nx as isize - 1) as usize;
        let iy = (((tp.y - y0) / c).floor() as isize).clamp(0, ny as isize - 1) as usize;
        let k = ix + iy * nx;
        if lo < floor[k] || hi > top[k] {
            floor[k] = floor[k].min(lo);
            top[k] = top[k].max(hi);
            changed = true;
        }
    }
    if changed {
        let stock_z = top.iter().copied().filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
        let stock_z = if stock_z.is_finite() { stock_z } else { 0.0 };
        if let Ok(updated) = Body::from_parts(Dexel::from_grid(x0, y0, c, nx, ny, stock_z, top), floor, body.floor_judged()) {
            *body = updated;
        }
    }
}
