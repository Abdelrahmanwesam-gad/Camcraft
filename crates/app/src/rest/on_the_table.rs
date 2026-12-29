//! The part that is really on the table, where a setup declares its own stock in the same hold (#9377).
//!
//! Such a setup starts a chain of its own, and that chain does not have the cuts of the setups before it. But the same part stands on,
//! with each cut. So for the question "is this copy on the first part" the chain goes back through it, to the block that was put there.
//!
//! - It goes from each setup to the one directly before it, and never past one. A new block or another machine ends it.
//! - It does not go to the own block of a setup before the first operation: the program does not start there.
//! - What the setups before left is the proof, as after a carry. It is not the uncut block: a cut can leave parts that are narrower.
//! - The places that the first setup of the chain shows are asked there. In a later one that is turned, they can be above each other.
//! - A cut that the columns cannot follow, as one of a tilted tool or of a T-slot cutter, takes all off the part that it can reach
//!   ([`reach_box`]). So it takes no proof away from a place that it is not between.
//! - No cut is left out. If the chain does not get back to each setup that cut the part, there is no proof.
//!
//! Provenance: our own document model of the pattern folders (#3012) and of the setups (#320).

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::across::{Chain, Segment, chain_of};
use super::ahead::all_ahead;
use super::copies::{V, back, turns_after};
use super::one_part::{OnePart, followed};
use super::others::{Proof, level, stays_on};
use super::reach_box;
use crate::stock_sim::{CarryTurn, Cut, cut_of};
use crate::stock_sim::carry::{Entry, entry, one_machine};

/// What a cut that the columns cannot follow takes off the part.
#[derive(Clone, Copy, PartialEq)]
enum Unfollowed {
    /// All that it can reach ([`reach_box`]). Where that is not known, there is no proof.
    Reach,
    /// Nothing: only to say why there is no proof.
    Nothing,
}

/// The parts that prove the places of `name`, each one read when a place asks for it.
pub(crate) struct OnTheTable<'a> {
    world: &'a World,
    name: &'a str,
    setup: Option<&'a str>,
    unfollowed: Unfollowed,
    here: Option<OnePart>,
    /// In the setup that the chain starts in, with the turns from there.
    start: Option<(OnePart, Vec<CarryTurn>)>,
}

impl<'a> OnTheTable<'a> {
    pub(crate) fn of(world: &'a World, name: &'a str, setup: Option<&'a str>) -> Self {
        Self { world, name, setup, unfollowed: Unfollowed::Reach, here: None, start: None }
    }

    /// The place `v` is on the part of the first one. The caller has read the uncut block.
    pub(crate) fn holds(&mut self, v: V, proof: Proof) -> bool {
        let chain = |at_start: bool| chain_into(self.world, self.name, self.setup, at_start);
        let part = |chain: Option<&Chain>| part_of(self.world, chain, self.unfollowed);
        match proof {
            Proof::Uncut => true,
            Proof::OwnBox | Proof::Part => self.here.get_or_insert_with(|| part(chain(false).map(|(c, _)| c).as_ref())).holds(v, || true),
            Proof::Start => {
                let (part, turns) = self.start.get_or_insert_with(|| chain(true).map_or((OnePart::Cut(None), Vec::new()), |(c, turns)| (part(Some(&c)), turns)));
                part.holds(if turns.is_empty() { v } else { back(turns, v).map(level) }, || true)
            }
        }
    }

    /// The operations of earlier setups that the columns cannot follow, if one of `places` has no proof for them only.
    pub(crate) fn no_proof_for(&mut self, places: &[(V, Proof)]) -> Vec<String> {
        let mut without = Self { unfollowed: Unfollowed::Nothing, ..Self::of(self.world, self.name, self.setup) };
        if !places.iter().any(|(v, proof)| !self.holds(*v, *proof) && without.holds(*v, *proof)) {
            return Vec::new();
        }
        let Some((chain, _)) = chain_into(self.world, self.name, self.setup, false) else { return Vec::new() };
        let mut work = 0;
        let earlier = chain.segments.iter().rev().skip(1).rev().flat_map(|s| &s.ops).filter(|a| !a.suppressed);
        earlier.filter(|a| followed(self.world, a, &mut work).is_none()).map(|a| a.name.clone()).collect()
    }
}

/// The part that `chain` leaves for its last setup.
fn part_of(world: &World, chain: Option<&Chain>, unfollowed: Unfollowed) -> OnePart {
    let Some(chain) = chain else { return OnePart::Cut(None) };
    if unfollowed == Unfollowed::Reach {
        return OnePart::laid(world, chain, |a| reach_box::bound(world, a));
    }
    let mut chain = chain.clone();
    let mut work = 0;
    chain.segments.iter_mut().for_each(|s| s.ops.retain(|a| followed(world, a, &mut work).is_some()));
    OnePart::of_chain(world, &chain)
}

/// The moves up to the setup of `name`, or with `at_start` up to the one that its chain starts in, with the turns from there. It goes back
/// through each own stock in the same hold. None where a cut is not known.
fn chain_into(world: &World, name: &str, setup: Option<&str>, at_start: bool) -> Option<(Chain, Vec<CarryTurn>)> {
    let mut chain = chain_of(world, name, setup, true).ok()?;
    let turns = turns_after(&chain).into_iter().next().filter(|_| at_start).unwrap_or_default();
    let cut = cut_behind(world, &chain);
    if !cut.is_empty() {
        let into = crate::setup::effective(world, if at_start { chain.origin() } else { setup })?;
        chain = chain_back(world, name, &into, &cut)?;
    } else if at_start {
        return None;
    }
    for s in &mut chain.segments {
        s.ops.retain_mut(|a| match cut_kind(world, &a.name) {
            Cut::Counted => true,
            // A probe takes no proof away.
            Cut::Nothing => false,
            // A jet, a torch or a wire cuts under its tip too, and no column shows that.
            Cut::NotCounted => {
                a.radius = f64::NAN;
                true
            }
        });
    }
    Some((chain, turns))
}

/// What becomes of the material that the operation `name` cuts.
pub(super) fn cut_kind(world: &World, name: &str) -> Cut {
    let op = crate::model::find_by_name(world, name).and_then(|e| crate::model::operation_of(world, &e));
    op.map_or(Cut::NotCounted, |op| cut_of(world, &op))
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
