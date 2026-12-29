//! The touch of "Probe work offset" in a setup whose own stock somebody picked (#9854).
//!
//! In the same hold the probe expects the height that the cut of an earlier setup left (#8770): the part
//! was not moved, and "Its own stock" is there without a pick. The pick says that another part lies there.
//! That part has its whole height, so the probe touches higher than it expects, and it moves the work
//! offset by the difference. A post alarms only over the tolerance of the probe, and the user types that.
//!
//! ## The laws here
//!
//! - **Each difference holds the post.** A post script of the user need not check the tolerance.
//! - **Only a pick.** Without one the answer is the one of #8770, and nothing is held.
//! - **Only a touch that sets Z.** The cuts before do not move where a probe in X or Y expects a wall: the
//!   user types that size.
//! - **The height is read from the path**, so what is held is what would be posted.
//! - The program cannot know if it is the same part. The line names the way out for both.
//!
//! Provenance: our own design.

use flecs_ecs::prelude::World;

use crate::commands::setup_probe::{find_setup_probe, stock_surface_target};
use crate::operation::OpParams;
use crate::probing::{ProbeDir, ProbeMode};
use crate::setup_stock::{self, StockSource};
use crate::setup_stock_copy::{length, program_setups, touch_of};
use crate::model;

/// The least difference that holds the post, mm: under the output resolution of a post.
const TOL: f64 = 1e-3;

/// One line for each setup of the program whose probe expects another height than its picked own stock has.
#[must_use]
pub(crate) fn program_problems(world: &World) -> Vec<String> {
    program_setups(world).iter().filter_map(|(setup, _)| problem(world, setup)).collect()
}

fn problem(world: &World, setup: &str) -> Option<String> {
    let before = setup_stock::previous(world, setup).filter(|_| setup_stock::stored(world, setup) == Some(StockSource::Own))?;
    let (probe, touch) = touch_of(world, setup).filter(|_| sets_z(world, setup))?;
    let whole = match stock_surface_target(world, Some(setup)) {
        Ok((at, _)) if (at[2] - touch.z).abs() <= TOL => return None,
        Ok((at, _)) => format!("the top of that stock is at Z {}", length(at[2])),
        Err(why) => format!("the top of that stock is not known ({why})"),
    };
    // A block that the user set there stands over what is taken over, and the probe would go into it.
    let first = if setup_stock::has_declared_stock(world, Some(setup)) { format!("delete the stock of '{setup}' and ") } else { String::new() };
    Some(format!(
        "{probe}: 'Probe work offset' of setup '{setup}' expects the stock at Z {}, as an earlier setup left it, but the own stock of \
         '{setup}' was picked, and {whole} - on another part the probe sets a wrong work offset: if it is the same part, {first}let \
         '{setup}' take what '{before}' leaves behind, or if it is another part, turn off 'Probe work offset' in '{setup}'",
        length(touch.z)
    ))
}

/// Does the probe touch the top and set Z?
fn sets_z(world: &World, setup: &str) -> bool {
    let op = find_setup_probe(world, setup).and_then(|name| model::find_by_name(world, &name)).and_then(|e| model::operation_of(world, &e));
    op.is_some_and(|op| matches!(op.params, OpParams::Probe { mode: ProbeMode::Face, dir: ProbeDir::ZNeg, .. }))
}
