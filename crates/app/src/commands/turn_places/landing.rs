//! The one place where the edits of a page land with places that were made on a
//! source. Another door (an agent, an Undo) can have given the operation another
//! Source in the meantime: the places then have to lie on that one (#9569).
//! Provenance: our own page law.

use flecs_ecs::prelude::World;

use super::bodies;
use super::draft::PagePlaces;
use super::ground::Ground;
use super::holes::on_its_source;
use super::lays::Lays;
use super::lost::{Lost, has, marks};
use crate::machining2d::pick_reach;
use crate::model;
use crate::operation::{OpParams, SrcRef};
use crate::schema::Operation;

/// The places of `next` that were made on another source than the one that the
/// operation has, and do not lie on it: they are the stored ones again, and the
/// answer names them. A Source that the page itself gives is judged by the hold
/// for a new Source ([`super::ELSEWHERE`]): the user sees both on the page.
pub(crate) fn landed(world: &World, made_on: Option<&SrcRef>, prev: &Operation, next: &mut Operation) -> Lost {
    if made_on.is_none_or(|src| *src == next.src) || prev.src != next.src {
        return Lost::default();
    }
    let all = next.clone();
    PagePlaces::adopt(world, &all, &all.params, &prev.params, &mut next.params)
}

/// The kinds of pending places of `op` that `before` has too, and that do not lie
/// on the source of `op`: a hole on a hole of it, a point inside a body of it or
/// where Generate takes a start.
pub(super) fn judged(world: &World, op: &Operation, before: &OpParams, base: &OpParams) -> Lost {
    let Lost([holes, rest @ ..]) = Lost::between(base, &op.params);
    let mut lost = [holes && !on_its_source(world, op), false, false, false, false];
    if rest.contains(&true) {
        let (ground, lays) = (Ground::of(world, op), Lays::of(world, op, &bodies::part_of(world, op, op.setup.as_deref())));
        let reach = reach(world, op);
        let Lost([_, new @ ..]) = Lost::between(before, &op.params);
        let known = marks(&op.params).zip(marks(before)).zip(marks(base));
        for k in 0..4 {
            lost[k + 1] = rest[k] && match &known {
                Some(((mine, before), base)) => mine[k].iter().any(|p| has(&before[k], *p) && !has(&base[k], *p) && !ground.takes(&lays, *p, reach)),
                // No points: nothing says where they lie.
                None => !new[k],
            };
        }
    }
    Lost(lost)
}

/// How far beside a wall Generate takes a start at most: its reach from the path
/// of the cutter, which is beside the wall. It refuses by name what is farther.
fn reach(world: &World, op: &Operation) -> f64 {
    let stock = if let OpParams::Contour { stock_to_leave, .. } = &op.params { *stock_to_leave } else { 0.0 };
    let tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)).map_or(0.0, |t| t.diameter);
    pick_reach(tool, stock) + tool / 2.0 + stock
}
