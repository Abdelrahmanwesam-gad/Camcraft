//! #10144: the stock comes round a fixture that stands still. [`super::castings::cuts_unread`]
//! reads a fixture that comes into the stock; here the stock moves, turns or gets another
//! shape. The gouge check reads no fixture, and the strike check of a setup reads the
//! fixtures of that setup only. So a step that puts the stock round a fixture of another setup
//! asks each operation that cuts this stock, also when its places are on the part. The stock is
//! read as the step leaves it, as the fixture is there (#10111).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::block::{Next, answers, origin_in};
use super::bodies::{Stocks, is_workholding, sources, standing_stocks};
use super::castings::made_from;
use super::in_block::{Moved, sinks};
use super::tag::carried_turn;
use super::version::tag_of;
use crate::fixture_clash::place;
use crate::geometry::Triangle;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse, stored};
use crate::{model, setup};

/// A stock that a step changes: its name, and its solid after the step, as the setup that has
/// the stock holds it.
pub(in crate::commands) type Left = (String, Vec<Triangle>);

/// The stocks that are made from the body `name`, when it gets the shape `new`. The update
/// writes the shape into each of them and moves none.
pub(super) fn reshaped(world: &World, name: &str, new: Moved) -> Vec<Left> {
    let Moved::Shape(tris, _) = new else { return Vec::new() };
    let copies = model::named_entities(world).into_iter().filter(|(stock, _)| made_from(world, stock).is_some_and(|source| source == name));
    copies.map(|(stock, e)| {
        let at = model::transform_of(world, &e).unwrap_or_default();
        (stock, tris.iter().map(|t| place(*t, at)).collect())
    })
    .collect()
}

/// Whether one of the stocks that the step changes is under the operation, with a fixture of
/// another setup in it then.
pub(super) fn comes_round(world: &World, op: &Operation, left: &[Left]) -> bool {
    if left.is_empty() {
        return false;
    }
    let declared = op.setup.as_deref();
    let (own, second) = standing_stocks(world, declared);
    let under = left.iter().filter(|(name, _)| *name == own || second.as_ref() == Some(name));
    under.into_iter().any(|stock| holds_unread(world, op, stock, carried_turn(world, declared, &stock.0).unwrap_or_default()))
}

/// The same for a turn of setups, in the step of the setup `name`. `left` is its own stock after
/// the turn, when that goes along. A setup can take the block of the setup before it, or begin
/// to take it by the turn: then the block turns with the setup, and the fixture stands still.
pub(super) fn turns_round(world: &World, op: &Operation, name: &str, next: &Next, left: Option<&Left>) -> bool {
    let declared = op.setup.as_deref();
    if !answers(world, op, name, next) {
        return false;
    }
    let (Some((from, _)), Some((to, _)), Some(target)) = (origin_in(world, declared, &Next::default()), origin_in(world, declared, next), setup::effective(world, declared)) else { return false };
    // A setup that stands still sees its block as before, unless it takes another one now.
    let turned = setup::belongs(world, declared, name);
    if !turned && from == to {
        return false;
    }
    if to == target && let Some(stock) = left.filter(|_| turned) {
        return holds_unread(world, op, stock, Location::default());
    }
    if to == target && from == to {
        return false;
    }
    let stock = setup::stock_entity_name(world, Some(&to));
    let Some(block) = model::find_by_name(world, &stock).and_then(|e| model::world_facets(world, &e)) else { return false };
    // The world has the block as its setup holds it now.
    let pose = compose(stored(world, &to).unwrap_or_default(), inverse(next.held(world, &target).unwrap_or_default()));
    holds_unread(world, op, &(stock, block.to_vec()), if to == target { Location::default() } else { pose })
}

/// Whether the solid of a fixture of another setup than that of the operation is in the stock.
/// `turn` puts the fixture, which stands in the setup of the operation, into the setup that has
/// the stock. A vise or a plate of CamCraft is no part. An operation on the fixture itself, or
/// on a stock that is made from it, cuts it on purpose.
fn holds_unread(world: &World, op: &Operation, (stock, block): &Left, turn: Location) -> bool {
    let (from, source) = (sources(world, op, Stocks::All), made_from(world, stock));
    let here = setup::effective(world, op.setup.as_deref());
    model::model_entities(world).into_iter().any(|(name, e)| {
        model::is_fixture(world, &e)
            && setup::effective(world, tag_of(world, &e).as_deref()) != here
            && source.as_ref() != Some(&name)
            && from.iter().any(|n| *n != name)
            && !is_workholding(world, &name)
            && model::world_facets(world, &e).is_some_and(|solid| sinks(&solid.iter().map(|t| place(*t, turn)).collect::<Vec<_>>(), block))
    })
}
