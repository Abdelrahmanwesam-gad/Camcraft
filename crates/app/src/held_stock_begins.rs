//! Where the part that a setup takes over was cut first (#10010).
//!
//! A carry starts in the setup before it that has a stock of its own. In the same hold that setup does not
//! move the part: the simulation clips the stock to its block, or steps over it, and the cuts of the setups
//! before stay in it (#320, #8770). So the program ahead starts before that setup.
//!
//! The way is the one of the simulation: the setups with a cut that it counts, and between two of them the
//! setups that [`route::route`] says. [`carry::entry`] says how the stock enters each one. Back from the
//! setup that takes the part over, the cuts end
//!
//! - at a new block: an own stock in another hold;
//! - at an own stock that somebody **picked**: another part lies there, also in the same hold (#9854);
//! - at a clip into a setup that cuts on a machine where no setup before it cut: no cut goes with the part to
//!   another machine (#404).
//!
//! A step that the simulation refuses is no such end, and an empty setup on another machine is none.
//! Back on a machine that cut before is none too, because the same part can still be there. The simulation
//! then says why, and the stock is not known.
//!
//! Provenance: our own design.

use flecs_ecs::prelude::{Entity, World};

use super::{Held, TOL, ahead, rough, taken};
use crate::geometry::{Point3, transform_point};
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;
use crate::stock_sim::carry::{self, Entry};
use crate::stock_sim::{Cut, cut_of, route};
use crate::{model, program_entry, setup, setup_relative};

/// Does this operation cut, also where the simulation leaves that out?
pub(super) fn cuts(world: &World, op: &Entity) -> bool {
    model::operation_of(world, op).is_none_or(|op| cut_of(world, &op) != Cut::Nothing)
}

/// The setups before `name` with a cut that the simulation counts, in program order.
fn cut_in(world: &World, name: &str) -> Vec<String> {
    let counted = |e: &Entity| model::operation_of(world, e).is_some_and(|op| cut_of(world, &op) == Cut::Counted);
    ahead(world, None, name).into_iter().filter(|(_, e)| counted(e)).filter_map(|(_, e)| program_entry::effective_setup(world, &e)).collect()
}

/// The setups that the stock is in, from the first of `cuts` to `name`.
fn way(world: &World, cuts: &[String], name: &str) -> Vec<String> {
    let mut way: Vec<String> = Vec::new();
    for to in cuts.iter().cloned().chain([name.to_owned()]) {
        match way.last() {
            None => way.push(to),
            Some(last) if *last == to => {}
            Some(last) => way.extend(route::route(world, Some(last), Some(&to)).into_iter().flatten()),
        }
    }
    way
}

/// Does `at` cut on a machine where no setup before it cut? Then another part lies there. Back on a machine
/// that cut before, the part can still be in its vise, and nobody knows.
fn first_on_its_machine(world: &World, cuts: &[String], at: &str) -> bool {
    let before = cuts.iter().take_while(|c| *c != at);
    cuts.iter().any(|c| c == at) && before.clone().next().is_some() && before.clone().all(|c| carry::one_machine(world, c, at).is_err())
}

/// The setup whose cuts are the first ones in the stock that `name` takes over from `origin`, where the carry
/// starts.
pub(super) fn from(world: &World, origin: &str, name: &str) -> String {
    let names = setup::names(world);
    let own = |s: &str| setup_stock::stored(world, s) == Some(StockSource::Own);
    let cuts = cut_in(world, name);
    let way = way(world, &cuts, name);
    for step in way.windows(2).rev() {
        let (before, at) = (step[0].as_str(), step[1].as_str());
        // The simulation steps over an empty setup with the same block, picked or not.
        let (low, high) = (setup::rank(&names, Some(before)), setup::rank(&names, Some(at)));
        if let Some(picked) = names.get(low + 1..=high).and_then(|passed| passed.iter().rfind(|s| own(s))) {
            return picked.clone();
        }
        let ends = match carry::entry(world, Some(before), Some(at)) {
            Ok(Entry::NewBlock) => true,
            Ok(Entry::Clip) => first_on_its_machine(world, &cuts, at),
            Ok(Entry::Carry(_)) | Err(_) => false,
        };
        if ends {
            return at.to_owned();
        }
    }
    // The first cut is in the block of `origin` or before it.
    match way.first() {
        Some(first) if setup::rank(&names, Some(first)) < setup::rank(&names, Some(origin)) => first.clone(),
        _ => origin.to_owned(),
    }
}

/// [`from`] for the stock that `name` takes over. `None` where it takes none, or where the carry is refused.
pub(super) fn of(world: &World, name: &str) -> Option<String> {
    setup_stock::carried_origin_stock(world, Some(name)).map(|(origin, _, _)| from(world, &origin, name))
}

/// The stock that comes into a setup, where the rest chain does not have all its cuts.
pub(crate) struct Behind {
    pub(crate) held: Held,
    /// It is all inside the block where the chain starts.
    pub(crate) inside: bool,
}

/// The stock that comes into `setup` where a cut before the start of the rest chain is in it. The chain
/// stops at a clip and reads an uncut block there. With no `chain` it stops at `setup` itself: the simulation
/// can bring a part back into the hold where it was cut, and that is a clip too.
///
/// `None` where the chain has the same cuts, and where the side faces are not exact and the chain has a
/// block: that one has more material, never less.
pub(crate) fn behind_a_clip(world: &World, setup: &str, chain: Option<&str>) -> Option<Behind> {
    let (name, _) = taken(world, Some(setup))?;
    let (names, first) = (setup::names(world), of(world, &name)?);
    if setup::rank(&names, Some(&first)) >= setup::rank(&names, chain.or(Some(&name))) {
        return None;
    }
    let held = rough(world, Some(&name)).ok().flatten().filter(|h| h.cut() && (chain.is_none() || h.exact()))?;
    Some(Behind { held, inside: chain.is_some_and(|origin| fits(world, &first, origin).unwrap_or(false)) })
}

/// Is the block of `first` inside the block of `origin`, but for its top? The clip takes that off. Only a box
/// that is square to the axes fills its bounds.
fn fits(world: &World, first: &str, origin: &str) -> Option<bool> {
    let room = model::stock_world_aabb_for(world, Some(origin))?;
    let shape = model::stock_def_of(world, &setup::stock_entity(world, Some(origin))?)?;
    let StockShape::Box { dx, dy, dz } = shape else { return Some(false) };
    let size = [room.max.x - room.min.x, room.max.y - room.min.y, room.max.z - room.min.z];
    if (size[0] * size[1] * size[2] - dx * dy * dz).abs() > 1e-6 * dx * dy * dz {
        return Some(false);
    }
    let block = setup_stock::effective_stock_aabb(world, Some(first))?;
    let turn = setup_relative::transform_between(world, first, origin).ok()?;
    let inside = |i: usize| {
        let corner = Point3::new([block.min.x, block.max.x][i & 1], [block.min.y, block.max.y][i >> 1 & 1], [block.min.z, block.max.z][i >> 2 & 1]);
        let p = transform_point(corner, turn.pos, turn.rot);
        let within = |v: f64, low: f64, high: f64| v >= low - TOL && v <= high + TOL;
        within(p.x, room.min.x, room.max.x) && within(p.y, room.min.y, room.max.y) && p.z >= room.min.z - TOL
    };
    Some((0..8).all(inside))
}
