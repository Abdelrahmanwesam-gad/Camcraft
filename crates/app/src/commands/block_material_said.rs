//! #9632: the line on the feeds that went down beside what the user asked for, for the status line
//! and the answer to an agent.
//!
//! A pick of a material moves the start values of the operations that it names, as it always did.
//! It says so in its own words. This line is for the others: a feed that is lower than that law
//! gives. That is an operation on a block that its setup takes over, and a typed feed that is a
//! start value of the tool for another material (`after_pick`).
//! Provenance: our own rule.

use flecs_ecs::prelude::World;

use crate::schema::Operation;
use crate::tools::WorkMaterial;
use crate::{cutting, cutting_rows, model, stock_material, turn_feed};

/// "3 operations: lower feeds for Mild steel", of operations in `setups`; no material where they
/// have more than one.
pub(super) fn line(world: &World, setups: &[Option<String>]) -> String {
    let mut materials: Vec<_> = setups.iter().map(|setup| stock_material::in_force(world, setup.as_deref())).collect();
    materials.dedup();
    let of = match materials[..] {
        [Some(m)] => format!(" for {}", m.label()),
        _ => String::new(),
    };
    format!("{} operation{}: lower feeds{of}", setups.len(), if setups.len() == 1 { "" } else { "s" })
}

/// Each operation before a pick, with its material.
pub(super) fn stood(world: &World) -> Vec<(String, Operation, Option<WorkMaterial>)> {
    let of = |(name, e): (String, flecs_ecs::prelude::Entity)| {
        let op = model::operation_of(world, &e)?;
        let material = stock_material::in_force(world, op.setup.as_deref());
        Some((name, op, material))
    };
    model::named_entities(world).into_iter().filter_map(of).collect()
}

pub(super) fn said(world: &World, stood: &[(String, Operation, Option<WorkMaterial>)]) -> Option<String> {
    let document = cutting::material_of(world);
    let lower = stood.iter().filter(|(name, was, from)| {
        let to = stock_material::in_force(world, was.setup.as_deref());
        let now = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).map(|op| op.params);
        let tool = super::tool(world, &was.tool);
        let (Some(now), Some(tool)) = (now.filter(|now| *now != was.params && *from != to), tool) else { return false };
        let law = cutting_rows::reseeded_params(&was.params, &tool, *from, to, document).or_else(|| turn_feed::on_material_change(was, &tool, *from, to)).unwrap_or_else(|| was.params.clone());
        super::numbers(&mut now.clone()).into_iter().any(|(what, v)| what.contains("feed") && super::number(&law, what).is_some_and(|law| *v < law))
    });
    let setups: Vec<_> = lower.map(|(_, op, _)| op.setup.clone()).collect();
    (!setups.is_empty()).then(|| line(world, &setups))
}
