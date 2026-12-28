//! SetStockMaterial (#2015): state the workpiece material of the active
//! setup's stock - and seed it: every operation of that setup takes its
//! tool's seeds for the material now in force there (the feed of a row
//! naming it, the row's stepdown / stepover; `cutting_rows`), all in one
//! undo step. `None` clears it, and the document's material speaks for
//! the setup again. #8143: the spindle speed of each operation is read from
//! its tool's row for the material in force there (`cutting_rows::rpm_in`),
//! so a tool shared by two setups runs each setup's row; nothing on the
//! tool entity moves.
//!
//! Provenance: our own command; the shape follows `SetStockSourceOnly`
//! (resolve the stock at construction, snapshot, pure world writes in
//! apply/invert) and `SetWorkMaterial`'s composite of op edits.

use flecs_ecs::prelude::World;

use crate::commands::operation::{follow_material, said};
use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::numbers::Cut;
use crate::setup;
use crate::stock_material;
use crate::tools::WorkMaterial;

pub struct SetStockMaterial {
    /// The stock entity that the active setup works on, at construction.
    stock_name: String,
    /// Each stock that is the same block, with the material that it stated.
    stocks: Vec<(String, Option<WorkMaterial>)>,
    next: Option<WorkMaterial>,
    /// How many operations have other numbers in the material (`commands::follow` moves them).
    moved: usize,
    kept: Vec<(String, String)>,
}

impl SetStockMaterial {
    /// Refused by name when the active setup has no stock yet, or the
    /// stock already states `next`.
    pub fn new(world: &World, next: Option<WorkMaterial>) -> Result<Self, CommandError> {
        let active = setup::active(world);
        let stock = |name: &str| model::find_by_name(world, name).filter(|e| model::is_stock(world, e));
        let mut names = stock_material::stocks_of(world, active.as_deref());
        let stock_name = names.first().cloned().unwrap_or_default();
        if stock(&stock_name).is_none() {
            return Err(CommandError::Invalid(format!("no stock '{stock_name}' - set the stock first")));
        }
        names.retain(|n| stock(n).is_some());
        let stocks: Vec<_> = names.into_iter().map(|n| (n.clone(), stock(&n).and_then(|e| stock_material::of_entity(world, &e)))).collect();
        if stocks.iter().all(|(_, m)| *m == next) {
            return Err(CommandError::Invalid(format!("'{stock_name}' already states that workpiece material")));
        }
        let material = next.or_else(|| crate::cutting::material_of(world));
        let (mut moved, mut kept) = (0, Vec::new());
        for (name, e) in model::named_entities(world) {
            let Some(op) = model::operation_of(world, &e) else { continue };
            // #8143: keyed on the stock entity, so setups that share a stock all follow it.
            let its = setup::stock_entity_name(world, op.setup.as_deref());
            if !stocks.iter().any(|(n, _)| *n == its) {
                continue;
            }
            let Some(tool) = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) else {
                continue;
            };
            let prev_in_force = stock_material::in_force(world, op.setup.as_deref());
            let cut = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
            let (moves, line) = follow_material(world, &name, &op, &Cut { material: prev_in_force, ..cut }, &Cut { material, ..cut })?;
            moved += usize::from(moves);
            kept.extend(line);
        }
        Ok(Self { stock_name, stocks, next, moved, kept })
    }

    /// How many operations the material's rows re-seeded.
    #[must_use]
    pub fn seeded(&self) -> usize {
        self.moved
    }

    /// What it did with the operations' numbers, for the status line.
    #[must_use]
    pub fn said(&self) -> String {
        said(&(if self.seeded() == 0 { String::new() } else { format!("{} operation(s)", self.seeded()) }), &self.kept)
    }

    /// Each operation that kept a number, and the words on it.
    #[must_use]
    pub fn kept(&self) -> &[(String, String)] {
        &self.kept
    }

    /// The stock entity the material was stated on.
    #[must_use]
    pub fn stock_name(&self) -> &str {
        &self.stock_name
    }
}

impl Command for SetStockMaterial {
    fn apply(&self, world: &World) {
        for (name, _) in &self.stocks {
            stock_material::land(world, name, self.next);
        }
    }

    fn invert(&self, world: &World) {
        for (name, prev) in &self.stocks {
            stock_material::land(world, name, *prev);
        }
    }
}
