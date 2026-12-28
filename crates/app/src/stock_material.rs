//! A setup stock's workpiece material (#2015): read and land the
//! `StockMaterial` component on a setup's stock entity, and resolve the
//! material that picks a tool's cutting-data row for that setup - the
//! stock's, else the document's, else none (the `Unknown` row).
//!
//! The stock is the one place that states the material. A setup that takes over the stock of
//! an earlier setup has the material of that stock ([`source_setup`]); the material of the
//! document speaks for a project of before, and the first pick writes it on the stock.
//!
//! Provenance: our own design; the read/land split follows
//! `stock_source_only` (#1094). Only `SetStockMaterial`, the project
//! loader and the stock's delete/undo land it.

use flecs_ecs::prelude::*;

use crate::model;
use crate::schema::StockMaterial;
use crate::tools::WorkMaterial;

/// The material the stock entity `e` states, if any.
#[must_use]
pub fn of_entity(world: &World, e: &Entity) -> Option<WorkMaterial> {
    e.entity_view(world).try_get::<&StockMaterial>(|m| m.0)
}

/// The material the stock of the declared setup states, if any.
#[must_use]
pub fn of_setup(world: &World, setup: Option<&str>) -> Option<WorkMaterial> {
    crate::setup::stock_entity(world, setup).and_then(|e| of_entity(world, &e))
}

/// The material in force for a setup's operations: its stock's, else
/// the document's. `None` reads the tools' `Unknown` rows.
#[must_use]
pub fn in_force(world: &World, setup: Option<&str>) -> Option<WorkMaterial> {
    of_setup(world, setup).or_else(|| crate::cutting::material_of(world))
}

/// #8143: the material in force for a setup, in words for a read-only
/// line: the material and where it comes from ("Mild steel (stock of
/// Setup1)", "Brass (document)", or that none is stated).
#[must_use]
pub fn in_force_line(world: &World, setup: Option<&str>) -> String {
    if let Some(m) = of_setup(world, setup) {
        let at = crate::setup::effective(world, setup).map_or_else(String::new, |n| format!(" of {n}"));
        return format!("{} (stock{at})", m.label());
    }
    crate::cutting::material_of(world)
        .map_or_else(|| "Not stated".to_owned(), |m| format!("{} (document)", m.label()))
}

/// The setup whose stock `setup` works on: the first one, where each takes over what the one
/// before it leaves. One block has one material.
#[must_use]
pub fn source_setup(world: &World, setup: Option<&str>) -> Option<String> {
    let mut at = crate::setup::effective(world, setup)?;
    for _ in 0..crate::setup::names(world).len() {
        if crate::setup_stock::effective(world, &at) != Some(crate::setup_stock::StockSource::FromPrevious) {
            break;
        }
        at = crate::setup_stock::previous(world, &at)?;
    }
    Some(at)
}

/// The stocks that are the block of `setup`: its own, and those of the setups that take it
/// over. Each keeps the word in the file, so an older build posts the same.
#[must_use]
pub fn stocks_of(world: &World, setup: Option<&str>) -> Vec<String> {
    let Some(source) = source_setup(world, setup) else { return vec![crate::setup::stock_entity_name(world, setup)] };
    let mut out: Vec<String> = Vec::new();
    for name in crate::setup::names(world) {
        let stock = crate::setup::stock_entity_name(world, Some(&name));
        if source_setup(world, Some(&name)).as_deref() == Some(source.as_str()) && !out.contains(&stock) {
            out.push(stock);
        }
    }
    // The source first.
    let first = crate::setup::stock_entity_name(world, Some(&source));
    out.sort_by_key(|s| *s != first);
    out
}

/// The setups that take over a stock, each with the setup that the stock comes from.
#[must_use]
pub(crate) fn takers(world: &World) -> Vec<(String, String)> {
    crate::setup::names(world).into_iter().filter_map(|name| source_setup(world, Some(&name)).filter(|s| *s != name).map(|s| (name, s))).collect()
}

/// Write (or, `None`, clear) the stock entity's material. A stock that
/// is gone is skipped (idempotent replay).
pub fn land_entity(world: &World, e: &Entity, m: Option<WorkMaterial>) {
    let view = e.entity_view(world);
    match m {
        Some(m) => {
            view.set(StockMaterial(m));
        }
        None => {
            view.remove(world.component::<StockMaterial>());
        }
    }
}

/// [`land_entity`] by the stock's name.
pub fn land(world: &World, stock_name: &str, m: Option<WorkMaterial>) {
    if let Some(e) = model::find_by_name(world, stock_name) {
        land_entity(world, &e, m);
    }
}
