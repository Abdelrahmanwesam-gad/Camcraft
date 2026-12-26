//! #9286: the columns of a mesh that is not closed where a top or a bottom is missing, told by the walls beside them - our own design notes (a level line that starts in air crosses the walls of a closed body out as often as in), no vendor material consulted.
//!
//! A box without its top and its bottom has no surface in its columns. Only its
//! walls are there, and they tell the material from a bore.
//!
//! - **A level line from the column to the outside.** It crosses each wall into
//!   the material or out of it. In air the two are equal in number, so the bore of
//!   a closed body stays air, also where its facets do not meet at equal corners.
//! - **The first wall tells too** (#9293). From air it goes into the material, also
//!   in a bore. One that goes out of it starts in material. Where two bodies
//!   overlap and one is inside out, the walls cancel as those of a bore do, but on
//!   one side the first wall goes out. This is read only where each of the four
//!   sides has a wall: beside a body that is inside out, the first wall goes out too.
//!   A wall that two bodies have in common goes out and in: it counts as one that
//!   goes out.
//! - **A body with each facet in both directions** (`declared_sheets`): its walls
//!   face no side. An odd number of them on one side is material.
//! - **All heights are read.** The mesh is cut by an upright plane, and the cut is
//!   a set of directed lines. A line from Z `a` to Z `b` counts one from `a` up
//!   and one less from `b` up. What stays at a height after all the lines on one
//!   side of the column is the count of the level line there.
//! - **Four sides.** A wall can be missing too, so the lines go to X-, X+, Y- and
//!   Y+. One that is not equal is enough: that is the strict side. Air beside a
//!   missing wall can then read as material.
//! - **Between its own surfaces a column can be material.** There a count that is
//!   not equal is right. Over the highest and under the lowest one it is not.

use super::declared_gaps::UNDER;
use super::declared_sheets::has_copy;
use crate::geometry::{Point3, Triangle};

/// How far a column is moved to the middle of the block before it is read, mm.
/// Corners lie at round numbers, and so do columns: a plane through a corner
/// that two facets give with different noise would cut one of them only. A
/// column on the side of the block also comes inside by this.
const INWARD: f64 = 7.3e-5;

/// The least height of an opening, mm. The numbers of an STL file are short, so a
/// corner in the middle of an edge is not on that edge. On a steep edge that is
/// much more in height than across, and the walls beside it do not cancel there.
const LEAST: f64 = 0.01;

/// How the walls beside a column that is in air are.
#[derive(Clone, Copy)]
enum Rule {
    /// As many go into the material as out of it.
    Equal,
    /// Their number is even, whatever their direction is.
    Even,
    /// The first one goes into the material. The flag: a line of the cut that goes
    /// up is a wall that a level line to the lower numbers leaves through.
    First(bool),
    /// One side has no wall at all. This rule finds the columns that are in air.
    Bare,
}

/// The points to read, which do not descend, and the bounds of the whole block.
pub(super) struct Columns<'a> {
    pub(super) xs: &'a [f64],
    pub(super) ys: &'a [f64],
    pub(super) bounds: (Point3, Point3),
}

/// For each point (`xs[i]`, `ys[j]`), row by row: is a surface of the facets
/// `open` missing in that column? They are in no closed shell. `shared` has the two
/// facets of each wall that two bodies have in common.
pub(super) fn missing(open: &[Triangle], shared: &[Triangle], at: &Columns) -> Vec<bool> {
    let mut out = vec![false; at.xs.len() * at.ys.len()];
    mark(open, at, Rule::Equal, &mut out);
    // A body that is two-sided as a whole has a rule of its own. Of a shared wall, one
    // of the two facets goes out: that is the strict side.
    let single = open.iter().zip(has_copy(open)).filter(|(_, copy)| !copy).map(|(f, _)| f);
    let walls: Vec<Triangle> = single.chain(shared).copied().collect();
    // A model that is inside out as a whole keeps its bores. Its volume is read from
    // the middle of the block: the missing surfaces change it least there.
    let (lo, hi) = at.bounds;
    let mid = Point3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, (lo.z + hi.z) * 0.5);
    let (mut first, mut bare) = (vec![false; out.len()], vec![false; out.len()]);
    mark(&walls, at, Rule::First(volume(&walls, mid) < 0.0), &mut first);
    mark(&walls, at, Rule::Bare, &mut bare);
    // Beside a body that is inside out, the first wall goes out too. There a column
    // has no wall on one of its sides.
    for (out, (first, bare)) in out.iter_mut().zip(first.into_iter().zip(bare)) {
        *out |= first && !bare;
    }
    out
}

/// As [`missing`], for bodies that have each facet in both directions, with one
/// facet of each two.
pub(super) fn missing_in_sheets(bodies: &[Vec<Triangle>], at: &Columns) -> Vec<bool> {
    let mut out = vec![false; at.xs.len() * at.ys.len()];
    bodies.iter().for_each(|body| mark(body, at, Rule::Even, &mut out));
    out
}

/// Six times the volume of `facets` from the point `from`: over zero where they face
/// out.
fn volume(facets: &[Triangle], from: Point3) -> f64 {
    let to = |p: Point3| [p.x - from.x, p.y - from.y, p.z - from.z];
    let one = |f: &Triangle| {
        let (a, b, c) = (to(f.a), to(f.b), to(f.c));
        (a[1] * b[2] - a[2] * b[1]) * c[0] + (a[2] * b[0] - a[0] * b[2]) * c[1] + (a[0] * b[1] - a[1] * b[0]) * c[2]
    };
    facets.iter().map(one).sum()
}

/// Sets each column in `out` that is not in air by `rule`.
fn mark(facets: &[Triangle], at: &Columns, rule: Rule, out: &mut [bool]) {
    let (lo, hi) = at.bounds;
    let inward = |v: &[f64], lo: f64, hi: f64| -> Vec<f64> {
        v.iter().map(|x| if *x > (lo + hi) * 0.5 { x - INWARD } else { x + INWARD }).collect()
    };
    let (us, vs) = (inward(at.xs, lo.x, hi.x), inward(at.ys, lo.y, hi.y));
    let corners = |f: &Triangle| [f.a, f.b, f.c];
    let along_x = facets.iter().map(|f| corners(f).map(|p| [p.x, p.y, p.z]));
    read(along_x, &us, &vs, rule, |i, j| out[i + j * us.len()] = true);
    // With X and Y changed, each wall faces the other way.
    let turned = if let Rule::First(up) = rule { Rule::First(!up) } else { rule };
    let along_y = facets.iter().map(|f| corners(f).map(|p| [p.y, p.x, p.z]));
    read(along_y, &vs, &us, turned, |j, i| out[i + j * us.len()] = true);
}

/// A point of a plane cut: along the level line, and up.
type Flat = (f64, f64);

/// Reads the level lines along the first number of each corner, in the planes
/// where the second one is `vs[j]`, and gives `found` each column (`us[i]`,
/// `vs[j]`) that misses a surface.
fn read(facets: impl Iterator<Item = [[f64; 3]; 3]>, us: &[f64], vs: &[f64], rule: Rule, mut found: impl FnMut(usize, usize)) {
    let mut rows: Vec<Vec<(Flat, Flat)>> = vec![Vec::new(); vs.len()];
    for [a, b, c] in facets {
        let (low, high) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        for j in vs.partition_point(|v| *v < low)..vs.partition_point(|v| *v < high) {
            // One edge goes up through the plane and one goes down.
            let (mut start, mut end) = (None, None);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                match (p[1] > vs[j], q[1] > vs[j]) {
                    (false, true) => start = Some(cut(p, q, vs[j])),
                    (true, false) => end = Some(cut(q, p, vs[j])),
                    _ => {}
                }
            }
            if let (Some(start), Some(end)) = (start, end) {
                rows[j].push((start, end));
            }
        }
    }
    for (j, lines) in rows.iter().enumerate() {
        read_row(lines, us, rule, |i| found(i, j));
    }
}

/// The point of the edge from `p` to `q` in the plane `v`. `p` is not over the
/// plane, so the two facets of an edge give the same numbers.
fn cut(p: [f64; 3], q: [f64; 3], v: f64) -> Flat {
    let t = (v - p[1]) / (q[1] - p[1]);
    (p[0] + t * (q[0] - p[0]), p[2] + t * (q[2] - p[2]))
}

/// One plane: gives `found` each column `us[i]` that is not in air by `rule` over
/// its highest or under its lowest surface.
fn read_row(lines: &[(Flat, Flat)], us: &[f64], rule: Rule, mut found: impl FnMut(usize)) {
    if matches!(rule, Rule::Bare) {
        let ends = || lines.iter().flat_map(|(a, b)| [a.0, b.0]);
        let (low, high) = (ends().fold(f64::INFINITY, f64::min), ends().fold(f64::NEG_INFINITY, f64::max));
        (0..us.len()).filter(|i| us[*i] <= low || us[*i] >= high).for_each(found);
        return;
    }
    if lines.is_empty() {
        return;
    }
    // The parts of the lines between two columns, and the surfaces in each column.
    let mut between: Vec<Vec<(Flat, Flat)>> = vec![Vec::new(); us.len() + 1];
    let mut own = vec![(f64::INFINITY, f64::NEG_INFINITY); us.len()];
    for (from, to) in lines {
        let place = |p: &Flat| us.partition_point(|u| *u < p.0);
        let (first, last) = (place(from), place(to));
        let mut at = *from;
        for step in 0..first.abs_diff(last) {
            let (gap, i) = if first < last { (first + step, first + step) } else { (first - step, first - step - 1) };
            let t = (us[i] - from.0) / (to.0 - from.0);
            let on = (us[i], from.1 + t * (to.1 - from.1));
            own[i] = (own[i].0.min(on.1), own[i].1.max(on.1));
            between[gap].push((at, on));
            at = on;
        }
        between[last].push((at, *to));
    }
    // The walls on the lower side of each column, then those on its higher side.
    let lower = (0..us.len()).map(|i| (i, i));
    let higher = (0..us.len()).rev().map(|i| (i, i + 1));
    if let Rule::First(up) = rule {
        let mut near = Vec::new();
        for (i, gap) in lower {
            between[gap].iter().for_each(|part| put(&mut near, Wall::of(*part, gap, up), 1.0));
            if is_out(&near, own[i]) {
                found(i);
            }
        }
        near.clear();
        for (i, gap) in higher {
            between[gap].iter().for_each(|part| put(&mut near, Wall::of(*part, gap, !up), -1.0));
            if is_out(&near, own[i]) {
                found(i);
            }
        }
        return;
    }
    let even = matches!(rule, Rule::Even);
    let mut count = Vec::new();
    for side in [lower.collect::<Vec<_>>(), higher.collect()] {
        count.clear();
        for (i, gap) in side {
            for (from, to) in &between[gap] {
                add(&mut count, from.1, 1);
                add(&mut count, to.1, -1);
            }
            if is_open(&count, own[i], even) {
                found(i);
            }
        }
    }
}

/// Adds `n` from `z` up to `count`, which ascends. Two heights within the noise
/// are one, and a height where nothing changes goes out.
fn add(count: &mut Vec<(f64, i32)>, z: f64, n: i32) {
    let at = count.partition_point(|c| c.0 < z - UNDER);
    match count.get_mut(at).filter(|c| c.0 <= z + UNDER) {
        Some(c) => {
            c.1 += n;
            if c.1 == 0 {
                count.remove(at);
            }
        }
        None => count.insert(at, (z, n)),
    }
}

/// Is the count not zero (with `even`: odd) at the heights under `lowest` or over
/// `highest`, for more than [`LEAST`] without a break? For a column without a
/// surface that is each height.
fn is_open(count: &[(f64, i32)], (lowest, highest): (f64, f64), even: bool) -> bool {
    let counts = |net: i32| if even { net % 2 != 0 } else { net != 0 };
    let (mut net, mut from) = (0, 0.0);
    count.iter().any(|(z, n)| {
        let was = net;
        net += n;
        if !counts(was) {
            from = *z;
        }
        counts(was) && (z.min(lowest) - from > LEAST || z - from.max(highest) > LEAST)
    })
}

/// A part of a wall at the heights from `lo` to `hi`.
#[derive(Clone, Copy)]
struct Wall {
    lo: f64,
    hi: f64,
    /// The two ends of the whole part, the lower one first.
    ends: (Flat, Flat),
    /// The two columns that it stands between.
    gap: usize,
    /// Does the level line from the column go out of the material here?
    out: bool,
}

impl Wall {
    /// `up_is_out`: a line of the cut that goes up is a wall that goes out.
    fn of((from, to): (Flat, Flat), gap: usize, up_is_out: bool) -> Self {
        let up = from.1 < to.1;
        let ends = if up { (from, to) } else { (to, from) };
        Self { lo: ends.0.1, hi: ends.1.1, ends, gap, out: up == up_is_out }
    }

    /// Its place along the level line at the height `z`.
    fn along(&self, z: f64) -> f64 {
        let ((u0, z0), (u1, z1)) = self.ends;
        if z1 > z0 { u0 + (z - z0) / (z1 - z0) * (u1 - u0) } else { u0 }
    }
}

/// Puts `new` in front of the walls that it hides. `near` has the first wall at each
/// height and ascends. `side` is 1 where a wall with a larger first number is
/// nearer to the column, and -1 where it is farther.
fn put(near: &mut Vec<Wall>, new: Wall, side: f64) {
    if new.hi <= new.lo {
        return;
    }
    let (first, last) = (near.partition_point(|w| w.hi <= new.lo), near.partition_point(|w| w.lo < new.hi));
    let mut parts = Vec::with_capacity(last - first + 2);
    let mut push = |w: Wall, lo: f64, hi: f64| {
        if hi > lo {
            parts.push(Wall { lo, hi, ..w });
        }
    };
    let mut z = new.lo;
    for old in &near[first..last] {
        push(*old, old.lo, new.lo);
        push(new, z, old.lo);
        let (lo, hi) = (old.lo.max(new.lo), old.hi.min(new.hi));
        let nearer = [lo, hi].map(|z| (new.along(z) - old.along(z)) * side);
        let front = if old.gap != new.gap || nearer.iter().all(|d| *d > UNDER) {
            new
        } else if nearer.iter().all(|d| *d < -UNDER) {
            *old
        } else {
            // At one place, or they cross. One that goes out is enough.
            Wall { out: new.out || old.out, ..new }
        };
        push(front, lo, hi);
        push(*old, new.hi, old.hi);
        z = hi;
    }
    push(new, z, new.hi);
    near.splice(first..last, parts);
}

/// Does the first wall go out of the material at the heights under `lowest` or over
/// `highest`, for more than [`LEAST`] without a break?
fn is_out(near: &[Wall], (lowest, highest): (f64, f64)) -> bool {
    let mut run: Option<(f64, f64)> = None;
    near.iter().filter(|w| w.out).any(|w| {
        let from = run.filter(|r| w.lo - r.1 <= UNDER).map_or(w.lo, |r| r.0);
        run = Some((from, w.hi));
        w.hi.min(lowest) - from > LEAST || w.hi - from.max(highest) > LEAST
    })
}
