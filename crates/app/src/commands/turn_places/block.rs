//! #8877: a setup that takes the block of the setup before it turns the block
//! with the part (`setup_relative::transform_between`), and a fixture stands
//! still. An operation on the stock of a fixture keeps its places, so it can
//! come to stand beside the block that it cuts: then the user is asked. A turn or
//! a link can also give the setup another block: the same question. So can the
//! delete of the setup before it.
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{naming_sources, stock_at};
use super::tag::turn_with_setup;
use super::{Changes, CommandError, Frame};
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse, stored};
use crate::setup_stock::{self, ProgramStep, StockSource};
use crate::stock::StockShape;
use crate::{setup, setup_relative};

/// A setup that gets this link to another one, or that loses its link.
pub(in crate::commands) type Link = (String, Option<String>);

/// What one command changes in the setups. It is not in the world yet.
#[derive(Default)]
pub(in crate::commands) struct Next {
    /// How each setup that turns holds the part then, the one that the user
    /// names first. Each other setup holds it as it does now.
    pub(in crate::commands) turned: Vec<(String, Option<Location>)>,
    /// A setup that is linked to the setup before it takes the block from there,
    /// also where the two hold the part alike (`setup_stock::implicit`).
    pub(in crate::commands) link: Option<Link>,
    /// The setup that goes away. The setup after it then stands behind another
    /// one, or is the first.
    pub(in crate::commands) gone: Option<String>,
    /// The operation that comes into the program, leaves it or changes its setup.
    /// The setup that it empties can be one that the walk then steps over.
    pub(in crate::commands) program: Option<ProgramStep>,
}

impl Next {
    fn held(&self, world: &World, name: &str) -> Option<Location> {
        self.turned.iter().find(|(n, _)| n == name).map_or_else(|| stored(world, name), |(_, a)| *a)
    }

    fn relative_to(&self, world: &World, name: &str) -> Option<String> {
        self.link.as_ref().filter(|(n, _)| n == name).map_or_else(|| setup_relative::relative_to(world, name), |(_, to)| to.clone())
    }

    /// The setup before `name` (`setup_stock::previous`), past the one that goes.
    fn previous(&self, world: &World, name: &str) -> Option<String> {
        let before = setup_stock::previous(world, name)?;
        if self.gone.as_ref() == Some(&before) { setup_stock::previous(world, &before) } else { Some(before) }
    }
}

impl Changes {
    /// A link or an unlink that turns no setup. It carries no place, but it can
    /// give a setup another block.
    pub(in crate::commands) fn link(world: &World, name: &str, to: Option<&str>) -> Result<Self, CommandError> {
        let next = Next { link: Some((name.to_owned(), to.map(str::to_owned))), ..Next::default() };
        Self::block(world, &next)
    }

    /// The delete of a setup, which turns no setup either.
    pub(in crate::commands) fn without(world: &World, name: &str) -> Result<Self, CommandError> {
        Self::block(world, &Next { gone: Some(name.to_owned()), ..Next::default() })
    }

    fn block(world: &World, next: &Next) -> Result<Self, CommandError> {
        Self::collect(world, Vec::new(), |_| Ok(None), |op| block_changes(world, op, next), false)
    }
}

/// How each block that a setup can cut stands there, against the block in the
/// setup that has it. A block of its own is not turned.
#[derive(Clone)]
pub(super) struct Blocks {
    stops: Vec<Stop>,
    /// The one that the program cuts.
    now: Option<Stop>,
}

impl Blocks {
    pub(super) fn of(world: &World, declared: Option<&str>, next: &Next) -> Self {
        let stops = stops_in(world, declared, next);
        let now = origin_of(world, declared, &stops, next).cloned();
        Self { stops, now }
    }

    /// Whether a block stood here in a way in which none stands `after`, or the
    /// reverse, or the block that the program cuts stands in another way. The two
    /// lists can be equal while the program goes from one of the blocks to another.
    fn turned(&self, after: &Self) -> bool {
        let same = |x: &Stop, y: &Stop| setup_relative::same(Some(x.1), Some(y.1));
        let missing = |a: &[Stop], b: &[Stop]| a.iter().any(|x| !b.iter().any(|y| same(x, y)));
        missing(&self.stops, &after.stops)
            || missing(&after.stops, &self.stops)
            || self.now.as_ref().zip(after.now.as_ref()).is_some_and(|(x, y)| !same(x, y))
    }
}

/// A setup that can have the block, and how the block stands in the setup of the
/// operation then.
type Stop = (String, Location);

/// Each setup that can have the block, the nearest one first. These are the stops
/// of `setup_stock::carried_origin`, which reads only the world as it is: a turn,
/// a link or a delete can also make a setup take the block, or leave it.
///
/// A copy that nobody edited, in the hold of the setup before it, is one stop, and
/// the walk goes on behind it (#8790). Which of them the program stands on depends
/// on the operations that are active ([`origin_of`]).
fn stops_in(world: &World, declared: Option<&str>, next: &Next) -> Vec<Stop> {
    let Some(target) = setup::effective(world, declared) else { return Vec::new() };
    let held = |name: &str| next.held(world, name).unwrap_or_default();
    let stop = |name: &str| (name.to_owned(), compose(held(&target), inverse(held(name))));
    let mut stops = Vec::new();
    let mut at = target.clone();
    for _ in setup::names(world) {
        let Some(before) = next.previous(world, &at) else { break };
        let alike = setup_relative::same(next.held(world, &before), next.held(world, &at));
        let carries = match setup_stock::stored(world, &at) {
            Some(pick) => pick == StockSource::FromPrevious,
            None => next.relative_to(world, &at).as_ref() == Some(&before) || !alike,
        };
        if !carries {
            // The setup itself on its own block: no walk starts.
            if at == target || !alike || setup_stock::has_declared_stock(world, Some(&at)) {
                break;
            }
            stops.push(stop(&at));
        }
        at = before;
    }
    stops.push(stop(&at));
    stops
}

/// The setup of `stops` whose block the program cuts: the walk steps over a copy
/// that the program does not enter, as `setup_stock::carried_origin` does.
fn origin_of<'a>(world: &World, declared: Option<&str>, stops: &'a [Stop], next: &Next) -> Option<&'a Stop> {
    let entered = setup_stock::entered_after(world, &setup::effective(world, declared)?, next.program.as_ref());
    let last = stops.len().checked_sub(1)?;
    let at = stops.iter().position(|(name, _)| entered.as_ref().is_none_or(|list| list.contains(name))).unwrap_or(last);
    let has_block = |name: &str| setup::stock_entity(world, Some(name)).is_some();
    // With no block behind the copies, the nearest copy is the block.
    let copy = stops[..at].iter().find(|(name, _)| has_block(name)).filter(|_| !has_block(&stops[at].0));
    Some(copy.unwrap_or(&stops[at]))
}

/// Whether a turn of setups asks for a check of the operation, in the step of
/// the setup `name`. The step of the first one answers also for each setup that
/// stands still: it can take its block from one that turns.
pub(super) fn asks(world: &World, op: &Operation, name: &str, next: &Next) -> bool {
    let declared = op.setup.as_deref();
    let first = next.turned.first().is_some_and(|(n, _)| n == name);
    let still = || !next.turned.iter().any(|(n, _)| setup::belongs(world, declared, n));
    (setup::belongs(world, declared, name) || first && still()) && block_changes(world, op, next)
}

/// Whether the change turns the block under the operation, or puts another one
/// there, and a fixture that the operation can cut stands still.
pub(super) fn block_changes(world: &World, op: &Operation, next: &Next) -> bool {
    let of = |next: &Next| Blocks::of(world, op.setup.as_deref(), next);
    let (before, after) = (of(&Next::default()), of(next));
    let (Some((from, _)), Some((to, _))) = (&before.now, &after.now) else { return false };
    (before.turned(&after) || another(world, from, to, next)) && on_block_of_fixture(world, op)
}

/// Whether the setup `to` has another block than the setup `from`. An equal
/// block at the same place is the same one, as at a paste (`Lay::differs`). A
/// block that names no model can follow the part when its setup turns, so an
/// equal one says nothing then.
fn another(world: &World, from: &str, to: &str, next: &Next) -> bool {
    let block = |name: &str| stock_at(world, &setup::stock_entity_name(world, Some(name)));
    let follows = |name: &str| next.turned.iter().any(|(n, _)| n == name) && block(name).is_some_and(|(shape, _)| !matches!(shape, StockShape::FromModel { .. }));
    from != to && (block(from) != block(to) || follows(from) || follows(to))
}

/// Whether a block turned under the operation ([`Blocks::turned`]) while a fixture
/// that the operation can cut stands still. With a part in one of its two stocks
/// too, the places can stay as well.
pub(super) fn turns_under(world: &World, op: &Operation, before: &Blocks, after: &Blocks) -> bool {
    before.turned(after) && on_block_of_fixture(world, op)
}

/// Whether the operation is on a block in the frame of its setup, and a fixture
/// that it can cut stands still.
fn on_block_of_fixture(world: &World, op: &Operation) -> bool {
    Frame::of(world, op) == Frame::Setup
        && turn_with_setup(world, op).1
        && naming_sources(world, op).iter().any(|n| stock_at(world, n).is_some())
}
