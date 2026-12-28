//! #9696: the operations that go along with an edit of their tool, in its undo
//! step (`start_feeds::along`): a feed that is still a number of the tool takes
//! the new one.
//!
//! Provenance: our own command rule.

use flecs_ecs::prelude::World;

use super::ChangeTool;
use crate::commands::{Command, EditOperationParams};
use crate::tools::Tool;

#[derive(Default)]
pub(super) struct Along(Vec<(String, EditOperationParams)>);

impl Along {
    /// `up`: the user edited the tool, so a feed can go up with its row. An operation
    /// that its own gates refuse stays as it is.
    pub(super) fn of(world: &World, name: &str, was: &Tool, now: &Tool, up: bool) -> Self {
        let ops = crate::start_feeds::along(world, name, was, now, up).into_iter();
        Self(ops.filter_map(|(op, p)| EditOperationParams::new(world, &op, p).ok().map(|cmd| (op, cmd))).collect())
    }

    /// A row's seed on the running numbers (`ChangeTool::seeding`) is no edit of the tool.
    pub(super) fn when(self, edit: bool) -> Self {
        if edit { self } else { Self::default() }
    }

    pub(super) fn apply(&self, world: &World) {
        self.0.iter().for_each(|(_, cmd)| cmd.apply(world));
    }

    pub(super) fn invert(&self, world: &World) {
        self.0.iter().rev().for_each(|(_, cmd)| cmd.invert(world));
    }
}

impl ChangeTool {
    /// This edit leaves the operation `op` alone: the command that makes it writes its feeds.
    pub(crate) fn but(mut self, op: &str) -> Self {
        self.along.0.retain(|(name, _)| name != op);
        self
    }
}
