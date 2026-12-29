//! #9769: leaning-cut stock removal for law (d7) (`rapid_stack_lean`).
//!
//! Law (d7) builds `Rest` across the whole path, and `Rest` treats every cut as
//! an infinite upright column above its tip. When an earlier cut leaned, that
//! column cleared standing stock above the leaning cutter. This module keeps
//! upright cuts in `Rest` and models leaning cuts by the tilted volume their
//! flutes actually swept (cylinder plus ball tip when applicable), never
//! over-clearing standing metal above the tool.
//!
//! #9395: a tip that is no full ball (a bull nose, a point, a taper) is read from
//! the convex body of the flutes, on the cuts of one pose, and only for what the
//! cylinders leave. The model excess is on the cut as it is on the rapid: the same
//! tool cut and goes back. So a wall between two cuts that is thinner than twice
//! the excess is not seen.
//!
//! Provenance: our own swept-cylinder / swept-sphere coverage math for `Rest`
//! separation; no vendor material consulted.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack_lean::flutes::Flutes;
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
    /// What each radius is grown by: the model excess.
    grow: f64,
    s0: f64,
    s1: f64,
    ball_r: Option<f64>,
    /// A tip under `s0` that [`LeaningCuts::tip`] reads.
    tip: bool,
}

impl CutShape {
    fn from_context(cx: &VerifyContext<'_>) -> Option<(Self, Option<Flutes>)> {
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
        let grow = cx.model_excess.max(0.0);
        // A pilot is read larger than it is, and that is no proof of a cut.
        let tip = if is_ball || tip_h == 0.0 || c.pilot.is_some() { None } else { Flutes::of(&c, grow).filter(Flutes::is_convex) };
        if s1 <= tip_h && !is_ball && tip.is_none() {
            return None;
        }
        Some((Self { r, grow, s0: tip_h, s1, ball_r: is_ball.then_some(r), tip: tip.is_some() }, tip))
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
    /// The whole flutes swept this space, their tip too.
    whole: bool,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Piece {
    fn new(at: usize, p0: Point3, p1: Point3, a: [f64; 3], shape: CutShape, shrink_r: f64, shrink_s: f64) -> Option<Self> {
        let (r, s0, s1) = (shape.r + shape.grow - shrink_r, shape.s0 + shrink_s, shape.s1 - shrink_s);
        let ball = shape.ball_r.and_then(|br| {
            let eff = br + shape.grow - shrink_r;
            (eff > 0.0).then_some((br, eff))
        });
        let cyl_ok = r > 0.0 && s1 > s0;
        let whole = shape.tip && shrink_r == 0.0 && shrink_s == 0.0;
        if !cyl_ok && ball.is_none() && !whole {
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
            if whole {
                expand(p.x, p.y, shape.r + shape.grow);
                expand(p.x + shape.s1 * a[0], p.y + shape.s1 * a[1], shape.r + shape.grow);
            }
            if let Some((off, br)) = ball {
                expand(p.x + off * a[0], p.y + off * a[1], br);
            }
        }
        (min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite())
            .then_some(Self { at, p0, p1, a, r, s0, s1, ball, whole, min_x, max_x, min_y, max_y })
    }

    fn near(&self, q: Point2) -> bool {
        q.x >= self.min_x && q.x <= self.max_x && q.y >= self.min_y && q.y <= self.max_y
    }

    fn z_span(&self, q: Point2, out: &mut Vec<(f64, f64)>) {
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
    /// The convex flutes, where their tip is no full ball.
    tip: Option<Flutes>,
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<usize>>,
}

impl LeaningCuts {
    pub(super) fn empty() -> Self {
        Self { pieces: Vec::new(), tip: None, x0: 0.0, y0: 0.0, cell: 1.0, nx: 0, ny: 0, cells: Vec::new() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    pub(super) fn new(path: &Toolpath, poses: &[(Pose, Pose)], cx: &VerifyContext<'_>) -> Self {
        let Some((shape, tip)) = CutShape::from_context(cx) else {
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
        Self { pieces, tip, x0: min_x, y0: min_y, cell, nx, ny, cells }
    }

    /// Returns `true` when the leaning cuts before move `at` sweep clean, at `q`,
    /// each of the `spans` below `standing_top`. A span that
    /// only the excess brings into the metal is asked at its foot. The latest cut
    /// is asked first: a rapid goes most often through what it cut.
    pub(super) fn covers_bands(
        &self,
        q: Point2,
        at: usize,
        spans: impl Iterator<Item = (f64, f64)>,
        (excess, z_tol): (f64, f64),
        standing_top: f64,
    ) -> bool {
        if self.is_empty() {
            return false;
        }
        let mut gaps: Vec<(f64, f64)> = spans.collect();
        if gaps.is_empty() || !(standing_top.is_finite() && gaps.iter().all(|g| g.0.is_finite() && g.1.is_finite())) {
            return false;
        }
        gaps.retain(|g| standing_top > g.0 - excess + z_tol);
        gaps.iter_mut().for_each(|g| g.1 = g.1.min(standing_top).max(g.0));
        join(&mut gaps);
        let tol = z_tol.max(0.0);
        let mut cut = Vec::new();
        for piece in self.before(q, at) {
            if gaps.is_empty() {
                return true;
            }
            piece.z_span(q, &mut cut);
            cut.drain(..).for_each(|c| take_out(&mut gaps, c, tol));
        }
        // What the cylinders leave, in the tip: a line meets a convex space in one piece.
        let in_tip = |&(lo, hi): &(f64, f64)| {
            let Some(tip) = &self.tip else { return false };
            let holds = |p: &Piece, z: f64| tip.sweep_holds((p.p0, p.p1), &p.a, Point3::new(q.x, q.y, z), tol);
            self.before(q, at).any(|p| p.whole && holds(p, lo) && holds(p, hi))
        };
        gaps.iter().all(in_tip)
    }

    /// The pieces before move `at` whose plan box holds `q`, the latest first.
    fn before(&self, q: Point2, at: usize) -> impl Iterator<Item = &Piece> {
        let (fx, fy) = ((q.x - self.x0) / self.cell, (q.y - self.y0) / self.cell);
        let on = fx >= 0.0 && fy >= 0.0 && fx < self.nx as f64 && fy < self.ny as f64;
        let cell = if on { self.cells.get((fy as usize) * self.nx + (fx as usize)) } else { None };
        cell.into_iter().flatten().rev().filter_map(|&i| self.pieces.get(i)).filter(move |p| p.at < at && p.near(q))
    }
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Sort the `gaps` and make one of those that overlap.
fn join(gaps: &mut Vec<(f64, f64)>) {
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    gaps.dedup_by(|next, last| {
        let joins = next.0 <= last.1;
        if joins {
            last.1 = last.1.max(next.1);
        }
        joins
    });
}

/// Take what `cut` holds out of the `gaps`, `tol` past each of its ends.
fn take_out(gaps: &mut Vec<(f64, f64)>, cut: (f64, f64), tol: f64) {
    let (lo, hi) = (cut.0 - tol, cut.1 + tol);
    if !(lo.is_finite() && hi.is_finite()) {
        return;
    }
    let mut over = Vec::new();
    gaps.retain_mut(|g| {
        if lo > g.1 || hi < g.0 {
            return true;
        }
        match (lo <= g.0, hi >= g.1) {
            (true, true) => return false,
            (true, false) => g.0 = hi,
            (false, true) => g.1 = lo,
            (false, false) => {
                over.push((hi, g.1));
                g.1 = lo;
            }
        }
        true
    });
    gaps.append(&mut over);
}
