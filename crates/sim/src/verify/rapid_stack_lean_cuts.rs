//! #9769: leaning-cut stock removal for law (d7) (`rapid_stack_lean`).
//!
//! Law (d7) builds `Rest` across the whole path, and `Rest` treats every cut as
//! an infinite upright column above its tip. When an earlier cut leaned, that
//! column cleared standing stock above the leaning cutter. This module keeps
//! upright cuts in `Rest` and models leaning cuts by the tilted volume their
//! flutes actually swept (cylinder plus ball tip when applicable), never
//! over-clearing standing metal above the tool.
//!
//! Provenance: our own swept-cylinder / swept-sphere coverage math for `Rest`
//! separation; no vendor material consulted.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack_lean_sweep::{swept_ball_span, swept_cyl_span};
use super::types::{Mode, VerifyContext};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath, normalize_axis};
use crate::geo2d::Point2;
use crate::geometry::Point3;

const MAX_GRID_CELLS: usize = 250_000;

fn pose_is_upright(p: Pose) -> bool {
    p.is_none_or(|v| normalize_axis(v).is_some_and(|a| is_upright(&a)))
}

/// Returns a copy of `path` whose leaning cutting moves are marked `Rapid`
/// so `Rest` keeps only upright cuts (preserving move indices and `bodies`).
/// Returns `None` when no leaning cuts exist or in `Mode::Undercut`.
pub(super) fn upright_only_path(path: &Toolpath, poses: &[(Pose, Pose)], mode: Mode) -> Option<Toolpath> {
    if mode == Mode::Undercut {
        return None;
    }
    let has_leaning = path
        .moves
        .iter()
        .zip(poses)
        .any(|(m, &(p0, p1))| m.kind != MoveKind::Rapid && (!pose_is_upright(p0) || !pose_is_upright(p1)));
    if !has_leaning {
        return None;
    }
    let mut copy = path.clone();
    for (m, &(p0, p1)) in copy.moves.iter_mut().zip(poses) {
        if m.kind != MoveKind::Rapid && (!pose_is_upright(p0) || !pose_is_upright(p1)) {
            m.kind = MoveKind::Rapid;
        }
    }
    Some(copy)
}

#[derive(Clone, Copy)]
struct CutShape {
    r: f64,
    s0: f64,
    s1: f64,
    ball_r: Option<f64>,
}

impl CutShape {
    fn from_context(cx: &VerifyContext<'_>) -> Option<Self> {
        if cx.mode == Mode::Undercut {
            return None;
        }
        let c = Cutter::judged(cx.tool, cx.cutter);
        if c.undercut.is_some() || !c.radius.is_finite() || c.radius <= 0.0 || !c.flute_len.is_finite() || c.flute_len <= 0.0 {
            return None;
        }
        let r = c.radius;
        let is_ball = c.outline.is_none()
            && c.pilot.is_none()
            && c.tip_angle == 0.0
            && (c.corner_r - r).abs() <= 1e-6
            && c.flute_len >= 2.0 * r;
        let tip_h = if is_ball { r } else { c.tip_height() };
        if !tip_h.is_finite() || tip_h < 0.0 {
            return None;
        }
        let s1 = c.flute_len;
        if s1 <= tip_h && !is_ball {
            return None;
        }
        Some(Self { r, s0: tip_h, s1, ball_r: is_ball.then_some(r) })
    }
}

struct Piece {
    at: usize,
    p0: Point3,
    p1: Point3,
    a: [f64; 3],
    r: f64,
    s0: f64,
    s1: f64,
    ball: Option<(f64, f64)>,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Piece {
    fn new(at: usize, p0: Point3, p1: Point3, a: [f64; 3], shape: CutShape, shrink_r: f64, shrink_s: f64) -> Option<Self> {
        let (r, s0, s1) = (shape.r - shrink_r, shape.s0 + shrink_s, shape.s1 - shrink_s);
        let ball = shape.ball_r.and_then(|br| {
            let eff = br - shrink_r;
            (eff > 0.0).then_some((br, eff))
        });
        let cyl_ok = r > 0.0 && s1 > s0;
        if !cyl_ok && ball.is_none() {
            return None;
        }
        let (r, s0, s1) = if cyl_ok { (r, s0, s1) } else { (0.0, 0.0, 0.0) };
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let mut expand = |cx: f64, cy: f64, rad: f64| {
            min_x = min_x.min(cx - rad);
            max_x = max_x.max(cx + rad);
            min_y = min_y.min(cy - rad);
            max_y = max_y.max(cy + rad);
        };
        for p in [p0, p1] {
            if cyl_ok {
                expand(p.x + s0 * a[0], p.y + s0 * a[1], r);
                expand(p.x + s1 * a[0], p.y + s1 * a[1], r);
            }
            if let Some((off, br)) = ball {
                expand(p.x + off * a[0], p.y + off * a[1], br);
            }
        }
        (min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite())
            .then_some(Self { at, p0, p1, a, r, s0, s1, ball, min_x, max_x, min_y, max_y })
    }

    fn z_span(&self, q: Point2, out: &mut Vec<(f64, f64)>) {
        if q.x < self.min_x || q.x > self.max_x || q.y < self.min_y || q.y > self.max_y {
            return;
        }
        if self.r > 0.0 && self.s1 > self.s0
            && let Some(span) = swept_cyl_span(self.p0, self.p1, self.a, self.s0, self.s1, self.r, q)
        {
            out.push(span);
        }
        if let Some((off, br)) = self.ball
            && let Some(span) = swept_ball_span(self.p0, self.p1, self.a, off, br, q)
        {
            out.push(span);
        }
    }
}

/// Spatial index of leaning cutting pieces in the path.
pub(super) struct LeaningCuts {
    pieces: Vec<Piece>,
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<usize>>,
}

impl LeaningCuts {
    pub(super) fn empty() -> Self {
        Self { pieces: Vec::new(), x0: 0.0, y0: 0.0, cell: 1.0, nx: 0, ny: 0, cells: Vec::new() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    pub(super) fn new(path: &Toolpath, poses: &[(Pose, Pose)], cx: &VerifyContext<'_>) -> Self {
        let Some(shape) = CutShape::from_context(cx) else {
            return Self::empty();
        };
        let mut pieces = Vec::new();
        for (at, (m, &(p0, p1))) in path.moves.iter().zip(poses).enumerate() {
            if m.kind == MoveKind::Rapid || (pose_is_upright(p0) && pose_is_upright(p1)) || !(m.from.is_finite() && m.to.is_finite()) {
                continue;
            }
            let axis = |p: Pose| p.map_or(Some([0.0, 0.0, 1.0]), normalize_axis);
            let (Some(a0), Some(a1)) = (axis(p0), axis(p1)) else {
                continue;
            };
            if m.arc.is_none() && midpose::change(p0, p1).is_none() {
                if let Some(piece) = Piece::new(at, m.from, m.to, a0, shape, 0.0, 0.0) {
                    pieces.push(piece);
                }
                continue;
            }
            for iv in midpose::even_intervals(m, a0, a1, shape.s1, cx.gouge_tol) {
                for (pt, ax) in [(iv.p0, iv.a0), (iv.p1, iv.a1)] {
                    if let Some(p) = Piece::new(at, pt, pt, ax, shape, 0.0, 0.0) {
                        pieces.push(p);
                    }
                }
                let sag = dist3([iv.pm.x, iv.pm.y, iv.pm.z], [0.5 * (iv.p0.x + iv.p1.x), 0.5 * (iv.p0.y + iv.p1.y), 0.5 * (iv.p0.z + iv.p1.z)]);
                let da = dist3(iv.a0, iv.am).max(dist3(iv.a1, iv.am));
                if let Some(p) = Piece::new(at, iv.p0, iv.p1, iv.am, shape, sag + shape.s1 * da, sag + shape.r * da) {
                    pieces.push(p);
                }
            }
        }
        if pieces.is_empty() {
            return Self::empty();
        }
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in &pieces {
            min_x = min_x.min(p.min_x);
            max_x = max_x.max(p.max_x);
            min_y = min_y.min(p.min_y);
            max_y = max_y.max(p.max_y);
        }
        let (span_x, span_y) = ((max_x - min_x).max(1.0), (max_y - min_y).max(1.0));
        let mut cell = (shape.r * 2.0).max(2.0);
        while ((span_x / cell).ceil() as usize).saturating_mul((span_y / cell).ceil() as usize) > MAX_GRID_CELLS {
            cell *= 2.0;
        }
        let (nx, ny) = (((span_x / cell).ceil() as usize).max(1), ((span_y / cell).ceil() as usize).max(1));
        let mut cells = vec![Vec::new(); nx * ny];
        for (idx, p) in pieces.iter().enumerate() {
            let ix0 = (((p.min_x - min_x) / cell).floor().max(0.0) as usize).min(nx - 1);
            let ix1 = (((p.max_x - min_x) / cell).floor().max(0.0) as usize).min(nx - 1);
            let iy0 = (((p.min_y - min_y) / cell).floor().max(0.0) as usize).min(ny - 1);
            let iy1 = (((p.max_y - min_y) / cell).floor().max(0.0) as usize).min(ny - 1);
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    cells[iy * nx + ix].push(idx);
                }
            }
        }
        Self { pieces, x0: min_x, y0: min_y, cell, nx, ny, cells }
    }

    /// Returns `true` when earlier leaning cuts sweep clean every placed band
    /// segment below `standing_top` at `q`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn covers_bands(
        &self,
        q: Point2,
        at: usize,
        spans: impl Iterator<Item = (f64, f64)>,
        fallback: (f64, f64),
        excess: f64,
        z_tol: f64,
        standing_top: f64,
    ) -> bool {
        let mut intervals = Vec::new();
        self.collect_spans(q, at, &mut intervals);
        let mut matched = false;
        for (lo, hi) in spans {
            matched = true;
            let b_lo = lo - excess + z_tol;
            if standing_top > b_lo && !intervals_cover(&mut intervals, b_lo, (hi + excess).min(standing_top)) {
                return false;
            }
        }
        if matched {
            return true;
        }
        intervals_cover(&mut intervals, fallback.0 - excess + z_tol, (fallback.1 + excess).min(standing_top))
    }

    fn collect_spans(&self, q: Point2, at: usize, out: &mut Vec<(f64, f64)>) {
        if self.pieces.is_empty() || !(q.x.is_finite() && q.y.is_finite()) {
            return;
        }
        let (fx, fy) = ((q.x - self.x0) / self.cell, (q.y - self.y0) / self.cell);
        if fx < 0.0 || fy < 0.0 || fx >= self.nx as f64 || fy >= self.ny as f64 {
            return;
        }
        let cell_idx = (fy as usize) * self.nx + (fx as usize);
        for &idx in &self.cells[cell_idx] {
            let piece = &self.pieces[idx];
            if piece.at < at {
                piece.z_span(q, out);
            }
        }
    }
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn intervals_cover(intervals: &mut [(f64, f64)], lo: f64, hi: f64) -> bool {
    if intervals.is_empty() || !lo.is_finite() || !hi.is_finite() {
        return false;
    }
    if hi <= lo {
        return intervals.iter().any(|&(c_lo, c_hi)| c_lo <= lo && c_hi > lo);
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = lo;
    for &(c_lo, c_hi) in intervals.iter() {
        if !(c_lo.is_finite() && c_hi.is_finite()) || c_hi <= reach {
            continue;
        }
        if c_lo > reach {
            return false;
        }
        reach = reach.max(c_hi);
        if reach >= hi {
            return true;
        }
    }
    reach >= hi
}
