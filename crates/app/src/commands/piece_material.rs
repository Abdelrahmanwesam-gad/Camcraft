//! The answers to a piece with two materials (#9632, `stock_one_piece`), each one undo
//! step: [`SetPieceMaterial`] gives one material to each stock of the piece, and
//! [`KeepOwnStock`] lets a setup start from its own stock. Both name what the user saw.
//! When the setups, the stocks or the materials are not those any more, nothing is written.
//!
//! Provenance: our own commands over `SetStockMaterial` and `SetSetupStockSource`.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError, SetSetupStockSource, SetStockMaterial};
use crate::setup_stock::StockSource;
use crate::stock_one_piece::{self, Piece};
use crate::tools::WorkMaterial;

/// Refused when `seen` is not a piece of the document now.
fn still(world: &World, seen: &Piece) -> Result<(), CommandError> {
    if stock_one_piece::pieces(world).contains(seen) {
        return Ok(());
    }
    Err(CommandError::Invalid(CHANGED.to_owned()))
}

/// Why an answer to an older reading writes nothing.
pub const CHANGED: &str = "the setups, their stocks or the materials changed before the click. Nothing was written - read the row again";

/// `SetStockMaterial` on each stock of a piece that says another material.
pub struct SetPieceMaterial(Vec<SetStockMaterial>);

impl SetPieceMaterial {
    /// Refused when the piece is not as it was `seen`, or a setup has no stock to state it on.
    pub fn new(world: &World, seen: &Piece, material: WorkMaterial) -> Result<Self, CommandError> {
        still(world, seen)?;
        // Each operation belongs to one stock, so no part reads what another one writes.
        let parts = seen.to_change(material).into_iter().map(|s| SetStockMaterial::of(world, Some(&s.setup), Some(material)));
        Ok(Self(parts.collect::<Result<_, _>>()?))
    }

    /// How many operations the rows of the material re-seeded.
    #[must_use]
    pub fn seeded(&self) -> usize {
        self.0.iter().map(SetStockMaterial::seeded).sum()
    }
}

impl Command for SetPieceMaterial {
    fn apply(&self, world: &World) {
        self.0.iter().for_each(|part| part.apply(world));
    }

    fn invert(&self, world: &World) {
        self.0.iter().rev().for_each(|part| part.invert(world));
    }
}

/// `SetSetupStockSource` to the own stock of a setup of a piece: it is another piece.
pub struct KeepOwnStock(SetSetupStockSource);

impl KeepOwnStock {
    /// Refused when the piece is not as it was `seen`, or `setup` is no setup of it that can.
    pub fn new(world: &World, seen: &Piece, setup: &str) -> Result<Self, CommandError> {
        still(world, seen)?;
        if seen.with_own_stock() != Some(setup) {
            return Err(CommandError::Invalid(format!("'{setup}' has no stock of its own to start from")));
        }
        SetSetupStockSource::new(world, setup, StockSource::Own).map(Self)
    }
}

impl Command for KeepOwnStock {
    fn apply(&self, world: &World) {
        self.0.apply(world);
    }

    fn invert(&self, world: &World) {
        self.0.invert(world);
    }
}
