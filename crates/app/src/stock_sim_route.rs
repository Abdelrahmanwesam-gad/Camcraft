//! The setups that the stock passes on its way into a setup (#8770).
//!
//! The program sim and the rest go from operation to operation, so a setup
//! with no operation was in neither. Two such setups state the stock that a
//! later one stands on:
//!
//! - **The setup that an old copy was made from.** A setup that takes what the
//!   one before it leaves holds a copy of that block. When the copy is old, the
//!   stock starts on the real block.
//! - **A setup with its own stock**, between two others: a new block in a
//!   different hold, whatever its size, or a clip in the same hold to a block
//!   that the user set.
//!
//! How a stock enters a setup depends on the setup directly before it. So the
//! way is each setup, one after the other, or the one step when that step gives
//! the same stock. It never jumps over some of them.
//!
//! In each other case the way is the one step that it was, so the paths, the
//! stamps and the verdicts of such a document stay.
//! Provenance: our own design; plain re-clamp practice.

#[path = "stock_sim_old_copy.rs"]
mod old_copy;

use flecs_ecs::prelude::World;

use super::{Cut, cut_of};
use crate::setup_stock::{self, StockSource};

/// How a setup gets its stock from a setup before it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Carry,
    Clip,
    NewBlock,
}

fn kind(world: &World, from: &str, to: &str) -> Kind {
    match setup_stock::between(world, from, to) {
        StockSource::FromPrevious => Kind::Carry,
        StockSource::Own if setup_stock::same_hold(world, from, to) => Kind::Clip,
        StockSource::Own => Kind::NewBlock,
    }
}

/// The setups that the stock enters after `frame`, in order; the last one is
/// `to`. With no `frame` the program starts: the first one is the setup whose
/// block it starts on.
pub(crate) fn route(world: &World, frame: Option<&str>, to: Option<&str>) -> Vec<Option<String>> {
    let Some(name) = to else { return vec![None] };
    let way = match frame {
        None => from_the_start(world, name),
        Some(from) => between(world, from, name),
    };
    way.unwrap_or_else(|| vec![name.to_owned()]).into_iter().map(Some).collect()
}

/// Whether the stock goes from `from` into `to` in one carry (#8830). It then
/// passes no block of a setup between them, and is clipped to none.
pub(crate) fn carries_past(world: &World, from: &str, to: &str) -> bool {
    kind(world, from, to) == Kind::Carry && between(world, from, to).is_none()
}

/// Whether a clip from the block of `from` to the own block of `to` can leave
/// another stock than the block of `to` (#8911). A model that is all inside the
/// block of `from` is what the clip leaves.
pub(crate) fn blocks_differ(world: &World, from: Option<&str>, to: Option<&str>) -> bool {
    from.zip(to).is_some_and(|(from, to)| !old_copy::model_inside(world, from, to) && old_copy::differs(world, from, to))
}

/// Whether the own block of `to` is another one than the own block of `from`. This is not what a clip leaves
/// ([`blocks_differ`]): a block at another place meets no clip, so a model inside of `from` is another block there (#9445).
pub(crate) fn is_another_block(world: &World, from: &str, to: &str) -> bool {
    old_copy::differs(world, from, to)
}

fn from_the_start(world: &World, name: &str) -> Option<Vec<String>> {
    if !old_copy::is_old(world, Some(name)) {
        return None;
    }
    let mut way = vec![name.to_owned()];
    while setup_stock::uses_carried_stock(world, Some(&way[0])) {
        let Some(before) = setup_stock::previous(world, &way[0]) else { break };
        way.insert(0, before);
    }
    Some(way)
}

/// Whether `setup` takes its stock over and the saved block is not that stock
/// now (#8681). The caller already holds the origin and the turn, so the grid
/// does not walk them again. The grid then reads the real block, in this frame.
pub(crate) fn carried_copy_is_old(
    world: &World,
    setup: Option<&str>,
    origin: &str,
    turn: crate::schema::Location,
) -> bool {
    old_copy::is_old_turned(world, setup, origin, turn)
}

/// Each setup after `from`, when the one step from `from` to `name` gives a
/// different stock; `None` when it gives the same.
fn between(world: &World, from: &str, name: &str) -> Option<Vec<String>> {
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let (a, b) = at(from).zip(at(name)).filter(|(a, b)| a + 1 < *b)?;
    let other = |i: usize| old_copy::own_other_block(world, &names[i - 1], &names[i]);
    let own_stock_between = (a + 1..b).any(|i| match kind(world, &names[i - 1], &names[i]) {
        Kind::NewBlock => true,
        Kind::Clip => other(i),
        Kind::Carry => false,
    });
    let last_differs = || match (kind(world, &names[b - 1], name), kind(world, from, name)) {
        (Kind::NewBlock, Kind::NewBlock) | (Kind::Clip, Kind::Clip) | (Kind::Carry, Kind::Carry) => false,
        (Kind::Clip, Kind::Carry) => other(b),
        // The own block of `name` is not read by a carry. While it is a right
        // copy, the clip to it gives the same stock.
        (Kind::Carry, Kind::Clip) => old_copy::is_old(world, Some(name)),
        _ => true,
    };
    (own_stock_between || last_differs()).then(|| names[a + 1..=b].to_vec())
}

/// A setup, and whose metal it works on.
pub(crate) struct OnBlock {
    pub(crate) name: String,
    /// The place in the program of the setup that the block is of: its own one, or an earlier one.
    pub(crate) block: usize,
    /// An operation of it that is not suppressed takes material away. A laser, a torch, a wire
    /// and a jet do; a probe does not.
    pub(crate) cuts: bool,
}

/// Each setup in the order of the program with the setup whose block it works on (#9632).
///
/// A setup that starts from its own stock has that one. For each other setup it is the way of
/// the simulation, from the last setup before it that cuts ([`route`]): a carry keeps the block,
/// a new block is another one, and a clip keeps the piece, but the setup of the clip has the word
/// of its own stock. Each step goes back in the program, so there is no ring.
pub(crate) fn block_setups(world: &World) -> Vec<OnBlock> {
    let names = crate::setup::names(world);
    let mut cuts = vec![false; names.len()];
    for (_, e) in crate::setup::operation_order(world) {
        let Some(op) = crate::model::operation_of(world, &e).filter(|op| !op.suppressed) else { continue };
        let of = crate::setup::effective(world, op.setup.as_deref());
        if let Some(i) = names.iter().position(|n| Some(n) == of.as_ref())
            && cut_of(world, &op) != Cut::Nothing
        {
            cuts[i] = true;
        }
    }
    let takes = |i: usize| i > 0 && setup_stock::between(world, &names[i - 1], &names[i]) == StockSource::FromPrevious;
    let own_block = |from: usize, to: usize| match kind(world, &names[from], &names[to]) {
        Kind::NewBlock => true,
        Kind::Clip => !takes(to),
        Kind::Carry => false,
    };
    let mut held: Vec<usize> = Vec::with_capacity(names.len());
    for to in 0..names.len() {
        held.push(match (0..to).rev().find(|i| cuts[*i]) {
            Some(from) => {
                let place = |name: Option<String>| names.iter().position(|n| Some(n) == name.as_ref());
                let steps = route(world, Some(&names[from]), Some(&names[to])).into_iter().filter_map(place);
                let way: Vec<usize> = std::iter::once(from).chain(steps).collect();
                way.windows(2).rev().find(|step| own_block(step[0], step[1])).map_or(held[from], |step| step[1])
            }
            None if takes(to) => held[to - 1],
            None => to,
        });
    }
    let block = |i: usize| if takes(i) { held[i] } else { i };
    let blocks: Vec<usize> = (0..names.len()).map(block).collect();
    names.into_iter().zip(blocks).zip(cuts).map(|((name, block), cuts)| OnBlock { name, block, cuts }).collect()
}
