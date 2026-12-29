//! 2D boundary primitives, flat-cut interior culling, and pairwise 2D
//! intersection geometry for `side_cross` (#9670).
//!
//! Provenance: elementary 2D line/circle geometry over `History` cuts.

use super::carry_cut::Cut;
use super::carry_exact::Frame;
use super::dexel_arc::ArcSweep;
use crate::geometry::Point3;

pub(super) const EPS: f64 = 1e-9;

#[derive(Clone, Copy)]
pub(super) enum Bound2d {
    Seg { ax: f64, ay: f64, dx: f64, dy: f64, len: f64, bbox: [f64; 4] },
    Circle { cx: f64, cy: f64, rad: f64, sweep: Option<(f64, f64, f64)>, bbox: [f64; 4] },
}

impl Bound2d {
    pub(super) fn bbox(self) -> [f64; 4] {
        match self {
            Self::Seg { bbox, .. } | Self::Circle { bbox, .. } => bbox,
        }
    }
}

fn seg_bound(ax: f64, ay: f64, bx: f64, by: f64, off: f64) -> Bound2d {
    let (vx, vy) = (bx - ax, by - ay);
    let len = vx.hypot(vy);
    let (dx, dy) = (vx / len, vy / len);
    let (nx, ny) = (-dy * off, dx * off);
    let (p0x, p0y, p1x, p1y) = (ax + nx, ay + ny, bx + nx, by + ny);
    Bound2d::Seg { ax: p0x, ay: p0y, dx, dy, len, bbox: [p0x.min(p1x), p0x.max(p1x), p0y.min(p1y), p0y.max(p1y)] }
}

fn circle_bound(cx: f64, cy: f64, rad: f64, sweep: Option<&ArcSweep>) -> Option<Bound2d> {
    if !(rad.is_finite() && rad > EPS) {
        return None;
    }
    let sw = sweep.map(|s| (s.a0, s.dir, s.span));
    Some(Bound2d::Circle { cx, cy, rad, sweep: sw, bbox: [cx - rad, cx + rad, cy - rad, cy + rad] })
}

fn in_sweep(cx: f64, cy: f64, sw: Option<(f64, f64, f64)>, px: f64, py: f64) -> bool {
    let Some((a0, dir, span)) = sw else { return true };
    if span >= std::f64::consts::TAU - 1e-6 {
        return true;
    }
    let ang = (py - cy).atan2(px - cx);
    let delta = (if dir >= 0.0 { ang - a0 } else { a0 - ang }).rem_euclid(std::f64::consts::TAU);
    delta <= span + 1e-4 || delta >= std::f64::consts::TAU - 1e-4
}

pub(super) fn same_frame(a: Frame, b: Frame) -> bool {
    a.t == b.t && !(0..3).any(|r| (0..3).any(|c| (a.q[r][c] - b.q[r][c]).abs() > 1e-6))
}

#[derive(Clone, Copy)]
pub(super) struct BoundMeta {
    pub(super) cut_id: usize,
    pub(super) bound: Bound2d,
    pub(super) frame: Frame,
    pub(super) z_hi: f64,
    pub(super) is_flat: bool,
    pub(super) out_n: (f64, f64),
}

fn push_seg_and_caps(cut_id: usize, frame: Frame, from: Point3, to: Point3, r: f64, is_flat: bool, out: &mut Vec<BoundMeta>) {
    let z_hi = from.z.max(to.z);
    let len = (to.x - from.x).hypot(to.y - from.y);
    if len > EPS && r > EPS {
        let (dx, dy) = ((to.x - from.x) / len, (to.y - from.y) / len);
        out.push(BoundMeta { cut_id, bound: seg_bound(from.x, from.y, to.x, to.y, r), frame, z_hi, is_flat, out_n: (-dy, dx) });
        out.push(BoundMeta { cut_id, bound: seg_bound(from.x, from.y, to.x, to.y, -r), frame, z_hi, is_flat, out_n: (dy, -dx) });
    }
    if r > EPS {
        for p in [from, to] {
            if let Some(b) = circle_bound(p.x, p.y, r, None) {
                out.push(BoundMeta { cut_id, bound: b, frame, z_hi, is_flat, out_n: (0.0, 0.0) });
            }
        }
    }
}

#[derive(Clone, Copy)]
struct SegKey {
    cut_id: usize,
    frame: Frame,
    from: Point3,
    to: Point3,
    r: f64,
    is_flat: bool,
}

pub(super) fn collect_all_bounds(cuts: &[&Cut]) -> Vec<BoundMeta> {
    let mut out = Vec::new();
    let mut run: Option<SegKey> = None;
    let flush = |run: &mut Option<SegKey>, out: &mut Vec<BoundMeta>| {
        if let Some(k) = run.take() {
            push_seg_and_caps(k.cut_id, k.frame, k.from, k.to, k.r, k.is_flat, out);
        }
    };
    for (cut_id, &cut) in cuts.iter().enumerate() {
        let (m, r) = (&cut.profile.motion, cut.profile.radius.max(0.0));
        if !m.is_finite() || !r.is_finite() {
            continue;
        }
        let is_flat = cut.profile.flat_endmill();
        if let Some(arc) = m.arc.filter(|a| a.plane.is_xy())
            && let Some(sw) = ArcSweep::of(m, arc)
        {
            flush(&mut run, &mut out);
            let z_hi = m.from.z.max(m.to.z);
            if let Some(b) = circle_bound(sw.ox, sw.oy, sw.rad + r, Some(&sw)) {
                out.push(BoundMeta { cut_id, bound: b, frame: cut.frame, z_hi, is_flat, out_n: (0.0, 0.0) });
            }
            if sw.rad > r + EPS
                && let Some(b) = circle_bound(sw.ox, sw.oy, sw.rad - r, Some(&sw))
            {
                out.push(BoundMeta { cut_id, bound: b, frame: cut.frame, z_hi, is_flat, out_n: (0.0, 0.0) });
            }
            for p in [sw.from, sw.to] {
                if let Some(b) = circle_bound(p.x, p.y, r, None) {
                    out.push(BoundMeta { cut_id, bound: b, frame: cut.frame, z_hi, is_flat, out_n: (0.0, 0.0) });
                }
            }
            continue;
        }
        if m.arc.is_none() && m.from.z == m.to.z {
            if let Some(ref mut cur) = run {
                let (dx1, dy1) = (cur.to.x - cur.from.x, cur.to.y - cur.from.y);
                let (dx2, dy2) = (m.to.x - m.from.x, m.to.y - m.from.y);
                let (len1, len2) = (dx1.hypot(dy1), dx2.hypot(dy2));
                let meets = (cur.to.x - m.from.x).abs() < 1e-6 && (cur.to.y - m.from.y).abs() < 1e-6 && (cur.to.z - m.from.z).abs() < 1e-6;
                let same_dir = len1 > EPS && len2 > EPS && ((dx1 * dy2 - dy1 * dx2).abs() <= 1e-6 * len1 * len2) && (dx1 * dx2 + dy1 * dy2 > 0.0);
                if meets && same_dir && cur.is_flat == is_flat && (cur.r - r).abs() < 1e-9 && cur.frame.q == cut.frame.q && cur.frame.t == cut.frame.t {
                    cur.to = m.to;
                    continue;
                }
            }
            flush(&mut run, &mut out);
            run = Some(SegKey { cut_id, frame: cut.frame, from: m.from, to: m.to, r, is_flat });
            continue;
        }
        flush(&mut run, &mut out);
        push_seg_and_caps(cut_id, cut.frame, m.from, m.to, r, is_flat, &mut out);
    }
    flush(&mut run, &mut out);
    out
}

/// Flat-endmill cut box in its own frame for fast interior-air culling.
pub(super) struct FlatCut<'a> {
    bbox: [f64; 4],
    z_floor: f64,
    cut: &'a Cut,
}

pub(super) fn collect_flat_cuts<'a>(cuts: &[&'a Cut]) -> Vec<FlatCut<'a>> {
    let mut out = Vec::new();
    for &cut in cuts {
        if !cut.profile.flat_endmill() || cut.profile.cone.is_some() {
            continue;
        }
        let m = &cut.profile.motion;
        let r = cut.profile.radius.max(0.0);
        if !(m.is_finite() && r > EPS) {
            continue;
        }
        let z_floor = m.from.z.min(m.to.z);
        let bbox = if let Some(arc) = m.arc.filter(|a| a.plane.is_xy())
            && let Some(sw) = ArcSweep::of(m, arc)
        {
            [sw.ox - sw.rad - r, sw.ox + sw.rad + r, sw.oy - sw.rad - r, sw.oy + sw.rad + r]
        } else {
            [m.from.x.min(m.to.x) - r, m.from.x.max(m.to.x) + r, m.from.y.min(m.to.y) - r, m.from.y.max(m.to.y) + r]
        };
        out.push(FlatCut { bbox, z_floor, cut });
    }
    out.sort_by(|a, b| a.bbox[0].total_cmp(&b.bbox[0]));
    out
}

/// True iff `(px, py)` at height `<= z_ref` is strictly inside a cylindrical
/// flat-endmill cut (so all material above `z_ref` was already milled away).
pub(super) fn in_flat_air(flats: &[FlatCut<'_>], frame: Frame, px: f64, py: f64, z_ref: f64) -> bool {
    for fc in flats {
        if fc.bbox[0] > px {
            break;
        }
        if fc.bbox[1] < px || fc.bbox[2] > py || fc.bbox[3] < py || fc.z_floor > z_ref + 1e-6 || !same_frame(fc.cut.frame, frame) {
            continue;
        }
        let m = &fc.cut.profile.motion;
        let r_in = (fc.cut.profile.radius - 2e-4).max(0.0);
        if let Some(arc) = m.arc.filter(|a| a.plane.is_xy())
            && let Some(sw) = ArcSweep::of(m, arc)
        {
            let np = sw.nearest(px, py);
            if (px - np.x).hypot(py - np.y) < r_in {
                return true;
            }
            continue;
        }
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > EPS { (((px - m.from.x) * dx + (py - m.from.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        if (px - (m.from.x + t * dx)).hypot(py - (m.from.y + t * dy)) < r_in {
            return true;
        }
    }
    false
}

pub(super) fn seg_seg_cross(a: BoundMeta, b: BoundMeta, max_gap: f64, out: &mut Vec<(f64, f64, [f64; 4])>) {
    let (
        Bound2d::Seg { ax: ax0, ay: ay0, dx: dx0, dy: dy0, len: l0, .. },
        Bound2d::Seg { ax: ax1, ay: ay1, dx: dx1, dy: dy1, len: l1, .. },
    ) = (a.bound, b.bound)
    else {
        return;
    };
    let det = dx0 * dy1 - dy0 * dx1;
    let (rx, ry) = (ax1 - ax0, ay1 - ay0);
    if det.abs() > 1e-6 {
        let t0 = (rx * dy1 - ry * dx1) / det;
        let t1 = (rx * dy0 - ry * dx0) / det;
        if t0 >= -1e-4 && t0 <= l0 + 1e-4 && t1 >= -1e-4 && t1 <= l1 + 1e-4 {
            out.push((ax0 + t0 * dx0, ay0 + t0 * dy0, [dx0, dy0, dx1, dy1]));
        }
        return;
    }
    if !(a.is_flat && b.is_flat && a.out_n.0 * b.out_n.0 + a.out_n.1 * b.out_n.1 < -0.5) {
        return;
    }
    let gap = rx * a.out_n.0 + ry * a.out_n.1;
    if gap > EPS && gap < max_gap {
        let proj0 = (ax1 - ax0) * dx0 + (ay1 - ay0) * dy0;
        let proj1 = proj0 + l1 * (dx0 * dx1 + dy0 * dy1);
        let (ov0, ov1) = (proj0.min(proj1).max(0.0), proj0.max(proj1).min(l0));
        if ov1 > ov0 {
            let tm = 0.5 * (ov0 + ov1);
            out.push((ax0 + tm * dx0 + 0.5 * gap * a.out_n.0, ay0 + tm * dy0 + 0.5 * gap * a.out_n.1, [0.0; 4]));
        }
    }
}

pub(super) fn seg_circle_cross(s: Bound2d, c: Bound2d, out: &mut Vec<(f64, f64, [f64; 4])>) {
    let (Bound2d::Seg { ax, ay, dx, dy, len, .. }, Bound2d::Circle { cx, cy, rad, sweep, .. }) = (s, c) else {
        return;
    };
    let (fx, fy) = (ax - cx, ay - cy);
    let b = fx * dx + fy * dy;
    let disc = b * b - (fx * fx + fy * fy - rad * rad);
    if disc < -1e-9 {
        return;
    }
    let root = disc.max(0.0).sqrt();
    for t in [-b - root, -b + root] {
        if t >= -1e-4 && t <= len + 1e-4 {
            let (px, py) = (ax + t * dx, ay + t * dy);
            if in_sweep(cx, cy, sweep, px, py) {
                out.push((px, py, [0.0; 4]));
            }
        }
    }
}

pub(super) fn circle_circle_cross(a: Bound2d, b: Bound2d, out: &mut Vec<(f64, f64, [f64; 4])>) {
    let (
        Bound2d::Circle { cx: x0, cy: y0, rad: r0, sweep: s0, .. },
        Bound2d::Circle { cx: x1, cy: y1, rad: r1, sweep: s1, .. },
    ) = (a, b)
    else {
        return;
    };
    let d = (x1 - x0).hypot(y1 - y0);
    if d < EPS || d > r0 + r1 + 1e-4 || d < (r0 - r1).abs() - 1e-4 {
        return;
    }
    let a_dist = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d);
    let h = (r0 * r0 - a_dist * a_dist).max(0.0).sqrt();
    let (ex, ey) = ((x1 - x0) / d, (y1 - y0) / d);
    let (mx, my) = (x0 + a_dist * ex, y0 + a_dist * ey);
    for sign in [-1.0, 1.0] {
        let (px, py) = (mx + sign * h * (-ey), my + sign * h * ex);
        if in_sweep(x0, y0, s0, px, py) && in_sweep(x1, y1, s1, px, py) {
            out.push((px, py, [0.0; 4]));
        }
    }
}
