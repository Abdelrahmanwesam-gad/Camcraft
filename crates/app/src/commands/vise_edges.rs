//! A stock that would stand at an angle in a vise after a step: the jaws would meet it on
//! edges, and nobody clamps a block so. The contact is judged and not the angle
//! (`vise_grip::on_faces`): a round stock turns by any angle, a hexagon by 60 degrees, a
//! block by quarters.
//!
//! - **The block in the vise** ([`block_on_faces`]). The document makes a box stock square
//!   again round the turned part (`stock_follow`): another block, with faces at the jaws. The
//!   one that is in the vise is not made square, so it is judged as it stands turned.
//! - **The plain turn** of the part, without the vise, asks nothing of this.
//!
//! Provenance: our own reading of our own stock; flat jaws on flat faces are public shop
//! practice.

use flecs_ecs::prelude::World;

use crate::held_stock::{self, Held, Plan};
use crate::stock::StockShape;
use crate::stock_follow::is_square;
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};
use crate::vise_print::stock_print;
use crate::{model, setup, setup_align};

const ON_EDGES: &str = "a jaw would meet an edge of it and no flat face";
const WAY_OUT: &str = "turn the part by 90 degrees, or without the vise";

/// Do the jaws of vise `p`, with its frame on `plan` at the height `floor`, meet `h` on faces?
///
/// # Errors
/// They do not, or the stock cannot be read.
pub(super) fn on_faces(h: &Held, p: &ViseParams, plan: &Plan, floor: f64) -> Result<(), String> {
    let met = vise_grip::on_faces(h, plan, (floor, floor + vise_grip::jaw_reach(p)), around(0.0, p.jaw_width))?;
    if met { Ok(()) } else { Err(ON_EDGES.to_owned()) }
}

/// The refusal `why` of a turn, with what to do when it is one for edges.
pub(super) fn with_the_way_out(why: String) -> String {
    if why.ends_with(ON_EDGES) { format!("{why}: {WAY_OUT}") } else { why }
}

/// The stock of `setup` is a block that goes with the part, in `world` as before the turn by
/// `deg` and in `then` as after it: does the turn leave its faces along the axes?
///
/// # Errors
/// It does not: the vises `held` by name, and what to do.
pub(super) fn block_on_faces(world: &World, then: &World, setup: &str, deg: [f64; 3], held: &[String]) -> Result<(), String> {
    let shape = setup::stock_entity(world, Some(setup)).and_then(|e| model::stock_def_of(world, &e));
    let block = held_stock::taken(world, Some(setup)).is_none() && matches!(shape, Some(StockShape::Box { .. }));
    let square = setup_align::rotation_from_angles(deg).is_some_and(is_square);
    // A stock that stays while the part turns in it is the same block at the jaws.
    if !block || square || stock_print(world, Some(setup)) == stock_print(then, Some(setup)) {
        return Ok(());
    }
    let named: Vec<String> = held.iter().map(|n| format!("'{n}'")).collect();
    Err(format!("the jaws of {} would meet edges of the turned stock and no flat face: {WAY_OUT}", named.join(" and ")))
}
