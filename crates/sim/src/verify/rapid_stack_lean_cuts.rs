//! #9769: leaning-cut stock removal for law (d7) (`rapid_stack_lean`).
//!
//! Law (d7) builds `Rest` across the whole path, and `Rest` treats every cut as
//! an infinite upright column above its tip. When an earlier cut leaned, that
//! column cleared standing stock above the leaning cutter. This module keeps
//! upright cuts in `Rest` and models leaning cuts by the tilted volume their
//! flutes actually swept (cylinder plus ball tip when applicable), never
//! over-clearing standing metal above the tool.
//!
//! **Never more than the real cut.** What a cut clears here hides metal, so each
//! doubt makes it smaller. A piece of an arc or of a turn is one straight sweep
//! at one pose, less the farthest that the real tool can stand off it: the
//! sagitta of the chord, and the proven swing of the pose. Where the way between
//! the two ends is not known (a turn that a machine can make either way round,
//! an arc at the limit of its chords) the cut clears the tool at its two ends
//! alone. A cutter that is not known clears nothing.
//!
//! #9395: a tip that is no full ball (a bull nose, a point) is read from the convex
//! body of the flutes, where the whole tool stood or went straight at one pose, and
//! only for what the cylinders leave. The model excess is on the cut as it is on
//! the rapid: the same tool cut and goes back. The caller asks the tool without the
//! excess too, against the real cut, so the excess hides no wall that the real tool
//! meets.
//!
//! Provenance: our own swept-cylinder / swept-sphere coverage math for `Rest`
//! separation; no vendor material consulted.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack_lean::flutes::Flutes;
use super::rapid_stack_lean_sweep::{Reading, swept_ball_span, swept_cyl_span};
use super::rapid_stack_lean_turn::{two_ways, unit};
use super::types::{Mode, VerifyContext};
use super::upright::is_upright;

use crate::cl::{MAX_ARC_CHORDS, Move, MoveKind, Toolpath, normalize_axis};
use crate::geo2d::Point2;
use crate::geometry::Point3;

const MAX_GRID_CELLS: usize = 250_000;
/// The least height that the cuts must clear at a band, mm.
const GRAZE: f64 = 1e-9;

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
    /// A tip under `s0` that [`LeaningCuts::tip`] reads.
    tip: bool,
    /// The model excess, for the box round a piece alone.
    excess: f64,
}

impl CutShape {
    /// `None` for a tool whose cutting shape is not known. The square cylinder that
    /// [`Cutter::judged`] puts in the place of a cutter it can not read is larger
    /// than the real one: safe where steel must not hit, wrong where it clears. A
    /// drawn outline is an outer bound too.
    fn from_context(cx: &VerifyContext<'_>) -> Option<(Self, Option<Flutes>)> {
        if cx.mode == Mode::Undercut {
            return None;
        }
        let real = cx.cutter?;
        let c = Cutter::judged(cx.tool, Some(real));
        let cutting = |c: Cutter| Cutter { body: None, neck: None, ..c };
        if cutting(c) != cutting(real) || c.outline.is_some() || c.undercut.is_some() || !c.radius.is_finite() || c.radius <= 0.0 || !c.flute_len.is_finite() || c.flute_len <= 0.0 {
            return None;
        }
        let r = c.radius;
        let is_ball = c.pilot.is_none()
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
        // A pilot is read larger than it is.
        let tip = if is_ball || tip_h == 0.0 || c.pilot.is_some() { None } else { Flutes::of(&c, 0.0) };
        Some((Self { r, s0: tip_h, s1, ball_r: is_ball.then_some(r), tip: tip.is_some(), excess: cx.model_excess.max(0.0) }, tip))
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
    min_z: f64,
    max_z: f64,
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
        let (mut min_z, mut max_z) = (f64::INFINITY, f64::NEG_INFINITY);
        let whole = shape.tip && shrink_r == 0.0 && shrink_s == 0.0;
        let mut expand = |p: Point3, s: f64, rad: f64| {
            let (cx, cy, cz, rad) = (p.x + s * a[0], p.y + s * a[1], p.z + s * a[2], rad + shape.excess);
            min_x = min_x.min(cx - rad);
            max_x = max_x.max(cx + rad);
            min_y = min_y.min(cy - rad);
            max_y = max_y.max(cy + rad);
            min_z = min_z.min(cz - rad);
            max_z = max_z.max(cz + rad);
        };
        for p in [p0, p1] {
            if cyl_ok {
                expand(p, s0, r);
                expand(p, s1, r);
            }
            if whole {
                expand(p, 0.0, shape.r);
            }
            if let Some((off, br)) = ball {
                expand(p, off, br);
            }
        }
        [min_x, max_x, min_y, max_y, min_z, max_z]
            .iter()
            .all(|v| v.is_finite())
            .then_some(Self { at, p0, p1, a, r, s0, s1, ball, whole, min_x, max_x, min_y, max_y, min_z, max_z })
    }

    /// Whether the box round this piece holds a part of the vertical line `q` in one
    /// of the heights `open`.
    fn near(&self, q: Point2, open: &[(f64, f64)]) -> bool {
        q.x >= self.min_x && q.x <= self.max_x && q.y >= self.min_y && q.y <= self.max_y && open.iter().any(|&(lo, hi)| self.min_z < hi && self.max_z > lo)
    }

    /// The heights on the vertical line `q` that this piece clears, `grow` wider: its
    /// flutes, its ball.
    fn spans(&self, q: Point2, grow: f64, how: Reading) -> [Option<(f64, f64)>; 2] {
        let flutes = (self.r > 0.0 && self.s1 > self.s0).then(|| swept_cyl_span(self.p0, self.p1, self.a, self.s0, self.s1, self.r + grow, q, how)).flatten();
        [flutes, self.ball.and_then(|(off, br)| swept_ball_span(self.p0, self.p1, self.a, off, br + grow, q, how))]
    }
}

/// The pieces that the leaning cut `m`, move `at`, clears.
fn pieces_of(at: usize, m: &Move, (p0, p1): (Pose, Pose), shape: CutShape, gouge_tol: f64, out: &mut Vec<Piece>) {
    let (Some(a0), Some(a1)) = (unit(p0), unit(p1)) else { return };
    let held = midpose::change(p0, p1).is_none();
    if m.arc.is_none() && held {
        out.extend(Piece::new(at, m.from, m.to, a0, shape, 0.0, 0.0));
        return;
    }
    // The tool stands at the two ends, whatever the way between them.
    out.extend(Piece::new(at, m.from, m.from, a0, shape, 0.0, 0.0));
    out.extend(Piece::new(at, m.to, m.to, a1, shape, 0.0, 0.0));
    // The tolerance that `midpose` cuts the chords by.
    let tol = if gouge_tol.is_finite() && gouge_tol > 0.0 { gouge_tol } else { 0.01 };
    if two_ways(a0, a1) || (m.arc.is_some() && m.segments3(tol).len() >= MAX_ARC_CHORDS) {
        return;
    }
    // How far a place of a chord is from the arc. At a held pose the nearest place of
    // the arc counts: the sagitta. In a turn the place of the same pose counts, and that
    // one also slips along the arc: less than 1.24 sagittas on a chord of up to a half
    // circle, and no more than the diameter, 2 `tol`, on a longer one.
    let off = match (m.arc, held) {
        (None, _) => 0.0,
        (Some(_), true) => tol,
        (Some(_), false) => 2.0 * tol,
    };
    let ivs = midpose::even_intervals(m, a0, a1, shape.s1, tol);
    let last = ivs.len().saturating_sub(1);
    for (k, iv) in ivs.iter().enumerate() {
        if !held && k < last {
            out.extend(Piece::new(at, iv.p1, iv.p1, iv.a1, shape, off, off));
        }
        // `swing` bounds each pose of the interval, not its ends alone. A place `s` up
        // the axis goes sideways by `s` swing or less, and along the axis by a radius
        // times swing and a term of the second order. No number gives no piece.
        let shrink_r = off + shape.s1 * iv.swing;
        let shrink_s = off + (shape.r + shape.s0 * iv.swing) * iv.swing;
        out.extend(Piece::new(at, iv.p0, iv.p1, iv.am, shape, shrink_r, shrink_s));
    }
}

/// Spatial index of leaning cutting pieces in the path.
pub(super) struct LeaningCuts {
    pieces: Vec<Piece>,
    /// The flutes, where their tip is no full ball.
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
            if m.kind != MoveKind::Rapid && !(pose_is_upright(p0) && pose_is_upright(p1)) && m.is_finite() {
                pieces_of(at, m, (p0, p1), shape, cx.gouge_tol, &mut pieces);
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

    /// Returns `true` when earlier leaning cuts sweep clean every placed band
    /// segment below `standing_top` at `q`. The `excess` is in the radius of the
    /// `spans`, and the cuts get it too.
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
        let mut spans = spans.peekable();
        let fallback = spans.peek().is_none().then_some(fallback);
        let mut open = Vec::new();
        for (lo, hi) in spans.chain(fallback) {
            let (foot, hi) = (lo + z_tol, hi - z_tol);
            if !(foot.is_finite() && hi.is_finite()) {
                return false;
            }
            if foot - excess < standing_top {
                // A graze has no height: the cuts must go past it. Metal that only the
                // excess reaches is asked at the foot of the band.
                open.push((foot, hi.min(standing_top).max(foot + GRAZE)));
            }
        }
        let mut open = merged(open);
        if open.is_empty() {
            return true;
        }
        // A line meets the convex sweep of the flutes in one piece, so its two ends prove it.
        let in_tip = |&(lo, hi): &(f64, f64)| {
            let Some(tip) = &self.tip else { return false };
            let holds = |p: &Piece, z: f64| tip.sweep_holds((p.p0, p.p1), &p.a, Point3::new(q.x, q.y, z), excess);
            let mut cuts = self.at(q).iter().rev().filter_map(|&i| self.pieces.get(i));
            cuts.any(|p| p.whole && p.at < at && p.near(q, &[(lo, hi)]) && holds(p, lo) && holds(p, hi))
        };
        // The newest cuts first: a rapid mostly goes where its tool just cut. The inner
        // spans are cheap and never too large, so a point in open air ends in that round.
        for how in [Reading::Inner, Reading::Exact] {
            for piece in self.at(q).iter().rev().filter_map(|&i| self.pieces.get(i)) {
                if piece.at >= at || !piece.near(q, &open) {
                    continue;
                }
                for span in piece.spans(q, excess, how).into_iter().flatten() {
                    open = less(&open, span);
                }
                if open.is_empty() {
                    return true;
                }
            }
            if open.iter().all(in_tip) {
                return true;
            }
        }
        false
    }

    /// The pieces in the grid cell of `q`.
    fn at(&self, q: Point2) -> &[usize] {
        let (fx, fy) = ((q.x - self.x0) / self.cell, (q.y - self.y0) / self.cell);
        if !(fx >= 0.0 && fy >= 0.0 && fx < self.nx as f64 && fy < self.ny as f64) {
            return &[];
        }
        self.cells.get((fy as usize) * self.nx + (fx as usize)).map_or(&[], Vec::as_slice)
    }
}

/// `spans` in order, those that touch as one.
fn merged(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in spans {
        match out.last_mut() {
            Some(l) if lo <= l.1 => l.1 = l.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// What is left of the heights `open` without `(lo, hi)`.
fn less(open: &[(f64, f64)], (lo, hi): (f64, f64)) -> Vec<(f64, f64)> {
    open.iter().flat_map(|&(a, b)| [(a, b.min(lo)), (a.max(hi), b)]).filter(|(a, b)| a < b).collect()
}

#[cfg(test)]
#[path = "rapid_stack_lean_cuts_tests.rs"]
mod tests;
