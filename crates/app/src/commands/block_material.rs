//! #9632: the material in force for an operation can change with a command that does not name
//! it: another stock source, a stock that is deleted or made again, a setup that turns or moves
//! in the order. The spindle speed is read from the row of that material each time, so the feed
//! and the steps go with it, by the law of `SetStockMaterial` (`reseeded_params`): a number that
//! is still the seed of before moves, a typed one stays. One undo step with the command.
//!
//! `SetWorkMaterial` and `SetStockMaterial` do this themselves, and so does a door that gives an
//! operation another tool or setup.
//! Provenance: our own command law.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;

use super::Command;
use crate::schema::Operation;
use crate::tools::WorkMaterial;
use crate::{cutting, cutting_rows, model, stock_material};

/// The operations with the material in force for each.
fn stands(world: &World) -> BTreeMap<String, (Operation, Option<WorkMaterial>)> {
    let mut setups: BTreeMap<Option<String>, Option<WorkMaterial>> = BTreeMap::new();
    let ops = model::named_entities(world).into_iter().filter_map(|(name, e)| Some((name, model::operation_of(world, &e)?)));
    ops.map(|(name, op)| {
        let material = *setups.entry(op.setup.clone()).or_insert_with_key(|setup| stock_material::in_force(world, setup.as_deref()));
        (name, (op, material))
    })
    .collect()
}

/// A command with the operations whose material it changed: the name, before, after.
struct WithNumbers {
    command: Box<dyn Command>,
    ops: Vec<(String, Operation, Operation)>,
}

/// Apply `command`; what is returned undoes and redoes it with the numbers of the operations.
pub(super) fn apply(world: &World, command: impl Command + 'static) -> Box<dyn Command> {
    let (before, document) = (stands(world), cutting::material_of(world));
    command.apply(world);
    let command: Box<dyn Command> = Box::new(command);
    if cutting::material_of(world) != document {
        return command;
    }
    let mut ops = Vec::new();
    for (name, (now, material)) in stands(world) {
        let Some((was, prev)) = before.get(&name).filter(|(was, prev)| *prev != material && *was == now) else { continue };
        let Some(tool) = model::find_by_name(world, &was.tool).and_then(|e| model::tool_of(world, &e)) else { continue };
        if let Some(params) = cutting_rows::reseeded_params(&now.params, &tool, *prev, material, document) {
            let next = Operation { params, stamp: None, ..now.clone() };
            ops.push((name, now, next));
        }
    }
    if ops.is_empty() {
        return command;
    }
    let command = WithNumbers { command, ops };
    command.land(world, true);
    Box::new(command)
}

impl WithNumbers {
    fn land(&self, world: &World, after: bool) {
        for (name, was, next) in &self.ops {
            if let Some(e) = model::find_by_name(world, name) {
                e.entity_view(world).set(if after { next.clone() } else { was.clone() });
            }
        }
    }
}

impl Command for WithNumbers {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        self.land(world, true);
    }

    fn invert(&self, world: &World) {
        self.land(world, false);
        self.command.invert(world);
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}
