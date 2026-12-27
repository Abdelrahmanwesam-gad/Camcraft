//! The places of the program where an operation itself is not cut (#9280, #9299).
//!
//! A pattern folder can cut on more than one block. So a place where only an operation ahead of another folder cuts shows that a
//! block can stand there. That is so for an operation with copies of its own, and for one that is cut at its own place only.
//! An operation of another folder that comes later shows its blocks too: they stand from the start of the program ([`shown_later`]).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::{EntityViewGet, World};

use super::across::{Chain, chain_of};
use super::ahead::Ahead;
use super::copies::{MOST_COPIES, Placing, V, near, sub, turned, turns_after};
use super::plate::{Rect, a_step_short, in_one_block};
use crate::stock_sim::CarryTurn;

/// `a` is in the program with a path, so a block can stand at each of its places. `Ahead::cut` is less: it is false too for a tool that
/// gets no credit for what it cut (`credit::of`: a T-slot cutter), and for an operation whose copy 1 is off (#9101).
pub(super) fn shows(world: &World, a: &Ahead) -> bool {
    let posted = || {
        let e = crate::model::find_by_name(world, &a.name)?;
        crate::model::operation_of(world, &e).filter(|op| !op.suppressed)?;
        e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty())
    };
    a.cut || posted().unwrap_or(false)
}

/// Where the operations ahead of the other folders are, in the frame of the operation: those that `takes` accepts. With each place,
/// is it one of the first setup? No part is narrower there than the uncut block.
pub(super) fn cut_ahead(p: &Placing, chain: &Chain, turns: &[Vec<CarryTurn>], takes: impl Fn(&Ahead) -> bool) -> Vec<(V, bool)> {
    let ops = chain.segments.iter().zip(turns).enumerate().flat_map(|(i, (s, t))| s.ops.iter().map(move |a| (a, t, i == 0)));
    ops.filter(|(a, ..)| takes(a) && !p.with(a)).flat_map(|(a, t, first)| p.places(a).into_iter().map(move |v| (turned(t, v), first))).collect()
}

/// The places of [`cut_ahead`] and of [`shown_later`] where `name` is not cut itself.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn places_of_others(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<V>, String> {
    let p = Placing::of_each(world, name);
    if p.no_others() {
        return Ok(Vec::new());
    }
    Ok(shown_by_all(world, &p, name, &chain_of(world, name, setup, false)?))
}

fn shown_by_all(world: &World, p: &Placing, name: &str, chain: &Chain) -> Vec<V> {
    let ahead = cut_ahead(p, chain, &turns_after(chain), |a| shows(world, a));
    elsewhere(p, ahead.into_iter().map(|(v, _)| v).chain(shown_later(world, p, name, chain)).collect())
}

/// The box of the stock of `own`, where that setup has a box of its own: x0, x1, y0, y1.
fn own_box(world: &World, own: Option<&str>, chain: &Chain) -> Option<Rect> {
    let own = Some(own).filter(|s| !chain.crosses() && !crate::setup_stock::uses_carried_stock(world, *s))?;
    crate::stock_sim::stock_box_xy(world, own).map(|(x0, x1, y0, y1)| [x0, x1, y0, y1])
}

/// For the stamp: can a path that was made before #9402 have a verdict that took two blocks for one? So it is where two places are
/// a rounding step nearer than the block is wide. For a stock that is no box of the setup's own there is no proof, and it can.
pub(super) fn a_step_under_the_width(world: &World, p: &Placing, name: &str, setup: Option<&str>, chain: &Chain) -> bool {
    let Some(block) = own_box(world, crate::setup::effective(world, setup).as_deref(), chain) else { return true };
    let own: Vec<V> = std::iter::once([0.0; 3]).chain(p.own.iter().map(|(_, c)| *c)).collect();
    // More copies than that are not read one by one, and what is not read is held. Copy 1 does not count when it is off.
    let read = if p.own.len() - usize::from(p.first_off) > MOST_COPIES { &[] } else { own.as_slice() };
    shown_by_all(world, p, name, chain).iter().any(|v| a_step_short(*v, block, p.stretch))
        || read.iter().enumerate().any(|(i, a)| read[..i].iter().any(|b| a_step_short(sub(*a, *b), block, p.stretch)))
}

/// The places where the operations after `name` in its setup cut, those of the other folders, and where `name` is not cut itself (#9299).
/// A block stands from the start of the program, whatever operation shows it. Only the place counts: what a later one cuts is not gone
/// yet. It needs no path: the folder has its places already, and a program is not posted while one of its operations has no path.
///
/// Where the stock is a box of the setup's own, a place on the first block is known and left out here, for each reader and each stamp:
/// so a later folder on one plate makes no operation out of date. For each other stock the reader has the proof.
pub(super) fn shown_later(world: &World, p: &Placing, name: &str, chain: &Chain) -> Vec<V> {
    if p.no_others() {
        return Vec::new();
    }
    let mut ops = crate::setup::operation_order(world).into_iter().skip_while(|(n, _)| n != name);
    let setup_of = |op: &crate::schema::Operation| crate::setup::effective(world, op.setup.as_deref());
    let Some(own) = ops.next().and_then(|(_, e)| crate::model::operation_of(world, &e)).map(|op| setup_of(&op)) else { return Vec::new() };
    let here = ops.filter(|(_, e)| crate::model::operation_of(world, e).is_some_and(|op| !op.suppressed && setup_of(&op) == own));
    let plate = own_box(world, own.as_deref(), chain);
    let on_the_first = |v: &V| v[2] == 0.0 && plate.is_some_and(|b| in_one_block(*v, b, p.stretch));
    elsewhere(p, here.flat_map(|(n, _)| p.places_in_others(&n).to_vec()).filter(|v| !on_the_first(v)).collect())
}

/// Each of `places` one time, less the ones where the operation itself is cut.
fn elsewhere(p: &Placing, mut places: Vec<V>) -> Vec<V> {
    places.retain(|v| !near(*v, [0.0; 3]) && !p.own.iter().any(|(_, c)| near(*c, *v)));
    places.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    places.dedup_by(|a, b| near(*a, *b));
    places
}
