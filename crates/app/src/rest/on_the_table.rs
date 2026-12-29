//! The part that is really on the table, where a setup declares its own stock in the same hold (#9377).
//!
//! Such a setup starts a chain of its own, and that chain does not have the cuts of the setups before it. But the same part stands on,
//! with each cut. So for the question "is this copy on the first part" the chain goes back through it, to the block that was put there.
//!
//! - It goes from each setup to the one directly before it, and never past one. A new block or another machine ends it.
//! - It does not go to the own block of a setup before the first operation: the program does not start there.
//! - What the setups before left is the proof, as after a carry. It is not the uncut block: a cut can leave parts that are narrower.
//! - The places that the first setup of the chain shows are asked there. In a later one that is turned, they can be above each other.
//! - No cut is left out. If the chain does not get back to each setup that cut the part, there is no proof.
//!
//! Provenance: our own document model of the pattern folders (#3012) and of the setups (#320).

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::across::{Chain, Segment, chain_of};
use super::ahead::all_ahead;
use super::copies::{V, back, turns_after};
use super::one_part::OnePart;
use super::others::{Proof, level, stays_on};
use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{Entry, entry, one_machine};

/// The parts that prove the places of `name`, each one read when a place asks for it.
pub(crate) struct OnTheTable<'a> {
    world: &'a World,
    name: &'a str,
    setup: Option<&'a str>,
    here: Option<OnePart>,
    /// In the setup that the chain starts in, with the turns from there.
    start: Option<(OnePart, Vec<CarryTurn>)>,
}

impl<'a> OnTheTable<'a> {
    pub(crate) fn of(world: &'a World, name: &'a str, setup: Option<&'a str>) -> Self {
        Self { world, name, setup, here: None, start: None }
    }

    /// The place `v` is on the part of the first one. The caller has read the uncut block.
    pub(crate) fn holds(&mut self, v: V, proof: Proof) -> bool {
        let (world, name, setup) = (self.world, self.name, self.setup);
        match proof {
            Proof::Uncut => true,
            Proof::OwnBox | Proof::Part => self.here.get_or_insert_with(|| part_in(world, name, setup, false).0).holds(v, || true),
            Proof::Start => {
                let (part, turns) = self.start.get_or_insert_with(|| part_in(world, name, setup, true));
                part.holds(if turns.is_empty() { v } else { back(turns, v).map(level) }, || true)
            }
        }
    }
}

/// The part as it comes into the setup of `name`, or with `at_start` into the one that its chain starts in, with the turns from there.
fn part_in(world: &World, name: &str, setup: Option<&str>, at_start: bool) -> (OnePart, Vec<CarryTurn>) {
    let none = (OnePart::Cut(None), Vec::new());
    let Ok(chain) = chain_of(world, name, setup, true) else { return none };
    let turns = turns_after(&chain).into_iter().next().filter(|_| at_start).unwrap_or_default();
    let cut = cut_behind(world, &chain);
    if cut.is_empty() {
        return if at_start { none } else { (OnePart::of_chain(world, &chain), turns) };
    }
    let into = crate::setup::effective(world, if at_start { chain.origin() } else { setup });
    into.and_then(|into| chain_back(world, name, &into, &cut)).map_or(none, |chain| (OnePart::of_chain(world, &chain), turns))
}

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

/// The chain of `name` with its moves into the setup `into`, back to the block that was put on the table. `None` where it does not have
/// each of the setups `cut`, or where a carry is refused.
fn chain_back(world: &World, name: &str, into: &str, cut: &[String]) -> Option<Chain> {
    let mut names = crate::setup::names(world);
    names.truncate(names.iter().position(|n| n == into)? + 1);
    let entered = crate::operation::first_entered(world, name)?;
    let mut ops = all_ahead(world, name, true);
    ops.retain(|a| a.step || a.cut);
    // From the last setup back.
    let mut segments: Vec<Segment> = Vec::new();
    let mut goes_on = true;
    while let Some(to) = names.pop().filter(|_| goes_on) {
        let turn = match names.last().map(|from| (from, entry(world, Some(from), Some(&to)))) {
            Some((_, Err(_))) => return None,
            Some((_, Ok(Entry::Carry(turn)))) => Some(turn),
            Some((from, Ok(Entry::Clip))) if entered < names.len() && one_machine(world, from, &to).is_ok() => None,
            _ => {
                goes_on = false;
                None
            }
        };
        let setup = Some(to);
        let own = ops.extract_if(.., |a| a.setup == setup).collect();
        segments.push(Segment { setup, turn, ops: own });
    }
    segments.reverse();
    let has = |c: &String| segments.iter().any(|s| s.setup.as_ref() == Some(c));
    cut.iter().all(has).then_some(Chain { segments })
}
