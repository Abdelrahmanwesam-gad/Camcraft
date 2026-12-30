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
//!   about the axis ([`ThreadWall`]), and no other wall that the drill cuts.
//!   A hole that is drawn wider (a pilot hole at its real size) gets no
//!   credit: a drill wider than that wall cuts the part;
//! - the thread goes into each feature that draws that wall and that the drill
//!   cuts ([`unthreaded_wall`], #10070): a second ear under the threaded one
//!   is a hole of its own;
//! - the column's centre lies in the ring from `reach` to the drill;
//! - the model's top there is the mouth of that wall (or the chamfer or
//!   fillet round it, up to one pitch high), above the wall's foot.
//!
//! The floor is the foot of the wall where the part goes on under it (less
//! the height of the drill's point there). Where the wall is open below, it
//! is the drill's tip, but never lower than the next surface under the foot
//! (the floor of a room or of a relief under the thread).
//! Everything else keeps the model's verdict.

use super::carry::mirror_z;
use super::deviate::Deviation;
use super::dexel::Dexel;
use super::edge_break::credit_floors;
use super::kernel::part_surface;

use crate::geometry::{Point3, Triangle};

/// The most a wall vertex may stand off the thread's minor radius and still
/// be that wall, mm: the hole recogniser's own fit limit. A small thread
/// has a smaller limit ([`ThreadWall::fit`]).
pub const WALL_FIT: f64 = super::true_bore::BORE_FIT_LIMIT;

/// The steepness of a facet of the thread's wall: the most its unit normal
/// may lean to Z.
const WALL_LEAN: f64 = 0.2;

/// The same for a wall that refuses the credit. It is less, so that the
/// steep first facets of a fillet at the mouth are not a second hole.
const OTHER_LEAN: f64 = 0.05;

/// Two crossings of one column nearer than this are one surface, mm.
const SAME_Z: f64 = 1e-6;

/// Two pieces of a wall nearer than this in Z are one feature, mm: more than
/// the noise of an import, and less than a gap that a person draws.
const SAME_FEATURE: f64 = 1e-3;

/// A radius the model may draw a thread's hole at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadWall {
    /// The thread's basic minor radius, or the nominal radius of a declared
    /// wire insert.
    pub r: f64,
    /// How far a vertex may stand off `r`, mm. It must be less than the step
    /// from D1 to the pilot hole of the thread, or that hole reads as D1.
    pub fit: f64,
    /// The thread's pitch: the most the mouth (or the foot) of the hole may
    /// rise (or fall) from the wall inside the drill's ring.
    pub pitch: f64,
    /// #10070: the lowest and the highest Z that the thread is cut at. The
    /// top is `+inf` for a tap: it cuts all that it goes through.
    pub thread: [f64; 2],
    /// The Z of the mouth of the thread's own hole.
    pub entry: f64,
}

impl ThreadWall {
    fn has(&self, r: f64) -> bool {
        (r - self.r).abs() <= self.fit
    }

    /// The same wall in a frame that stands `dz` lower.
    #[must_use]
    pub fn raised(self, dz: f64) -> Self {
        Self { thread: self.thread.map(|z| z + dz), entry: self.entry + dz, ..self }
    }

    /// Whether the feature from `lo` to `hi` is the hole that the thread
    /// starts in, and the thread goes into it: the first one under the entry,
    /// with its wall not more than one pitch (a chamfer) under it. A thread
    /// that is less than one pitch deep is a thread of that hole too.
    /// `stands` is each wall that the drill cuts, straight and drafted: a
    /// feature under any of them is not the first one.
    fn starts_in(&self, [lo, hi]: [f64; 2], stands: &[[f64; 2]]) -> bool {
        lo < self.entry
            && !stands.iter().any(|above| above[0] > hi + SAME_FEATURE && above[0] < self.entry)
            && hi + self.pitch + SAME_FEATURE >= self.entry
            && self.thread[1].min(hi) - self.thread[0].max(lo) > SAME_FEATURE
    }

    /// Whether the thread goes at least one pitch into the feature from `lo`
    /// to `hi`, or through all of a thinner one.
    fn threads(&self, [lo, hi]: [f64; 2]) -> bool {
        self.thread[1].min(hi) - self.thread[0].max(lo) >= self.pitch.min(hi - lo) - SAME_FEATURE
    }
}

/// One tap-drilled bore, in the verdict's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapBore {
    /// The axis.
    pub x: f64,
    pub y: f64,
    /// Where the model must draw the wall.
    pub wall: ThreadWall,
    /// The drill's true radius.
    pub drill: f64,
    /// The drill's radius less the thread's allowance: the credit starts
    /// here. For a drill under the top of the band this is inside the drawn
    /// wall, so that the slivers between the chords of a coarse hole and its
    /// true circle are in the ring too.
    pub reach: f64,
    /// The rise of the drill's point per mm of radius (0 for a flat one).
    pub cot: f64,
    /// The lowest the drill's tip goes on this axis.
    pub tip: f64,
}

/// The wall of a bore as the model draws it, and the facets near it.
struct Drawn<'a> {
    bore: &'a TapBore,
    lo: f64,
    hi: f64,
    near: Vec<&'a Triangle>,
}

impl TapBore {
    /// Finite, and a drill wider than what the credit starts at.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        let w = self.wall;
        [self.x, self.y, w.r, w.fit, w.pitch, w.thread[0], w.entry, self.drill, self.reach, self.cot, self.tip].iter().all(|v| v.is_finite())
            && w.thread[1] > w.thread[0]
            && w.r > 0.0
            && w.fit >= 0.0
            && w.pitch >= 0.0
            && self.reach > 0.0
            && self.drill > self.reach
            && self.cot >= 0.0
    }

    /// The model's wall at [`Self::wall`], or `None` when the model draws no
    /// such wall round at least half of the axis, or draws another wall that
    /// this drill cuts, or draws it at a feature that none of `threads` (the
    /// walls of the threads on this axis) goes into.
    fn drawn<'a>(&'a self, facets: &'a [Triangle], threads: &[ThreadWall], tol: f64) -> Option<Drawn<'a>> {
        // The reduced drill cuts a wall just inside `reach` by less than `tol`,
        // and no other verdict names it: that wall is read here too.
        let (at, ring) = ([self.x, self.y], [self.reach - tol, self.drill - tol]);
        if other_wall(facets, at, &[self.wall], ring, self.tip)
            || unthreaded_wall(facets, at, self.wall, threads, ring, self.tip + self.wall.r * self.cot + tol)
        {
            return None;
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut angles = Vec::new();
        for t in facets {
            let Some(r) = steep_radii(t, self.x, self.y, WALL_LEAN) else { continue };
            if !r.iter().all(|r| self.wall.has(*r)) {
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
        if gap > std::f64::consts::PI + 1e-6 || hi <= lo {
            return None;
        }
        let out = self.drill + 1.0;
        let clear = |v: [f64; 3], c: f64| v.iter().all(|v| *v > c + out) || v.iter().all(|v| *v < c - out);
        let near = facets.iter().filter(|t| !clear([t.a.x, t.b.x, t.c.x], self.x) && !clear([t.a.y, t.b.y, t.c.y], self.y)).collect();
        Some(Drawn { bore: self, lo, hi, near })
    }
}

impl Drawn<'_> {
    /// What stands under the foot of the wall at `(x, y)`: `Some(z)` when the
    /// wall is open below and the next surface is at `z` (`-inf` for none),
    /// `None` when the part goes on under the foot. `bottom`, the underside
    /// of the whole part there, decides where the facets are no closed solid.
    fn open_to(&self, x: f64, y: f64, bottom: f64, tol: f64) -> Option<f64> {
        let foot = self.lo - self.bore.wall.pitch - tol;
        let whole = || (bottom >= foot).then_some(f64::NEG_INFINITY);
        let Some(solid) = solid_spans(&self.near, x, y) else { return whole() };
        // The lowest part of the solid that stands beside the wall.
        let Some(at) = solid.iter().rposition(|(top, _)| *top > self.lo + tol) else { return whole() };
        (solid[at].1 >= foot).then(|| solid.get(at + 1).map_or(f64::NEG_INFINITY, |(top, _)| *top))
    }
}

/// The solid of `facets` on the vertical line at `(x, y)`, from the top
/// down, as (top, bottom) pairs; `None` when the facets close no solid there.
fn solid_spans(facets: &[&Triangle], x: f64, y: f64) -> Option<Vec<(f64, f64)>> {
    // (z, whether the surface looks up).
    let mut hits: Vec<(f64, bool)> = facets.iter().filter_map(|t| crossing(t, x, y)).collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    // A line through a shared edge meets the two facets of one surface.
    hits.dedup_by(|a, b| a.1 == b.1 && (a.0 - b.0).abs() <= SAME_Z);
    let (mut spans, mut depth, mut top) = (Vec::new(), 0usize, 0.0);
    for (z, up) in hits {
        if up {
            if depth == 0 {
                top = z;
            }
            depth += 1;
        } else {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                spans.push((top, z));
            }
        }
    }
    (depth == 0 && !spans.is_empty()).then_some(spans)
}

/// Where the vertical line at `(x, y)` meets `t`, and whether `t` looks up.
fn crossing(t: &Triangle, x: f64, y: f64) -> Option<(f64, bool)> {
    let side = |ax: f64, ay: f64, bx: f64, by: f64| (bx - ax) * (y - ay) - (by - ay) * (x - ax);
    let area = (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x);
    if !area.is_finite() || area.abs() < 1e-12 {
        return None;
    }
    let (a, b, c) = (side(t.b.x, t.b.y, t.c.x, t.c.y) / area, side(t.c.x, t.c.y, t.a.x, t.a.y) / area, side(t.a.x, t.a.y, t.b.x, t.b.y) / area);
    let z = a * t.a.z + b * t.b.z + c * t.c.z;
    (a >= -1e-9 && b >= -1e-9 && c >= -1e-9 && z.is_finite()).then_some((z, area > 0.0))
}

/// The distances of a steep facet's three vertices from the axis at
/// `(x, y)`; `None` for a facet that leans more than `lean`, or is
/// degenerate.
fn steep_radii(t: &Triangle, x: f64, y: f64, lean: f64) -> Option<[f64; 3]> {
    if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
        return None;
    }
    let u = [t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z];
    let v = [t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (len > 1e-12 && n[2].abs() <= lean * len).then(|| [t.a, t.b, t.c].map(|p| (p.x - x).hypot(p.y - y)))
}

/// Whether `facets` draw a steep wall about the axis `at` that stands
/// between the radii `ring` (what the credit starts at, and the drill), above
/// the drill's `tip`, and that is none of the thread's own `walls`: the
/// drill cuts a hole that is not drawn at its thread's minor diameter.
///
/// The straight wall of a shoulder beside the mouth is such a wall too. Its
/// vertices stand far from the axis, so its nearest distance is read. Only a
/// wall that rises above the thread's own is asked: a bore or a room that
/// crosses the hole lower down is part of what the thread goes through.
#[must_use]
pub fn other_wall(facets: &[Triangle], at: [f64; 2], walls: &[ThreadWall], ring: [f64; 2], tip: f64) -> bool {
    if walls.is_empty() {
        return false;
    }
    let top = |t: &Triangle| t.a.z.max(t.b.z).max(t.c.z);
    let own = |r: &f64| walls.iter().any(|w| w.has(*r));
    let steep = || facets.iter().filter(|t| top(t) > tip).filter_map(|t| steep_radii(t, at[0], at[1], OTHER_LEAN).map(|r| (t, r)));
    if steep().any(|(_, r)| r.iter().all(|r| *r > ring[0] && *r < ring[1] && !own(r))) {
        return true;
    }
    let Some(mouth) = steep().filter(|(_, r)| r.iter().all(own)).map(|(t, _)| top(t)).reduce(f64::max) else { return false };
    steep().any(|(t, r)| {
        let near = nearest(t, at[0], at[1]);
        top(t) > mouth + SAME_Z && r.iter().any(|r| *r >= ring[1]) && near > ring[0] && near < ring[1]
    })
}

/// #10070: whether `facets` draw `wall` about the axis `at` at a feature that
/// stands above `cut` (the lowest Z at which the drill is wider than the wall)
/// and that none of `threads` goes into. The pieces of the wall that meet in Z
/// are one feature, so a blind hole that is drilled deeper than its thread is
/// one. A gap between two pieces makes two: the thread of the upper ear does
/// not excuse the cut in the lower one.
///
/// A drafted wall can stand at no one radius: a facet that is only partly at
/// the wall of a thread, and that the drill cuts (`ring`: what the credit
/// starts at, and the drill), is a feature of its own. It needs no thread
/// where it only gets wider from a feature that has one (a relief under the
/// thread, a fillet at the mouth): the drill cuts less there than at D1.
#[must_use]
pub fn unthreaded_wall(facets: &[Triangle], at: [f64; 2], wall: ThreadWall, threads: &[ThreadWall], ring: [f64; 2], cut: f64) -> bool {
    let own = |r: &[f64; 3]| threads.iter().any(|t| r.iter().all(|r| t.has(*r)));
    let (mut pieces, mut drafted) = (Vec::<[f64; 2]>::new(), Vec::<([f64; 2], bool)>::new());
    for t in facets {
        let Some(r) = steep_radii(t, at[0], at[1], WALL_LEAN) else { continue };
        let z = [t.a.z, t.b.z, t.c.z];
        let least = r.iter().copied().fold(f64::INFINITY, f64::min);
        if r.iter().all(|r| wall.has(*r)) {
            pieces.push(extent(z));
        } else if !own(&r) && least < ring[1] && r.iter().any(|r| *r > ring[0]) && extent(z)[1] > cut {
            drafted.push((inside(r, z, ring[1]), least >= wall.r - wall.fit));
        }
    }
    // Each wall that the drill cuts: a drafted ear above a straight one, and a
    // straight one above a drafted one, is where the thread starts.
    let stands = merged(pieces.iter().copied().chain(drafted.iter().map(|(z, _)| *z)).collect());
    let features = merged(pieces);
    let has_thread = |k: usize| threads.iter().any(|t| wall.has(t.r) && (t.threads(features[k]) || t.starts_in(features[k], &stands)));
    let (threaded, bare): (Vec<usize>, Vec<usize>) = (0..features.len()).partition(|k| has_thread(*k));
    if bare.iter().any(|k| features[*k][1] > cut) {
        return true;
    }
    // From each feature with the thread to the wider pieces that meet it.
    let mut reached: Vec<[f64; 2]> = threaded.iter().map(|k| features[*k]).collect();
    loop {
        let before = drafted.len();
        drafted.retain(|(z, wider)| {
            let meets = *wider && reached.iter().any(|f| z[0] <= f[1] + SAME_FEATURE && z[1] >= f[0] - SAME_FEATURE);
            if meets {
                reached.push(*z);
            }
            !meets
        });
        if drafted.len() == before {
            break;
        }
    }
    let rest = merged(drafted.into_iter().map(|(z, _)| z).collect());
    rest.iter().any(|z| !threads.iter().any(|t| t.threads(*z) || t.starts_in(*z, &stands)))
}

/// The lowest and the highest of three heights.
fn extent(z: [f64; 3]) -> [f64; 2] {
    [z[0].min(z[1]).min(z[2]), z[0].max(z[1]).max(z[2])]
}

/// The heights at which a facet with the vertices (`r`, `z`) stands nearer to
/// the axis than `out`. One vertex or more does.
fn inside(r: [f64; 3], z: [f64; 3], out: f64) -> [f64; 2] {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut add = |z: f64| (lo, hi) = (lo.min(z), hi.max(z));
    for (i, k) in [(0, 1), (1, 2), (2, 0)] {
        if r[i] < out {
            add(z[i]);
        }
        if (r[i] < out) != (r[k] < out) {
            add(z[i] + (z[k] - z[i]) * (out - r[i]) / (r[k] - r[i]));
        }
    }
    [lo, hi]
}

/// `pieces` with those that meet in Z made one, from the lowest up.
fn merged(mut pieces: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    pieces.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut features: Vec<[f64; 2]> = Vec::new();
    for p in pieces {
        match features.last_mut() {
            Some(f) if p[0] <= f[1] + SAME_FEATURE => f[1] = f[1].max(p[1]),
            _ => features.push(p),
        }
    }
    features
}

/// The least distance in plan from the axis at `(x, y)` to the edges of `t`.
fn nearest(t: &Triangle, x: f64, y: f64) -> f64 {
    let edge = |a: Point3, b: Point3| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        let s = if len2 > 0.0 { (((x - a.x) * dx + (y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        (a.x + s * dx - x).hypot(a.y + s * dy - y)
    };
    edge(t.a, t.b).min(edge(t.b, t.c)).min(edge(t.c, t.a))
}

/// Re-judge `dev`'s gouge columns that stand in a tap-drilled ring (module
/// doc) against that bore's floor; returns how many columns changed. `dex`
/// is the verdict's own lattice and `facets` the part it judged; a lattice
/// that does not match `dev` credits nothing.
pub fn credit_tap_bores(dev: &mut Deviation, dex: &Dexel, facets: &[Triangle], bores: &[TapBore]) -> usize {
    if dev.gouge_cells == 0 {
        return 0;
    }
    // Two threads on one axis can each have their own feature.
    let on_axis = |b: &TapBore| -> Vec<ThreadWall> {
        bores.iter().filter(|o| o.is_sane() && (o.x - b.x).hypot(o.y - b.y) <= dev.tol).map(|o| o.wall).collect()
    };
    let drawn: Vec<Drawn<'_>> = bores.iter().filter(|b| b.is_sane()).filter_map(|b| b.drawn(facets, &on_axis(b), dev.tol)).collect();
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
            .filter_map(|w| {
                let b = w.bore;
                let d = (c.x - b.x).hypot(c.y - b.y);
                if d < b.reach - tol || d > b.drill + tol || p > w.hi + b.wall.pitch + tol || p <= w.lo + tol {
                    return None;
                }
                Some(match w.open_to(c.x, c.y, bottom, tol) {
                    Some(next) => b.tip.min(w.lo).max(next),
                    None => w.lo - (b.drill - d).max(0.0) * b.cot,
                })
            })
            .fold(f64::INFINITY, f64::min)
    })
}

#[cfg(test)]
#[path = "tap_bore_tests.rs"]
mod tests;
