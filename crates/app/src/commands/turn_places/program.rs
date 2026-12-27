//! #8790: the carried stock steps over an old copy in a setup that the program
//! does not enter. So a suppression, a delete, a move or a new operation in one
//! setup can turn the block of another one. No place moves then: an operation on
//! the stock of a fixture is asked about, as at a turn of a setup (`block`).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::block::{Next, block_changes};
use super::{bodies, finds_its_target};
use crate::setup_stock::ProgramStep;
use crate::{model, setup};

/// The operations that a change of the program asks about: the name and the notes
/// before and after. Only the notes are written, because the same command can also
/// state the position of an operation in its setup.
#[derive(Default)]
pub(in crate::commands) struct Asked(Vec<(String, Vec<String>, Vec<String>)>);

impl Asked {
    pub(in crate::commands) fn of(world: &World, step: ProgramStep) -> Self {
        let next = Next { program: Some(step), ..Next::default() };
        let mut rows = Vec::new();
        for (name, e) in setup::operation_order(world) {
            let Some(op) = model::operation_of(world, &e) else { continue };
            let own = match &next.program {
                // It cuts nothing then. When it comes back, that step asks.
                Some(ProgramStep::Out(n)) => *n == name,
                // `Places::place` answers for an operation in its new setup.
                Some(ProgramStep::In(n, to)) => *n == name && *to != op.setup,
                None => false,
            };
            let meta = model::operation_meta_of(world, &e);
            if own || meta.setup_work_offset_probe && finds_its_target(&op.params) || !block_changes(world, &op, &next) {
                continue;
            }
            let mut after = meta.needs_review.clone();
            bodies::ask(&mut after);
            if after != meta.needs_review {
                rows.push((name, meta.needs_review, after));
            }
        }
        Self(rows)
    }

    pub(in crate::commands) fn write(&self, world: &World, forward: bool) {
        for (name, before, after) in &self.0 {
            if let Some(e) = model::find_by_name(world, name) {
                let mut meta = model::operation_meta_of(world, &e);
                meta.needs_review.clone_from(if forward { after } else { before });
                e.entity_view(world).set(meta);
            }
        }
    }
}
