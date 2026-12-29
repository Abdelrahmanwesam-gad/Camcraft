//! The scoped salt of #9075: the rest grid of a setup that carries stock
//! from an earlier one reads a column the program cut through as air
//! (`Held::into_tops` gives the Carried arm `Body::display`, the judged
//! reading). A cache made before #9075 can hold the old false refusal - a
//! holder standing in the air of a turned-over opening judged as uncut
//! stock - so every operation of a carried setup reads `Stale` once and
//! cannot post before regeneration. The reach is the setup's carry and
//! nothing more: `display` differs from the raw tops only when the floor
//! is judged, and a floor is judged only by a turn (`floor_judged ||
//! turn.flips()`, carry.rs), so an operation of a setup that declares its
//! own stock, or of a document without setups, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! `stamp_9091` pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

#[cfg(test)]
thread_local!(static BEFORE_9075: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn law_before_9075() -> bool {
    #[cfg(test)]
    let before = BEFORE_9075.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// Write the #9075 salt into `h` for an operation whose setup carries
/// stock from an earlier one: its rest grid reads the turned-over opening
/// as air now, so a cache saved before the fix reads Stale once.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    if law_before_9075() {
        return;
    }
    if crate::setup_stock::uses_carried_stock(world, setup) {
        h.write(b"turned-over-opening-reads-air-9075");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, AddTool, CreateSetup, History, SetSetupStockSource, SetStock};
    use crate::geometry::Point3;
    use crate::operation::{Height, OpParams, SrcRef, current_stamp};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;
    use crate::tools::catalog;

    fn at(x: f64, y: f64, z: f64) -> Location {
        Location { pos: Point3::new(x, y, z), ..Default::default() }
    }

    /// Setup1 with its own box stock, Setup2 carrying it, and a Face of
    /// Setup1's shape to digest for either setup.
    fn world() -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s1"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("act2"));
        world
    }

    fn face() -> OpParams {
        OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: Height::fixed(35.0), cut_z: Height::fixed(9.0), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        }
    }

    fn now_and_before(world: &World, setup: Option<&str>) -> (u64, u64) {
        let read = || current_stamp(world, "EM-0400-2FL", &SrcRef::Stock, &face(), "Op1", setup).expect("digest").0;
        let now = read();
        BEFORE_9075.with(|c| c.set(true));
        let before = read();
        BEFORE_9075.with(|c| c.set(false));
        (now, before)
    }

    #[test]
    fn the_9075_salt_moves_the_stamp_of_a_carried_setup_only() {
        let world = world();
        let (now, before) = now_and_before(&world, Some("Setup2"));
        assert_ne!(now, before, "an operation of a carried setup reads Stale once");
        let (now, before) = now_and_before(&world, None);
        assert_eq!(now, before, "an operation of the first setup keeps its stamp");
    }

    #[test]
    fn a_document_without_setups_keeps_its_stamps() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("stock"));
        let (now, before) = now_and_before(&world, None);
        assert_eq!(now, before, "the implicit-setup law: bit-for-bit the old stamp");
    }
}