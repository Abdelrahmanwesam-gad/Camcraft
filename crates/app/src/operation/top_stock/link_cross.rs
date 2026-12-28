//! #8946: does a link of the plain path cross under the carried stock? The
//! carried top (#1559) is asked for by an entry that rapids down into the
//! stock. A path whose dives feed all the way (a plunge height of zero)
//! has no such rapid, so nothing told the generator of the stock, and its
//! links kept the retract plane under it. The 2D kinds whose links read
//! the carried top ask this too. Provenance: the shop rule never to rapid
//! into uncut stock; a cutter's sweep as a capsule is plane geometry. No
//! vendor material consulted.

use super::super::drill_prior::PriorCell;
use super::level_stock::LevelStock;
use super::{Region, Triangle, Z_TOL, disc, dives_into, law_pad, raw_top};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::machining2d::capsule_region;
use crate::stock_sim::{Columns, Dexel, region_top};

impl LevelStock<'_> {
    /// [`LevelStock::carry_need`] for a kind whose links cross over the
    /// carried top. An entry that dives into the stock asks for the top, as
    /// before. Where no entry does, the plain path stays as it is, entry and
    /// cuts: only its traverses under the stock rise over it, to the plunge
    /// height over the top and never over `clearance` ([`raise_links`]).
    /// A caller that plans again with the top does it by [`Self::planned_over`].
    pub fn carry_need_linked(&self, region: &Region, path: &mut Toolpath, over: (f64, f64), prior: &mut PriorCell) -> Option<f64> {
        let m = self.carried(region, prior)?;
        let (stock, dex) = (self.stock(), prior.get());
        if dives_into(path, m, stock, dex, self.tool_r) {
            return Some(m);
        }
        let read = Read { m, stock, prior: dex, tool_r: self.tool_r };
        if path.comps.is_empty() && path.cycles.is_empty() && path.threads.is_empty() {
            raise_links(&mut path.moves, (m + over.0.max(0.0)).min(over.1), &read);
        }
        None
    }

    /// The plan with the carried top `m`: `plan(false)` with the links over
    /// the stock, or `plan(true)` with the links of before
    /// (`Approach::retract_links`), and which of the two it is. The links
    /// over the stock are taken only where they cost nothing:
    /// - where that plan is refused, the plan of before stands (or its
    ///   refusal): an operation that was made is still made;
    /// - where one of its links is lower than the link of before at that
    ///   place (a link that was lifted over a "Do not touch" item has a gap
    ///   that a link over the stock does not get), the plan of before stands;
    /// - where it feeds the tool straight down a column that is not proved
    ///   open more often than the plan of before, or one of these dives is
    ///   longer than the dive of that rank in the plan of before, the plan
    ///   of before stands, and the post judges its rapids as before. Open
    ///   is the full disc of the tool (`open_column`), for each tool and
    ///   each entry: a program that the post held does not post with a
    ///   longer feed of the core or of the rim. `block` is the top of the
    ///   uncut stock block, against which the verifier judges a plunge;
    /// - where it brings the tool down by a rapid into a column that is not
    ///   proved open, at a place to which no rapid of the plan of before
    ///   comes that low ([`new_rapid_down`]), the plan of before stands: no
    ///   rapid into stock at a new place;
    /// - where it cuts deeper sideways at any place than the plan of before
    ///   does at that place, or leaves a place lower
    ///   ([`side_cut::cuts_more`](super::side_cut::cuts_more)), the plan of
    ///   before stands: an entry from higher is another entry, with another
    ///   drop for each turn and another ramp line. `nose` is the tool's end
    ///   ([`side_cut::nose`](super::side_cut::nose)), `prior` the program
    ///   ahead.
    pub fn planned_over<E>(&self, (m, block): (f64, f64), (nose, prior): (Option<f64>, Option<&Dexel>), mut plan: impl FnMut(bool) -> Result<Toolpath, E>) -> Result<(Toolpath, bool), E> {
        let Ok(raised) = plan(false) else {
            return plan(true).map(|path| (path, true));
        };
        let Ok(old) = plan(true) else {
            return Ok((raised, false));
        };
        let (dives, before) = (axial_dives(&raised.moves, m, block.max(m), self.tool_r), axial_dives(&old.moves, m, block.max(m), self.tool_r));
        let deeper = dives.len() > before.len() || dives.iter().zip(&before).any(|(a, b)| *a > *b + Z_TOL);
        let start = super::side_cut::Start { stock: self.stock(), prior, tool_r: self.tool_r, nose };
        let worse = deeper || lower_link(&raised.moves, &old.moves) || new_rapid_down(&raised.moves, &old.moves, m, self.tool_r) || super::side_cut::cuts_more(&raised.moves, &old.moves, &start);
        if worse { Ok((old, true)) } else { Ok((raised, false)) }
    }
}

/// The feeds of `moves` straight down under the top `m` where the moves
/// before have not cut the full disc of the tool (`open_column::disc_open`:
/// the rim too, for each tool): the run of each under `block`, the longest
/// first. `block` is the top of the uncut stock block, at least `m`: the
/// verifier judges a plunge against it also where the program ahead lowered
/// the stock, so the air between the two counts as dive.
fn axial_dives(moves: &[Move], m: f64, block: f64, tool_r: f64) -> Vec<f64> {
    let mut runs = Vec::new();
    for (i, mv) in moves.iter().enumerate() {
        let down = mv.kind != MoveKind::Rapid && mv.arc.is_none() && mv.to.z < mv.from.z - Z_TOL && (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) <= Z_TOL;
        if down && mv.to.z < m - Z_TOL && !camcraft_motion::open_column::disc_open(moves.get(..i).unwrap_or_default(), Point2::new(mv.to.x, mv.to.y), mv.to.z, tool_r) {
            runs.push(mv.from.z.min(block) - mv.to.z);
        }
    }
    runs.sort_by(|a, b| b.total_cmp(a));
    runs
}

/// Does `raised` bring the tool down by a rapid, under the top `m`, into a
/// column whose full disc the moves before have not cut (`open_column`), at
/// a place where no rapid of `before` ends that low? The verifier would
/// hold the program for a rapid into stock that the plan of before does
/// not have.
fn new_rapid_down(raised: &[Move], before: &[Move], m: f64, tool_r: f64) -> bool {
    let place = |mv: &Move| [mv.to.x, mv.to.y].map(|v| (v * 1e3).round() as i64);
    let mut was = std::collections::HashMap::new();
    for mv in before.iter().filter(|mv| mv.kind == MoveKind::Rapid) {
        let z = was.entry(place(mv)).or_insert(f64::INFINITY);
        *z = mv.to.z.min(*z);
    }
    raised.iter().enumerate().any(|(i, mv)| {
        mv.kind == MoveKind::Rapid
            && mv.to.z < mv.from.z.min(m) - Z_TOL
            && !was.get(&place(mv)).is_some_and(|z| *z <= mv.to.z + Z_TOL)
            && !camcraft_motion::open_column::disc_open(raised.get(..i).unwrap_or_default(), Point2::new(mv.to.x, mv.to.y), mv.to.z, tool_r)
    })
}

/// Is a level traverse of `raised` lower than the traverse of `before`
/// between the same two places, or is its lowest traverse under the lowest
/// of `before`?
fn lower_link(raised: &[Move], before: &[Move]) -> bool {
    let level = |mv: &&Move| mv.kind == MoveKind::Rapid && mv.arc.is_none() && (mv.to.z - mv.from.z).abs() <= Z_TOL && (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) > Z_TOL;
    let place = |mv: &Move| [mv.from.x, mv.from.y, mv.to.x, mv.to.y].map(|v| (v * 1e3).round() as i64);
    let lowest = |moves: &[Move]| moves.iter().filter(level).map(|mv| mv.to.z).fold(f64::INFINITY, f64::min);
    let was: std::collections::HashMap<[i64; 4], f64> = before.iter().filter(level).map(|mv| (place(mv), mv.to.z)).collect();
    lowest(raised) < lowest(before) - Z_TOL || raised.iter().filter(level).any(|mv| was.get(&place(mv)).is_some_and(|z| mv.to.z < *z - Z_TOL))
}

/// The material at the start of the operation: the declared stock, lowered
/// by the program ahead. What the path itself has cut is not read: at worst
/// a link rises that had air already.
struct Read<'a> {
    m: f64,
    stock: &'a [Triangle],
    prior: Option<&'a Dexel>,
    tool_r: f64,
}

impl Read<'_> {
    /// Does the traverse `mv` (a rapid with a run in XY) go under that
    /// material? A sweep that cannot be read counts as stock to `m`.
    fn crosses(&self, mv: &Move) -> bool {
        let (a, b, z) = (Point2::new(mv.from.x, mv.from.y), Point2::new(mv.to.x, mv.to.y), mv.from.z.min(mv.to.z));
        if mv.kind != MoveKind::Rapid || (b.x - a.x).hypot(b.y - a.y) <= Z_TOL || z >= self.m - Z_TOL {
            return false;
        }
        let Ok(sweep) = capsule_region(a, b, self.tool_r) else {
            return true;
        };
        let raw = match raw_top(&sweep, &standing(self.stock, a, b, self.tool_r, z)) {
            Ok(Some(top)) => top.min(self.m),
            Ok(None) => return false,
            Err(_) => self.m,
        };
        let under = self
            .prior
            .and_then(|d| {
                let cols = Columns::of_grid(d);
                let sweep = capsule_region(a, b, self.tool_r + law_pad(cols.cell())).ok()?;
                region_top(&sweep, &cols)
            })
            .map_or(raw, |p| p.min(raw));
        z < under - Z_TOL
    }

    /// Does that material stand over `z` under the tool's disc at `q`?
    fn stands_over(&self, q: Point2, z: f64) -> bool {
        let raw = match disc(q, self.tool_r).map(|d| raw_top(&d, self.stock)) {
            Some(Ok(Some(top))) => top.min(self.m),
            Some(Ok(None)) => return false,
            _ => self.m,
        };
        let under = self
            .prior
            .and_then(|d| {
                let cols = Columns::of_grid(d);
                crate::verify::prior_surface(&cols, q, self.tool_r + law_pad(cols.cell()))
            })
            .map_or(raw, |p| p.min(raw));
        z < under - Z_TOL
    }

    /// Would the way down to `p` from over the material enter solid: it
    /// stands there, and the moves `done` have not cut the full disc of the
    /// tool down that column (`open_column`)?
    fn dives(&self, done: &[Move], p: crate::geometry::Point3) -> bool {
        let q = Point2::new(p.x, p.y);
        self.stands_over(q, p.z) && !camcraft_motion::open_column::disc_open(done, q, p.z, self.tool_r)
    }
}

/// Raise each traverse of `moves` that crosses under the material to `plane`.
/// The tool rises where it stood, crosses, and comes down where the plain
/// path went on: a vertical move down keeps its kind and starts at `plane`;
/// before any other move the tool comes down the column by a rapid where
/// nothing stands there, else at the feed of the path's plunges, down a
/// column whose full disc the path has cut. No cut moves,
/// no entry changes and no rapid ends lower than it did. Where one such way
/// down would enter solid, no link rises: the path is the one of before, and
/// the post judges its rapids as before - never a new dive.
fn raise_links(moves: &mut Vec<Move>, plane: f64, read: &Read) {
    let crosses: Vec<bool> = moves.iter().map(|mv| mv.from.z.min(mv.to.z) < plane - Z_TOL && read.crosses(mv)).collect();
    if !crosses.contains(&true) {
        return;
    }
    let feed = moves.iter().find(|mv| mv.kind == MoveKind::Plunge).or_else(|| moves.iter().find(|mv| mv.feed.is_some())).and_then(|mv| mv.feed);
    let rapid = |from: crate::geometry::Point3, to: crate::geometry::Point3| Move::new(MoveKind::Rapid, from, to, None);
    let at = |p: crate::geometry::Point3| crate::geometry::Point3::new(p.x, p.y, plane);
    let mut out = Vec::with_capacity(moves.len() + 8);
    // Where the plain path stands while the tool is still up at `plane`.
    let mut up: Option<crate::geometry::Point3> = None;
    for (mv, cross) in moves.iter().zip(crosses) {
        let sideways = mv.arc.is_some() || (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) > Z_TOL;
        let low_rapid = mv.kind == MoveKind::Rapid && sideways && mv.arc.is_none() && mv.from.z.max(mv.to.z) < plane - Z_TOL;
        match up {
            None if cross => {
                out.push(rapid(mv.from, at(mv.from)));
                out.push(rapid(at(mv.from), at(mv.to)));
                up = Some(mv.to);
            }
            None => out.push(*mv),
            // A chain of traverses stays up.
            Some(_) if cross || low_rapid => {
                out.push(rapid(at(mv.from), at(mv.to)));
                up = Some(mv.to);
            }
            Some(_) if !sideways && mv.to.z >= plane - Z_TOL => {
                if mv.to.z > plane + Z_TOL {
                    out.push(Move { from: at(mv.from), ..*mv });
                }
                up = None;
            }
            Some(_) if !sideways && mv.to.z >= mv.from.z => up = Some(mv.to),
            // A rapid down keeps its own height where it started in the material.
            Some(p) if !sideways => {
                if read.dives(&out, p) {
                    return;
                }
                match feed.filter(|_| mv.kind == MoveKind::Rapid && read.stands_over(Point2::new(p.x, p.y), p.z)) {
                    Some(f) => out.extend([Move::new(MoveKind::Plunge, at(p), p, Some(f)), *mv]),
                    None => out.push(Move { from: at(mv.from), ..*mv }),
                }
                up = None;
            }
            Some(p) => {
                let q = Point2::new(p.x, p.y);
                if read.dives(&out, p) {
                    return;
                }
                match feed.filter(|_| read.stands_over(q, p.z)) {
                    Some(f) => out.push(Move::new(MoveKind::Plunge, at(p), p, Some(f))),
                    None => out.push(rapid(at(p), p)),
                }
                out.push(*mv);
                up = None;
            }
        }
    }
    if let Some(p) = up {
        out.push(rapid(at(p), p));
    }
    *moves = out;
}

/// The facets of `stock` that reach over `z` in the box of the sweep: no
/// other facet can put stock over the traverse.
fn standing(stock: &[Triangle], a: Point2, b: Point2, r: f64, z: f64) -> Vec<Triangle> {
    let r = r * 1.1 + Z_TOL; // the capsule's round ends are drawn round the disc
    let apart = |lo: f64, hi: f64, p: [f64; 3]| p.iter().all(|v| *v < lo - r) || p.iter().all(|v| *v > hi + r);
    stock
        .iter()
        .filter(|t| {
            t.a.z.max(t.b.z).max(t.c.z) > z
                && !apart(a.x.min(b.x), a.x.max(b.x), [t.a.x, t.b.x, t.c.x])
                && !apart(a.y.min(b.y), a.y.max(b.y), [t.a.y, t.b.y, t.c.y])
        })
        .copied()
        .collect()
}

#[cfg(test)]
#[path = "link_cross_tests.rs"]
mod tests;
