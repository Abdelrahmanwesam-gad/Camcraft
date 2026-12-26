//! The places of the program ahead where an operation itself is not cut (#9280).
//!
//! A pattern folder can cut on more than one block. So a place where only an operation ahead of another folder cuts shows that a
//! block can stand there. That is so for an operation with copies of its own, and for one that is cut at its own place only.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::across::{Chain, chain_of};
use super::ahead::Ahead;
use super::copies::{MOST_MOVES, Placing, V, moved, near, turned, turns_after};
use crate::stock_sim::CarryTurn;

/// Where the operations ahead of the other folders cut, in the frame of the operation; `cuts`: the operation cut something.
pub(super) fn cut_ahead(p: &Placing, chain: &Chain, turns: &[Vec<CarryTurn>], cuts: impl Fn(&Ahead) -> bool) -> Vec<V> {
    let ops = chain.segments.iter().zip(turns).flat_map(|(s, t)| s.ops.iter().map(move |a| (a, t)));
    ops.filter(|(a, _)| cuts(a) && !p.with(a)).flat_map(|(a, t)| p.places(a).into_iter().map(move |v| turned(t, v))).collect()
}

/// The places of [`cut_ahead`] where `name` is not cut itself.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn places_of_others(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<V>, String> {
    let p = Placing::of_each(world, name);
    if p.no_others() {
        return Ok(Vec::new());
    }
    let chain = chain_of(world, name, setup, false)?;
    // For an operation at its own place only, one whose copy 1 is off reads as one that cuts nothing (#9101). It cuts at its copies.
    let off = crate::pattern_folder::off_their_place(world, Some(name));
    let mut out = cut_ahead(&p, &chain, &turns_after(&chain), |a| a.cut || off.contains(&a.name));
    out.retain(|v| !near(*v, [0.0; 3]) && !p.own.iter().any(|(_, c)| near(*c, *v)));
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| near(*a, *b));
    Ok(out)
}

/// `ops`, that are ahead of `name` in its setup, at the other places where the program cuts them. For an operation at its own place
/// only: it meets each of these cuts where it is. None for one with copies, and none when they are too many to read.
pub(super) fn at_their_copies(world: &World, name: &str, ops: &[Ahead]) -> Vec<Ahead> {
    if Placing::of(world, name).is_some() {
        return Vec::new();
    }
    let p = Placing::of_each(world, name);
    let mut out = Vec::new();
    let mut work = 0usize;
    for a in ops.iter().filter(|a| a.cut && !p.with(a)) {
        for v in p.places(a).into_iter().filter(|v| !near(*v, [0.0; 3])) {
            work = work.saturating_add(a.moves.len());
            if work > MOST_MOVES {
                return Vec::new();
            }
            out.extend(moved(a, v));
        }
    }
    out
}
