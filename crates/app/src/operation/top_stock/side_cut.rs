//! #8946: does the plan with the links over the carried stock cut more,
//! at any place, than the plan with the links of before? An entry that
//! starts higher is another entry: a helix or a ramp with another drop
//! for each turn, a longer ramp that walks a pass line the blended passes
//! never reach. So the two plans are read place by place, on a lattice
//! over the places where their cutting moves differ:
//! - the cut of one sideways move at a place is the height that stood
//!   there before the move, less the tool's end over that place;
//! - the plan over the stock is worse where its deepest such cut is deeper
//!   than the deepest of the plan of before at that place, or where it
//!   leaves the place lower.
//!
//! The stock at the start is the declared stock, lowered by the program
//! ahead. That program is read from a grid of columns, so each place is
//! read twice: with the highest and with the lowest column around it.
//! Worse in either reading is worse. A tool end that is not flat or
//! bull-nosed is not read: a plan that cuts otherwise is then worse.
//! Provenance: plane geometry of a flat or bull-nosed cutter swept along a
//! chord; no vendor material consulted.

use super::{Triangle, Z_TOL};
use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{Columns, Dexel};
use crate::tools::{Tool, ToolKind};
use std::collections::HashMap;

/// The pitch of the lattice (mm), where the places to read are few enough.
const PITCH: f64 = 0.1;
/// The most places read; a larger field is read on a coarser lattice.
const PLACES: f64 = 4.0e6;
/// The chord error of an arc (mm).
const CHORD: f64 = 0.01;

/// The corner radius of a tool end that [`cuts_more`] can read: 0 for a
/// flat end mill, the corner of a bull-nose; `None` for any other end.
pub(in crate::operation) fn nose(tool: &Tool) -> Option<f64> {
    match tool.kind {
        ToolKind::EndMill => Some(0.0),
        ToolKind::BullNose if tool.corner_r.is_finite() => Some(tool.corner_r.clamp(0.0, tool.diameter * 0.5)),
        _ => None,
    }
}

/// What the cuts are read against: the stock at the start and the tool.
pub(super) struct Start<'a> {
    pub stock: &'a [Triangle],
    /// The program ahead, as a grid of columns.
    pub prior: Option<&'a Dexel>,
    pub tool_r: f64,
    /// [`nose`] of the tool.
    pub nose: Option<f64>,
}

/// Does `raised` cut deeper sideways at any place than `before` does at
/// that place, or leave any place lower (see the module text)?
pub(super) fn cuts_more(raised: &[Move], before: &[Move], s: &Start) -> bool {
    let odd = odd_cuts(raised, before);
    if odd.is_empty() {
        return false;
    }
    let (Some(nose), Some(mut field)) = (s.nose, Field::over(&odd, s.tool_r)) else {
        return true;
    };
    field.stand(s);
    let (new, was) = (field.cut(raised, s.tool_r, nose), field.cut(before, s.tool_r, nose));
    new.iter().zip(&was).any(|(n, w)| (0..2).any(|i| n.deepest[i] > w.deepest[i] + Z_TOL || n.left[i] < w.left[i] - Z_TOL))
}

/// One cutting move as a key: its ends, and its arc.
fn key(mv: &Move) -> [u64; 9] {
    let [c, d, e] = mv.arc.map_or([0; 3], |a| [a.center.x.to_bits(), a.center.y.to_bits(), 1 + u64::from(a.ccw) + 2 * u64::from(a.plane.is_xy())]);
    let [x0, y0, z0, x1, y1, z1] = [mv.from.x, mv.from.y, mv.from.z, mv.to.x, mv.to.y, mv.to.z].map(f64::to_bits);
    [x0, y0, z0, x1, y1, z1, c, d, e]
}

/// The cutting moves that one plan has and the other has not. Where the
/// moves they share do not come in the same order, all of them: then no
/// place has the same cuts in both plans for sure.
fn odd_cuts<'a>(raised: &'a [Move], before: &'a [Move]) -> Vec<&'a Move> {
    let cuts = |moves: &'a [Move]| moves.iter().filter(|mv| mv.kind != MoveKind::Rapid).collect::<Vec<_>>();
    let (a, b) = (cuts(raised), cuts(before));
    let mut both: HashMap<[u64; 9], (usize, usize)> = HashMap::new();
    a.iter().for_each(|mv| both.entry(key(mv)).or_default().0 += 1);
    b.iter().for_each(|mv| both.entry(key(mv)).or_default().1 += 1);
    let split = |plan: &[&'a Move]| {
        let mut left: HashMap<[u64; 9], usize> = both.iter().map(|(k, (x, y))| (*k, (*x).min(*y))).collect();
        let (mut odd, mut shared) = (Vec::new(), Vec::new());
        for mv in plan {
            match left.get_mut(&key(mv)).filter(|n| **n > 0) {
                Some(n) => {
                    *n -= 1;
                    shared.push(key(mv));
                }
                None => odd.push(*mv),
            }
        }
        (odd, shared)
    };
    let ((mut odd, shared), (more, shared_before)) = (split(&a), split(&b));
    if shared != shared_before {
        return a.into_iter().chain(b).collect();
    }
    odd.extend(more);
    odd
}

/// What one plan did at one place, in the two readings of the stock: the
/// deepest cut of one sideways move, and the height it left.
#[derive(Clone, Copy)]
struct Cut {
    deepest: [f64; 2],
    left: [f64; 2],
}

/// The lattice of places within a tool radius of the odd cuts.
struct Field {
    x0: f64,
    y0: f64,
    pitch: f64,
    nx: usize,
    ny: usize,
    /// The places to read, and the stock that stands at each at the start
    /// (the highest and the lowest reading).
    read: Vec<bool>,
    stood: Vec<[f64; 2]>,
}

impl Field {
    fn over(odd: &[&Move], r: f64) -> Option<Field> {
        let chords: Vec<(Point3, Point3)> = odd.iter().flat_map(|mv| mv.segments3(CHORD)).collect();
        let ends = || chords.iter().flat_map(|(a, b)| [a, b]);
        let (lo, hi) = ends().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), p| ([lo[0].min(p.x), lo[1].min(p.y)], [hi[0].max(p.x), hi[1].max(p.y)]));
        let (w, h) = (hi[0] - lo[0] + 2.0 * r, hi[1] - lo[1] + 2.0 * r);
        if !(w.is_finite() && h.is_finite() && r.is_finite() && r > 0.0) {
            return None;
        }
        let pitch = PITCH.max((w * h / PLACES).sqrt());
        let (nx, ny) = ((w / pitch).ceil() as usize + 1, (h / pitch).ceil() as usize + 1);
        let mut f = Field { x0: lo[0] - r, y0: lo[1] - r, pitch, nx, ny, read: Vec::new(), stood: Vec::new() };
        let mut read = vec![false; nx * ny];
        for (a, b) in &chords {
            for k in f.under(*a, *b, r + pitch, |k, p| end_over(*a, *b, p, r + pitch, 0.0).is_finite().then_some(k)) {
                if let Some(on) = read.get_mut(k) {
                    *on = true;
                }
            }
        }
        f.read = read;
        Some(f)
    }

    fn at(&self, k: usize) -> Point2 {
        Point2::new(self.x0 + ((k % self.nx) as f64 + 0.5) * self.pitch, self.y0 + ((k / self.nx) as f64 + 0.5) * self.pitch)
    }

    /// The places in the box of the chord `a`-`b` grown by `r`, mapped by `f`.
    fn under<T>(&self, a: Point3, b: Point3, r: f64, f: impl Fn(usize, Point2) -> Option<T>) -> Vec<T> {
        let span = |lo: f64, hi: f64, o: f64, n: usize| {
            let (i, j) = (((lo - r - o) / self.pitch).floor().max(0.0) as usize, ((hi + r - o) / self.pitch).ceil().max(0.0) as usize);
            i.min(n)..j.min(n)
        };
        let (xs, ys) = (span(a.x.min(b.x), a.x.max(b.x), self.x0, self.nx), span(a.y.min(b.y), a.y.max(b.y), self.y0, self.ny));
        ys.flat_map(|iy| xs.clone().map(move |ix| iy * self.nx + ix)).filter_map(|k| f(k, self.at(k))).collect()
    }

    /// Read the stock at the start under each place.
    fn stand(&mut self, s: &Start) {
        let mut raw = vec![f64::NEG_INFINITY; self.read.len()];
        for t in s.stock {
            let (u, v) = (t.b - t.a, t.c - t.a);
            let det = u.x * v.y - u.y * v.x;
            if det.abs() <= 1e-12 {
                continue;
            }
            let (lo, hi) = (Point3::new(t.a.x.min(t.b.x).min(t.c.x), t.a.y.min(t.b.y).min(t.c.y), 0.0), Point3::new(t.a.x.max(t.b.x).max(t.c.x), t.a.y.max(t.b.y).max(t.c.y), 0.0));
            let tops = self.under(lo, hi, self.pitch, |k, p| {
                let (x, y) = (p.x - t.a.x, p.y - t.a.y);
                let (i, j) = ((x * v.y - y * v.x) / det, (u.x * y - u.y * x) / det);
                (self.read.get(k) == Some(&true) && i >= -1e-9 && j >= -1e-9 && i + j <= 1.0 + 1e-9).then_some((k, t.a.z + i * u.z + j * v.z))
            });
            for (k, z) in tops {
                if let Some(top) = raw.get_mut(k).filter(|top| z > **top) {
                    *top = z;
                }
            }
        }
        let cols = s.prior.map(Columns::of_grid);
        self.stood = raw
            .iter()
            .enumerate()
            .map(|(k, top)| {
                let Some(cols) = cols.as_ref().filter(|_| self.read.get(k) == Some(&true) && top.is_finite()) else {
                    return [*top; 2];
                };
                let (p, e) = (self.at(k), cols.cell());
                let around = [-e, 0.0, e].into_iter().flat_map(|dx| [-e, 0.0, e].map(|dy| cols.top_over(Point2::new(p.x + dx, p.y + dy)).filter(|z| z.is_finite())));
                let (hi, lo) = around.fold((f64::NEG_INFINITY, f64::INFINITY), |(hi, lo), z| (hi.max(z.unwrap_or(f64::INFINITY)), lo.min(z.unwrap_or(f64::INFINITY))));
                [top.min(hi), top.min(lo)]
            })
            .collect();
    }

    /// Cut the stock with the cutting moves of `moves`, move by move.
    fn cut(&self, moves: &[Move], r: f64, nose: f64) -> Vec<Cut> {
        let mut out: Vec<Cut> = self.stood.iter().map(|h| Cut { deepest: [0.0; 2], left: *h }).collect();
        let (mut low, mut hit) = (vec![f64::INFINITY; out.len()], Vec::new());
        for mv in moves.iter().filter(|mv| mv.kind != MoveKind::Rapid) {
            let sideways = mv.arc.is_some() || (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) > Z_TOL;
            for (a, b) in mv.segments3(CHORD) {
                let ends = self.under(a, b, r, |k, p| (self.read.get(k) == Some(&true)).then(|| (k, end_over(a, b, p, r, nose))).filter(|(_, z)| z.is_finite()));
                for (k, z) in ends {
                    let Some(at) = low.get_mut(k) else { continue };
                    if at.is_infinite() {
                        hit.push(k);
                    }
                    *at = at.min(z);
                }
            }
            for k in hit.drain(..) {
                let (Some(z), Some(c)) = (low.get_mut(k).map(|z| std::mem::replace(z, f64::INFINITY)), out.get_mut(k)) else { continue };
                for i in 0..2 {
                    if z < c.left[i] {
                        if sideways {
                            c.deepest[i] = c.deepest[i].max(c.left[i] - z);
                        }
                        c.left[i] = z;
                    }
                }
            }
        }
        out
    }
}

/// The lowest height of the tool's end over the place `p` while the tool
/// goes from `a` to `b`; infinite where the tool never stands over `p`.
fn end_over(a: Point3, b: Point3, p: Point2, r: f64, nose: f64) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let (ex, ey) = (a.x - p.x, a.y - p.y);
    let (run, off, along) = (dx * dx + dy * dy, ex * ex + ey * ey - r * r, ex * dx + ey * dy);
    let (t0, t1) = if run < 1e-18 {
        if off > 0.0 {
            return f64::INFINITY;
        }
        (0.0, 1.0)
    } else {
        let root = along * along - run * off;
        if root < 0.0 {
            return f64::INFINITY;
        }
        (((-along - root.sqrt()) / run).max(0.0), ((-along + root.sqrt()) / run).min(1.0))
    };
    if t0 > t1 {
        return f64::INFINITY;
    }
    if nose <= 0.0 {
        return a.z + (dz * t0).min(dz * t1);
    }
    // A bull-nose: the corner stands over the place by its own arc.
    let at = |t: f64| {
        let q = (ex + dx * t).hypot(ey + dy * t).min(r);
        let u = (q - (r - nose)).clamp(0.0, nose);
        a.z + dz * t + nose - (nose * nose - u * u).max(0.0).sqrt()
    };
    let nearest = if run < 1e-18 { t0 } else { (-along / run).clamp(t0, t1) };
    (0..=8).map(|i| at(t0 + (t1 - t0) * f64::from(i) / 8.0)).fold(at(nearest), f64::min)
}

#[cfg(test)]
#[path = "side_cut_tests.rs"]
mod tests;
