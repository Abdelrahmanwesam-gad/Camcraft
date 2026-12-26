//! Issue #9336: the bounds of a carried round stock reach its true rim.
//!
//! The grid of a round has a column only where the column's centre is in the
//! circle. Where the diameter is no whole number of cells, the last column of a
//! side can be air with metal in it, so the box over the carried body ended up
//! to a half cell inside the round: 0.125 mm for 80 mm. A cutter that went past
//! there at rapid was in metal, and the job posted.
//!
//! A side that ends less than one cell inside the uncut block is read at the
//! block. The block of a round is exact: the carry takes a round at a quarter
//! turn only, and there its mesh has a corner on each axis. A side that the
//! cuts took back by a cell or more keeps its place. A skim of less than one
//! cell reads as not cut, which is the safe side. A box and a stock from a model
//! read as before.
//!
//! Provenance: our own design notes (a cell-centre sample is no proof of air,
//! #6260); no vendor material consulted.

use flecs_ecs::prelude::World;

use super::{Bounds, bounds_in};
use crate::geometry::Point3;
use crate::stock::StockShape;
use crate::stock_sim::{Columns, Dexel};

/// Is the stock that the chain starts on a round?
fn is_round(world: &World, origin: Option<&str>) -> bool {
    crate::setup::stock_entity(world, origin)
        .and_then(|e| crate::model::stock_def_of(world, &e))
        .is_some_and(|s| matches!(s, StockShape::Cylinder { .. }))
}

/// [`bounds_in`], for a round of setup `origin` out to its rim.
pub(super) fn bounds(world: &World, origin: Option<&str>, dex: &Dexel, block: Bounds) -> Option<Bounds> {
    let body = bounds_in(dex, block)?;
    Some(if is_round(world, origin) { to_rim(body, block, Columns::of_grid(dex).cell()) } else { body })
}

/// Each side of `body` that ends less than `cell` inside `block`, at `block`.
fn to_rim((lo, hi): Bounds, (b0, b1): Bounds, cell: f64) -> Bounds {
    let side = |at: f64, rim: f64| if (at - rim).abs() < cell { rim } else { at };
    (Point3::new(side(lo.x, b0.x), side(lo.y, b0.y), lo.z), Point3::new(side(hi.x, b1.x), side(hi.y, b1.y), hi.z))
}

/// The salt of a chain that starts on a round: a path that was judged against
/// the short box reads Stale one time (the #3704 law). No other chain has it.
pub(super) fn write_salt(world: &World, origin: Option<&str>, h: &mut impl std::hash::Hasher) {
    if !skip_salt() && is_round(world, origin) {
        h.write(b"carried-round-rim-9336");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RIM_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RIM_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "round_rim_tests.rs"]
mod tests;
