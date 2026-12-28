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

use std::collections::{HashMap, HashSet};

use flecs_ecs::prelude::*;

use crate::schema::{Name, Operation, ToolDef};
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
    #[cfg(test)]
    block_tests::ASKED.with_borrow_mut(|asked| asked.push((frame.map(str::to_owned), to.map(str::to_owned))));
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

/// The setup whose stock the block is that the program works on in `name` (#9632): the
/// simulation's own way, from cut to cut, back from `name`. A carry keeps the block and a new
/// block is another one. A clip keeps the piece, and the word of its stock counts where the
/// setup starts from that stock. On each way to the first cut the block is the one that its
/// carry starts on.
pub(crate) fn block_setup(world: &World, name: &str) -> String {
    let mut before = crate::setup::names(world);
    before.truncate(before.iter().position(|n| n == name).unwrap_or(0));
    if before.is_empty() || setup_stock::stored(world, name) == Some(StockSource::Own) {
        return name.to_owned();
    }
    let mut to = name.to_owned();
    for from in cut_in(world, before).into_iter().rev() {
        let mut way: Vec<String> = route(world, Some(&from), Some(&to)).into_iter().flatten().collect();
        way.insert(0, from);
        let states = |step: &[String]| match kind(world, &step[0], &step[1]) {
            Kind::NewBlock => true,
            Kind::Clip => setup_stock::effective(world, &step[1]) == Some(StockSource::Own),
            Kind::Carry => false,
        };
        if let Some(step) = way.windows(2).rev().find(|step| states(step)) {
            return step[1].clone();
        }
        to = way.swap_remove(0);
    }
    crate::setup_stock_copy::stands_on(world, &to)
}

/// The ones of `setups`, the first setups of the document, in which the program cuts.
fn cut_in(world: &World, mut setups: Vec<String>) -> Vec<String> {
    let mut tools = HashMap::new();
    world.each_entity::<(&Name, &ToolDef)>(|_, (n, t)| {
        tools.insert(n.0.clone(), t.tool.kind);
    });
    let mut cut: HashSet<String> = HashSet::new();
    world.each_entity::<&Operation>(|_, op| {
        // No setup is the first one.
        let Some(at) = op.setup.as_ref().or(setups.first()).filter(|_| !op.suppressed) else { return };
        if !cut.contains(at) && super::cut_by(op, tools.get(&op.tool).copied()) == super::Cut::Counted {
            cut.insert(at.clone());
        }
    });
    setups.retain(|n| cut.contains(n));
    setups
}

#[cfg(test)]
#[path = "stock_sim_block_tests.rs"]
mod block_tests;
