//! Issue #9392: how far the metal of a body reaches in X and Y, also between two
//! grid lines.
//!
//! [`Body::holding_bounds`] reads each grid line at its centre. That is exact for a
//! level face. The top of a cusp, a ridge or a slope can stand between two lines.
//! Here each side is read at places that do not repeat with the grid. Where two
//! places beside each other do not agree, the read goes closer, until the metal
//! between them can stand at most [`CLOSE`] past the furthest read. What can stand
//! there counts as metal. A flank up to [`STEEP`] mm on 1 mm is held; a level face
//! keeps its exact place.
//!
//! A read that ends inside the last column goes on for one cell ([`Side::low`]):
//! cut off at the column, three slopes there read as one level face. A rib with
//! upright walls can stand between two places that agree. So there is one more read
//! between two walls of the cuts that stand close together, and one on each side of
//! each wall ([`Side::at_walls`]). With an upright wall between two reads, a flank
//! could rise over all of the space between them, and not over half of it.
//! Metal thinner than [`Body::FILM`] along the ray is a film here too: where a ray
//! crosses a sharp ridge, the last 0.01 mm times its slope do not count.
//!
//! A place is read to less than [`COARSE`] only, always on the outer side. Only
//! a level side takes the last digits, at the end. The rays run along the grooves
//! that they come near to, so they are read with [`History::coarse_spans`].
//!
//! Provenance: branch and bound over a function with a bounded slope (Piyavskii,
//! 1972; Shubert, 1972), on the body's own exact ray reads.

use super::carry::Body;
use super::carry_history::{Cut, History};
use crate::geometry::Point3;

/// The places of the reads in each cell. No pitch down to a quarter of a cell has
/// the same height at the three.
const PLACES: [f64; 3] = [0.0, 0.31, 0.64];
/// The steepest flank between two reads: 4 mm on 1 mm (76 degrees).
const STEEP: f64 = 4.0;
/// What can stand between two reads past the furthest one, mm.
const CLOSE: f64 = 0.005;
/// One read ends less than this past the metal, mm.
const COARSE: f64 = 0.001;
/// The shortest piece of a ray that is read, mm. Shorter pieces stay metal. Two of
/// them are shorter than a film, so the ends of a cut do not count as metal.
const SHORT: f64 = 0.4 * Body::FILM;
/// A read stays this far inside the blank, mm.
const INSIDE: f64 = 2e-6;
/// How close a level face is brought, mm.
const FACE_EPS: f64 = 1e-6;
/// How far beside an upright wall it is read, mm. What the two reads can miss there,
/// `STEEP * BESIDE`, is less than [`CLOSE`].
const BESIDE: f64 = 0.001;
/// The most reads of one side. After them, the open gaps count as metal.
const READS: usize = 20_000;

/// Two reads beside each other on a side: the places, and how far out the metal
/// stands there. `level`: a third read beside them agrees.
struct Gap {
    at: (f64, f64),
    out: (f64, f64),
    level: bool,
}

impl Gap {
    /// All reads of one side end on the same steps, so a level face gives one number.
    fn agrees(&self) -> bool {
        (self.out.0 - self.out.1).abs() < 1e-9
    }

    /// The furthest that the metal between the two reads can stand; for a level one,
    /// no more than the reads themselves. It is right where no upright wall stands
    /// between them: metal there has a flank on its two sides.
    fn most(&self) -> f64 {
        if self.level { f64::NEG_INFINITY } else { self.out.0.max(self.out.1) + 0.5 * STEEP * (self.at.1 - self.at.0) }
    }
}

/// One side of the blank. All distances are along the outward direction.
struct Side<'a> {
    history: &'a History,
    along_x: bool,
    sign: f64,
    /// The outermost column centre with metal, and the side of the blank.
    inner: f64,
    /// One cell inside `inner`. Between two reads that end here, no metal of a
    /// flank up to [`STEEP`] comes out to `inner`.
    low: f64,
    rim: f64,
    half: f64,
    /// The last step of a read.
    step: f64,
}

impl Side<'_> {
    /// Does metal stand `out` along the side, at the place `at`? A ray that cannot
    /// be read counts as metal.
    fn has(&self, at: f64, out: f64) -> bool {
        let (x, y) = if self.along_x { (out * self.sign, at) } else { (at, out * self.sign) };
        self.history.coarse_spans(x, y, SHORT).map_or(true, |s| s.iter().any(|(lo, hi)| hi - lo > Body::FILM))
    }

    /// The first air past the metal, between `metal` and `air`, to `close`.
    fn between(&self, at: f64, (mut metal, mut air): (f64, f64), close: f64) -> f64 {
        while air - metal > close {
            let mid = 0.5 * (air + metal);
            if self.has(at, mid) { metal = mid } else { air = mid }
        }
        air
    }

    /// How far out the metal stands at the place `at`; `low` where it ends before.
    /// `guess`: the read beside it.
    fn read(&self, at: f64, guess: f64) -> f64 {
        if guess > self.low && guess < self.rim && self.has(at, guess - self.step) && !self.has(at, guess) {
            return guess;
        }
        if self.has(at, self.rim - INSIDE) {
            return self.rim;
        }
        if !self.has(at, self.low) {
            return self.low;
        }
        let (mut metal, mut air) = (self.low, self.rim);
        while metal + self.half < air {
            if self.has(at, metal + self.half) { metal += self.half } else { air = metal + self.half }
        }
        self.between(at, (metal, air), self.step * 1.001)
    }

    /// A place on each side of each wall of the cuts. And a place between each two
    /// walls that stand closer together than the reads of a cell: a rib there can miss
    /// them all. Walls closer than a film share that place.
    fn at_walls(&self, (from, to): (f64, f64)) -> Vec<f64> {
        let axis = if self.along_x { 2 } else { 0 };
        let mut walls: Vec<f64> = self.history.cuts.iter().map(Cut::reach).flat_map(|r| [r[axis], r[axis + 1]]).collect();
        walls.retain(|w| *w > from && *w < to);
        walls.sort_by(f64::total_cmp);
        let mut places: Vec<f64> = Vec::new();
        for w in walls.windows(2) {
            let wide = w[1] - w[0];
            if wide > Body::FILM && wide < 0.8 * self.half {
                places.push(0.5 * (w[0] + w[1]));
            } else if wide <= Body::FILM && places.last().is_none_or(|p| w[1] - p > Body::FILM) {
                places.push(w[1]);
            }
        }
        places.extend(walls.iter().flat_map(|w| [w - BESIDE, w + BESIDE]).filter(|p| *p > from && *p < to));
        places.sort_by(f64::total_cmp);
        // Each level of a pocket gives the same wall again.
        places.dedup_by(|b, a| *b - *a < 0.1 * BESIDE);
        places
    }

    /// `gaps` with one more read at each of `places`. Such a read can be very close
    /// to another one, so it never makes a gap level; it can only end a level one.
    fn split(&self, gaps: Vec<Gap>, places: &[f64], reads: &mut Vec<(f64, f64)>) -> Vec<Gap> {
        let mut out = Vec::with_capacity(gaps.len() + places.len());
        let mut next = places.iter().copied().peekable();
        for mut gap in gaps {
            while let Some(at) = next.next_if(|p| *p < gap.at.1) {
                if at <= gap.at.0 {
                    continue;
                }
                let read = self.read(at, gap.out.0.max(gap.out.1));
                reads.push((at, read));
                let level = gap.level && (read - gap.out.0).abs() < 1e-9;
                out.push(Gap { at: (gap.at.0, at), out: (gap.out.0, read), level });
                gap = Gap { at: (at, gap.at.1), out: (read, gap.out.1), level };
            }
            out.push(gap);
        }
        out
    }

    /// The side that holds the metal between the places `from` and `to`.
    fn reach(&self, (from, to): (f64, f64)) -> f64 {
        let cell = 2.0 * self.half;
        let cells = ((to - from) / cell).ceil().max(1.0) as usize;
        let places = (0..cells).flat_map(|i| PLACES.map(|p| from + (i as f64 + p) * cell)).filter(|&at| at < to);
        let (mut reads, mut last): (Vec<(f64, f64)>, f64) = (Vec::new(), self.low);
        for at in places.chain([to]) {
            last = self.read(at, last);
            reads.push((at, last));
        }
        let mut open: Vec<Gap> = reads.windows(2).map(|w| Gap { at: (w[0].0, w[1].0), out: (w[0].1, w[1].1), level: false }).collect();
        let agree: Vec<bool> = open.iter().map(Gap::agrees).collect();
        for (i, gap) in open.iter_mut().enumerate() {
            gap.level = agree[i] && (i > 0 && agree[i - 1] || agree.get(i + 1) == Some(&true));
        }
        open = self.split(open, &self.at_walls((from, to)), &mut reads);
        let mut best = reads.iter().map(|r| r.1).fold(self.inner, f64::max);
        let mut level_at = open.iter().filter(|g| g.level).map(|g| g.out.0).fold(f64::NEG_INFINITY, f64::max);
        // What can stand in the gaps that need no closer read.
        let mut left = f64::NEG_INFINITY;
        while best < self.rim {
            open.retain(|g| {
                let more = g.most() > best + CLOSE;
                if !more {
                    left = left.max(g.most());
                }
                more
            });
            if open.is_empty() || reads.len() >= READS {
                break;
            }
            let mut closer = Vec::with_capacity(open.len() * 2);
            for g in open {
                let mid = 0.5 * (g.at.0 + g.at.1);
                let out = self.read(mid, g.out.0.max(g.out.1));
                best = best.max(out);
                reads.push((mid, out));
                let mut two =
                    [Gap { at: (g.at.0, mid), out: (g.out.0, out), level: false }, Gap { at: (mid, g.at.1), out: (out, g.out.1), level: false }];
                if two.iter().all(Gap::agrees) {
                    two.iter_mut().for_each(|t| t.level = true);
                    level_at = level_at.max(out);
                }
                closer.extend(two);
            }
            open = closer;
        }
        if best >= self.rim {
            return self.rim;
        }
        let furthest = if level_at < best { best } else { self.exact(best, &reads) };
        open.iter().map(Gap::most).fold(furthest.max(left), f64::max).min(self.rim)
    }

    /// The exact place of a level side whose reads end at `best`.
    fn exact(&self, best: f64, reads: &[(f64, f64)]) -> f64 {
        let mut side = best - self.step + FACE_EPS;
        for (at, _) in reads.iter().filter(|r| r.1 >= best) {
            if self.has(*at, side) {
                side = self.between(*at, (side, best), FACE_EPS);
            }
        }
        side
    }
}

impl Body {
    /// The box that holds the metal in X and Y, also where it stands between two grid
    /// lines, for a body that keeps the exact record of its cuts. `None` for each
    /// other body, and where only films stand. The heights are those of the columns.
    #[must_use]
    pub fn side_reach(&self) -> Option<(Point3, Point3)> {
        let history = self.dex.history.as_ref().filter(|h| h.record)?;
        let (b0, b1) = self.continuous_bounds()?;
        let d = &self.dex;
        let stands = |k: usize| !self.empty_at(k) && d.top_at(k) - self.floor_at(k) > Self::FILM;
        let far = f64::INFINITY;
        let (mut lo, mut hi) = (Point3::new(far, far, far), Point3::new(-far, -far, -far));
        for k in (0..d.nx * d.ny).filter(|&k| stands(k)) {
            let c = d.center(k % d.nx, k / d.nx);
            lo = Point3::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(self.floor_at(k)));
            hi = Point3::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(d.top_at(k)));
        }
        let finite = [b0.x, b0.y, b1.x, b1.y, lo.x, lo.y, hi.x, hi.y, d.cell].iter().all(|v| v.is_finite());
        if !finite || d.cell <= 0.0 || b1.x - b0.x <= 2.0 * INSIDE || b1.y - b0.y <= 2.0 * INSIDE {
            return None;
        }
        let half = 0.5 * d.cell;
        let step = half / (half / COARSE).log2().ceil().max(0.0).exp2();
        let side = |along_x: bool, sign: f64, inner: f64, rim: f64| {
            let (from, to) = if along_x { (b0.y, b1.y) } else { (b0.x, b1.x) };
            // A column centre can stand past the blank by its rounding.
            let (rim, inner) = (rim * sign, (inner * sign).min(rim * sign));
            sign * Side { history, along_x, sign, inner, low: inner - d.cell, rim, half, step }.reach((from + INSIDE, to - INSIDE))
        };
        Some((
            Point3::new(side(true, -1.0, lo.x, b0.x), side(false, -1.0, lo.y, b0.y), lo.z),
            Point3::new(side(true, 1.0, hi.x, b1.x), side(false, 1.0, hi.y, b1.y), hi.z),
        ))
    }
}
