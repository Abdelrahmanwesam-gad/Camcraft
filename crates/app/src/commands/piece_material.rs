//! The answers to a piece whose setups do not say the same material (#9632, `stock_one_piece`). Each
//! one is one undo step of the commands that `main` has: a pick on each stock of the piece, or for
//! the document, or the own stock for a setup. An answer names the piece that the user saw. When
//! the setups, the stocks or the materials are not those any more, nothing is written.
//!
//! Provenance: our own use of `SetStockMaterial`, `SetWorkMaterial` and `SetSetupStockSource`.

use flecs_ecs::prelude::World;

use crate::commands::{CommandError, History, SetSetupStockSource, SetStockMaterial, SetWorkMaterial};
use crate::setup_stock::StockSource;
use crate::stock_one_piece::{self, Piece};
use crate::tools::WorkMaterial;

/// Why an answer to an older reading writes nothing.
pub const CHANGED: &str = "the setups, their stocks or the materials changed before the click. Nothing was written - read the row again";

/// Refused when `seen` is not a piece of the document now.
fn still(world: &World, seen: &Piece) -> Result<(), CommandError> {
    if stock_one_piece::pieces(world).contains(seen) {
        return Ok(());
    }
    Err(CommandError::Invalid(CHANGED.to_owned()))
}

/// Give `material` to each setup of the piece that says another one, or none: the picks of the stock
/// page one after the other, and the pick for the document for a setup without a stock. The active
/// setup stays. Returns how many operations the rows of the material re-seeded.
pub fn give_material(world: &World, history: &mut History, seen: &Piece, material: WorkMaterial) -> Result<usize, CommandError> {
    still(world, seen)?;
    if !seen.can_be(material) {
        return Err(CommandError::Invalid("a setup of the piece has no stock to state the material on - set its stock first".to_owned()));
    }
    history.begin_group("One material");
    let done = pick_each(world, history, seen, material);
    if done.is_ok() {
        history.commit_group();
    } else {
        history.rollback_group(world);
    }
    done
}

fn pick_each(world: &World, history: &mut History, seen: &Piece, material: WorkMaterial) -> Result<usize, CommandError> {
    let (stocks, document) = seen.places(material);
    let mut seeded = 0;
    for said in stocks {
        let pick = SetStockMaterial::of(world, Some(&said.setup), Some(material))?;
        seeded += pick.seeded();
        history.execute(world, pick);
    }
    if document {
        let pick = SetWorkMaterial::new(world, Some(material))?;
        seeded += pick.seeded().1;
        history.execute(world, pick);
    }
    Ok(seeded)
}

/// Let `setup` start from its own stock: it is another piece.
pub fn keep_own_stock(world: &World, history: &mut History, seen: &Piece, setup: &str) -> Result<(), CommandError> {
    still(world, seen)?;
    if seen.with_own_stock() != Some(setup) {
        return Err(CommandError::Invalid(format!("'{setup}' has no stock of its own to start from")));
    }
    history.execute(world, SetSetupStockSource::new(world, setup, StockSource::Own)?);
    Ok(())
}
