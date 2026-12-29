//! #9181: a setup that cuts nothing is not a stop when its machine differs.
//!
//! A probe, or a suppressed operation with no path, does not hold the
//! stock of another machine. The carry asks the setup before that one.
//! A cut on record, including one the simulation leaves out (a torch, a
//! wire, a jet, a laser), a step of the program sim, or a setup on the
//! same machine still stops the walk: a turn and an old copy stay where they are.
//! Provenance: our own design.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::{effective, previous, StockSource};
use crate::model;
use crate::setup;
use crate::stock_sim::{self, Cut};

/// The nearest setup before `name` that the stock stops at.
#[must_use]
pub(super) fn before(world: &World, name: &str) -> Option<String> {
    let limit = setup::names(world).len().max(1);
    let mut prev = previous(world, name)?;
    for _ in 0..limit {
        if !passes(world, &prev, name) {
            return Some(prev);
        }
        prev = previous(world, &prev)?;
    }
    None
}

/// A setup the stock passes: it takes what the one before it leaves,
/// nothing in it cuts, and it mounts a different machine from `consumer`.
fn passes(world: &World, name: &str, consumer: &str) -> bool {
    effective(world, name) == Some(StockSource::FromPrevious)
        && !counts(world, name)
        && crate::setup_mount::machine_of(world, Some(name))
            != crate::setup_mount::machine_of(world, Some(consumer))
}

/// A cut, including one the simulation leaves out (`Cut::NotCounted`: a
/// torch, a wire, a jet, a laser). A probe (`Cut::Nothing`) does not
/// count. A suppressed operation counts only with a path.
fn counts(world: &World, name: &str) -> bool {
    setup::operation_order(world).into_iter().any(|(_, e)| {
        let Some(op) = model::operation_of(world, &e) else {
            return false;
        };
        if setup::effective(world, op.setup.as_deref()).as_deref() != Some(name) {
            return false;
        }
        if stock_sim::cut_of(world, &op) == Cut::Nothing {
            return false;
        }
        !op.suppressed
            || e.entity_view(world)
                .try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty())
                .unwrap_or(false)
    })
}
