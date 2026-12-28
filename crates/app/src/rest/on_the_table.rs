//! The chain of the part that is really on the table, where a setup declares its own stock in the same hold (#9377).
//!
//! Such a setup starts a chain of its own, and that chain does not have the cuts of the setups before it. But nothing moves there: the
//! same part stands on, with each cut. So for the question "is this copy on the first part" the chain goes back through it, to the
//! block that was put on the table.
//!
//! - It goes from each setup to the one directly before it, and never past one. A new block or another machine ends it.
//! - The setups of one hold are one segment: what stands beside each other there stood there uncut too, so the uncut block is the proof.
//!   After a carry the parts can be narrower and nearer, so there it is the part with each cut, as for each other chain.
//! - No cut is left out. If the chain does not get back to each setup that cut the part, there is no chain.
//!
//! Provenance: our own document model of the pattern folders (#3012) and of the setups (#320).

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::across::{Chain, Segment};
use super::ahead::all_ahead;
use super::others::stays_on;
use crate::stock_sim::carry::{Entry, entry, one_machine};

/// The setups before the start of `chain` that have an operation and whose stock stays on the table up to it, in program order.
pub(super) fn cut_behind(world: &World, chain: &Chain) -> Vec<String> {
    let origin = crate::setup::effective(world, chain.origin());
    let cuts: HashSet<_> = crate::setup::operation_order(world)
        .iter()
        .filter_map(|(_, e)| crate::model::operation_of(world, e).filter(|op| !op.suppressed))
        .filter_map(|op| crate::setup::effective(world, op.setup.as_deref()))
        .collect();
    let mut names = crate::setup::names(world);
    names.truncate(names.iter().position(|n| Some(n) == origin.as_ref()).unwrap_or(names.len()));
    names.retain(|n| cuts.contains(n) && stays_on(world, Some(n), origin.as_deref()).is_some());
    names
}

/// Each setup after `from` up to `to` is in the hold of the one before it, on one machine, with a stock of its own. So nothing moved.
fn one_hold(world: &World, from: &str, to: &str) -> bool {
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let way = at(from).zip(at(to)).and_then(|(from, to)| names.get(from..=to));
    way.is_some_and(|way| way.windows(2).all(|w| matches!(w, [a, b] if matches!(entry(world, Some(a), Some(b)), Ok(Entry::Clip)) && one_machine(world, a, b).is_ok())))
}

/// Where the setups `cut` are all in the hold that `chain` starts in, the blocks that its first setup shows stood there uncut.
pub(super) fn starts_uncut(world: &World, chain: &Chain, cut: &[String]) -> bool {
    let origin = crate::setup::effective(world, chain.origin());
    cut.first().is_none_or(|first| origin.is_some_and(|origin| one_hold(world, first, &origin)))
}

/// The chain of `name` with its moves, back to the block that was put on the table. `None` where it does not have each of the setups
/// `cut`, or where a carry is refused.
pub(super) fn chain_back(world: &World, name: &str, setup: Option<&str>, cut: &[String]) -> Option<Chain> {
    let consumer = crate::setup::effective(world, setup)?;
    let mut names = crate::setup::names(world);
    names.truncate(names.iter().position(|n| *n == consumer)? + 1);
    // From the last setup back. `true`: the setup before it is in the same hold.
    let mut taken: Vec<(String, Option<crate::stock_sim::CarryTurn>, bool)> = Vec::new();
    while let Some(to) = names.pop() {
        let step = match names.last() {
            Some(from) => match entry(world, Some(from), Some(&to)).ok()? {
                Entry::Carry(turn) => Some((Some(turn), false)),
                Entry::Clip if one_machine(world, from, &to).is_ok() => Some((None, true)),
                Entry::Clip | Entry::NewBlock => None,
            },
            None => None,
        };
        let (turn, held) = step.unwrap_or((None, false));
        taken.push((to, turn, held));
        if step.is_none() {
            break;
        }
    }
    if !cut.iter().all(|c| taken.iter().any(|(n, ..)| n == c)) {
        return None;
    }
    let mut ops = all_ahead(world, name, true);
    ops.retain(|a| a.step || a.cut);
    let mut segments: Vec<Segment> = Vec::new();
    for (name, turn, held) in taken.into_iter().rev() {
        let here = Some(name);
        let own = ops.extract_if(.., |a| a.setup == here).collect::<Vec<_>>();
        match segments.last_mut().filter(|_| held) {
            Some(s) => s.ops.extend(own),
            None => segments.push(Segment { setup: here, turn, ops: own }),
        }
    }
    Some(Chain { segments })
}
