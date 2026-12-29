//! The scoped salt of #9814. The laws (c), (c4) and (c5) did not read a Trace or an Engrave of the outline of the stock. So a cache
//! made before can hold a neck, a shank or a holder that goes through solid stock on a feed, with a clean verdict. It reads Stale
//! once and cannot post. Only an op on the stock whose shank or holder can go under the top of that stock is salted. The heights
//! and the unknown cases are those of [`super::stamp_9000`]. An op on a part or on a sketch keeps its stamp: the mark law judges it.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9000 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether `src` is the stock or a pick on it, as `boundary_ctx::part_solid_of` tells it from a part, and no drawn profile.
fn on_the_stock(world: &World, setup: Option<&str>, src: &SrcRef) -> bool {
    let stock = crate::setup::stock_entity_name(world, setup);
    let named = match src {
        SrcRef::Stock => return true,
        SrcRef::Entity(name) => *name == stock,
        SrcRef::Selection(items) => items.is_empty() || items.iter().any(|g| g.entity == stock),
    };
    named && crate::sketch_model::source_profiles(world, src).is_empty()
}

/// Write the salt into `h` where a band of the shank or the holder can enter the stock that a Trace or an Engrave follows.
pub(in crate::operation) fn write(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt()
        && matches!(params, OpParams::Trace { edge: None, .. } | OpParams::Engrave { .. })
        && on_the_stock(world, setup, src)
        && super::stamp_9000::under_the_top(world, tool_name, setup, src, params, |_, _| true)
    {
        h.write(b"mark-of-the-stock-9814");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_STOCK_MARK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_STOCK_MARK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_9814_tests.rs"]
mod tests;
