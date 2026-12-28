//! The one place where the edits of a page land with places that were made on a
//! source. Another door (an agent, an Undo) can have given the operation another
//! Source in the meantime: the places then have to lie on that one (#9569).
//! Provenance: our own page law.

use flecs_ecs::prelude::World;

use super::draft::{Lost, points, take_places};
use super::ground::Ground;
use super::holes::on_its_source;
use super::lays::Lays;
use super::bodies;
use crate::operation::SrcRef;
use crate::schema::Operation;

/// The places of `next` that were made on another source than the one that the
/// operation has, and do not lie on it: they are the stored ones again, and the
/// answer names them. A Source that the page itself gives is judged by the hold
/// for a new Source ([`super::ELSEWHERE`]): the user sees both on the page.
pub(crate) fn landed(world: &World, made_on: Option<&SrcRef>, prev: &Operation, next: &mut Operation) -> Lost {
    let gone = Lost::between(&prev.params, &next.params);
    if made_on.is_none_or(|src| *src == next.src) || prev.src != next.src || !gone.any() {
        return Lost::default();
    }
    if on_its_source(world, next) && (!gone.beside_holes() || on_outlines(world, next)) {
        return Lost::default();
    }
    take_places(&mut next.params, &prev.params);
    gone
}

/// Whether each point lies on a body or a drawing of the source. A place that is
/// no point is not known there.
fn on_outlines(world: &World, op: &Operation) -> bool {
    let (ground, lays) = (Ground::of(world, op), Lays::of(world, op, &bodies::part_of(world, op, op.setup.as_deref())));
    points(&op.params).is_some_and(|all| all.iter().all(|p| !ground.on(&lays, *p).is_empty()))
}
