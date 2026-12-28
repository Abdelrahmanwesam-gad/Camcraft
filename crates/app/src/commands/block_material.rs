//! #9632: the feeds and the steps of an operation whose material in force changes.
//!
//! The spindle speed is read from the row of that material each time, and nobody states a feed
//! with it. So the numbers only go down here ([`lower`]): each feed to the lowest of the one that
//! stands, the one that the tool's row gives in its place (`reseeded_params`) and the one that
//! keeps the feed per tooth at the new speed; each step to the lower of the first two. A number
//! that somebody typed is never exceeded.
//!
//! The history asks this around each command ([`apply`]), whatever else that command does to the
//! operation, in one undo step with it. The two picks of a material (`SetStockMaterial`,
//! `SetWorkMaterial`) move the operations of the stock that they name by their own law, and ask
//! [`lower`] for each other one ([`after_pick`]). An operation that comes from elsewhere (a paste, a move, a
//! cut recipe) brings the speed at which it stood ([`Stood`]). The list of the doors is in
//! `docs/decisions/9632-one-block-one-material.md`.
//! Provenance: our own command law; F = fz z n of any machining handbook.

use std::collections::HashMap;

use flecs_ecs::prelude::*;

use super::Command;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::{cutting, cutting_rows, model, posting, stock_material};

/// The material in force for an operation, and the speed that it runs there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stood {
    pub material: Option<WorkMaterial>,
    pub rpm: f64,
}

impl Stood {
    pub(crate) fn at(op: &Operation, tool: &Tool, material: Option<WorkMaterial>) -> Self {
        Self { material, rpm: posting::posted_rpm_at(op, tool, material) }
    }

    /// `None`: the operation has no tool.
    pub(crate) fn of(world: &World, op: &Operation) -> Option<Self> {
        let tool = tool(world, &op.tool)?;
        Some(Self::at(op, &tool, stock_material::in_force(world, op.setup.as_deref())))
    }

    /// `op` stood here and lands where its setup is now.
    pub(crate) fn land(self, world: &World, op: &mut Operation) {
        let Some(tool) = tool(world, &op.tool) else { return };
        let now = Self::at(op, &tool, stock_material::in_force(world, op.setup.as_deref()));
        if now != self && let Some(params) = lower(&op.params, &op.params, &tool, (self, now), cutting::material_of(world)) {
            (op.params, op.stamp) = (params, None);
        }
    }
}

fn tool(world: &World, name: &str) -> Option<Tool> {
    model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e))
}

/// `now` with no number above the one of `was`, of the row of the tool for the new material, or
/// (a feed) of the feed per tooth that ran. `None`: `now` is so.
pub(crate) fn lower(was: &OpParams, now: &OpParams, tool: &Tool, (from, to): (Stood, Stood), document: Option<WorkMaterial>) -> Option<OpParams> {
    let mut next = now.clone();
    let mut was = was.clone();
    let mut row = cutting_rows::reseeded_params(now, tool, from.material, to.material, document).unwrap_or_else(|| now.clone());
    let slower = if from.rpm > 0.0 && to.rpm > 0.0 && to.rpm < from.rpm { to.rpm / from.rpm } else { 1.0 };
    let (was, row) = (numbers(&mut was), numbers(&mut row));
    let mut moved = false;
    for (what, v) in numbers(&mut next) {
        let of = |all: &[(&str, &mut f64)]| all.iter().find(|(name, _)| *name == what).map(|(_, v)| **v);
        let stood = of(&was).unwrap_or(*v);
        let kept = if what.contains("feed") { share(stood, slower) } else { stood };
        let to = v.min(kept).min(of(&row).unwrap_or(*v));
        moved |= to < *v;
        *v = to;
    }
    moved.then_some(next)
}

/// The numbers of `op` after a pick that gives it another material. `named`: the pick is for the
/// stock of its own setup, or for the document where that stock states none. Somebody chose the
/// material for this operation then, so its seeds go to the row (`reseeded_params`).
pub(crate) fn after_pick(op: &Operation, tool: &Tool, (from, to): (Option<WorkMaterial>, Option<WorkMaterial>), document: Option<WorkMaterial>, named: bool) -> Option<OpParams> {
    if named {
        return cutting_rows::reseeded_params(&op.params, tool, from, to, document);
    }
    lower(&op.params, &op.params, tool, (Stood::at(op, tool, from), Stood::at(op, tool, to)), document)
}

/// `feed` at `slower` times the speed, rounded down to 1 mm/min as a post writes it. Not under
/// that: it posts as F0.
fn share(feed: f64, slower: f64) -> f64 {
    if slower < 1.0 { (feed * slower + 1e-6).floor().max(feed.min(1.0)) } else { feed }
}

/// The feeds (mm/min) and the steps that `p` states, by name. A 0 ("Auto") states nothing. Not
/// here: a turned thread feeds by its lead, and a probe, a torch, a jet, a wire and an electrode
/// turn no cutter.
fn numbers(p: &mut OpParams) -> Vec<(&'static str, &mut f64)> {
    let mut out: Vec<(&'static str, &mut f64)> = Vec::new();
    match p {
        OpParams::Contour { feed, plunge_feed, finish_feed, stepdown, links, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepdown", stepdown)]);
            out.extend(finish_feed.as_mut().map(|v| ("finish feed", v)));
            out.extend(entry(links));
        }
        OpParams::Finish3D { feed, plunge_feed, boundary_feed, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed)]);
            out.extend(boundary_feed.as_mut().map(|v| ("boundary feed", v)));
        }
        OpParams::TrochoidalSlot { feed, plunge_feed, return_feed, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("return feed", return_feed)]);
        }
        OpParams::Face { feed, plunge_feed, stepdown, stepover, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepover", stepover)]);
            out.extend(stepdown.as_mut().map(|v| ("stepdown", v)));
        }
        OpParams::Pocket { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Offset2D { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Slot { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::Pocket3D { feed, plunge_feed, stepdown, stepover, links, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, stepdown, stepover, links, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed), ("stepdown", stepdown), ("stepover", stepover)]);
            out.extend(entry(links));
        }
        OpParams::Circular { feed, plunge_feed, links, .. }
        | OpParams::Bore { feed, plunge_feed, links, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, links, .. } => {
            out.extend([("feed", feed), ("plunge feed", plunge_feed)]);
            out.extend(entry(links));
        }
        OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Drill { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::Facing { feed, plunge_feed, .. }
        | OpParams::ProfileRough { feed, plunge_feed, .. }
        | OpParams::ProfileFinish { feed, plunge_feed, .. }
        | OpParams::GrooveRough { feed, plunge_feed, .. }
        | OpParams::GrooveFinish { feed, plunge_feed, .. }
        | OpParams::Part { feed, plunge_feed, .. }
        | OpParams::Chamfering { feed, plunge_feed, .. }
        | OpParams::TaperTurning { feed, plunge_feed, .. }
        | OpParams::MultiPassTurning { feed, plunge_feed, .. }
        | OpParams::FormTurning { feed, plunge_feed, .. }
        | OpParams::BoringTurning { feed, plunge_feed, .. }
        | OpParams::Thread { feed, plunge_feed, .. } => out.extend([("feed", feed), ("plunge feed", plunge_feed)]),
        OpParams::SlotUndercut(op) => out.extend([("feed", &mut op.feed), ("plunge feed", &mut op.plunge_feed)]),
        // No other arm: a new kind does not compile until it states its feeds here.
        OpParams::Threading { .. }
        | OpParams::Probe { .. }
        | OpParams::PlasmaProfile(_)
        | OpParams::WaterjetProfile(_)
        | OpParams::LaserProfile(_)
        | OpParams::CenterPunch(_)
        | OpParams::WireContour(_)
        | OpParams::SinkerBurn(_)
        | OpParams::SinkerSideBurn(_) => {}
    }
    out
}

fn entry(links: &mut crate::links::Links) -> impl Iterator<Item = (&'static str, &mut f64)> {
    let a = &mut links.approach;
    [("ramp entry feed", &mut a.ramp_feed), ("entry plunge feed", &mut a.plunge_feed)].into_iter().filter(|(_, v)| **v > 0.0)
}

/// The material in force for each operation.
fn materials(world: &World) -> HashMap<Entity, Option<WorkMaterial>> {
    let setups = stock_material::in_force_each(world);
    let (document, first) = (cutting::material_of(world), setups.first().map_or_else(|| stock_material::in_force(world, None), |s| s.1));
    let mut out = HashMap::new();
    world.each_entity::<&Operation>(|e, op| {
        let of = |s: &String| setups.iter().find(|(n, _)| n == s).map_or(document, |(_, m)| *m);
        out.insert(*e, op.setup.as_ref().map_or(first, of));
    });
    out
}

/// A command with the operations whose numbers went down with it: the name, before, after.
struct WithNumbers {
    command: Box<dyn Command>,
    ops: Vec<(String, Operation, Operation)>,
}

/// Apply `command`; what is returned undoes and redoes it with the numbers of the operations.
pub(super) fn apply(world: &World, command: impl Command + 'static) -> Box<dyn Command> {
    if command.settles_feeds() {
        command.apply(world);
        return Box::new(command);
    }
    let before = materials(world);
    command.apply(world);
    let mut changed: Vec<String> = materials(world)
        .into_iter()
        .filter(|(e, now)| before.get(e).is_some_and(|was| was != now))
        .filter_map(|(e, _)| model::name_of(world, &e))
        .collect();
    changed.sort();
    let command: Box<dyn Command> = Box::new(command);
    if changed.is_empty() {
        return command;
    }
    // Few commands get here, so only they pay for the numbers of before: back and again, as undo
    // and redo do.
    let read = |name: &String| {
        let op = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e))?;
        Some((Stood::of(world, &op)?, op))
    };
    command.invert(world);
    let stood: Vec<_> = changed.iter().map(read).collect();
    command.apply(world);
    let document = cutting::material_of(world);
    let mut ops = Vec::new();
    for (name, was) in changed.into_iter().zip(stood) {
        let (Some((from, was)), Some((to, now))) = (was, read(&name)) else { continue };
        let Some(tool) = tool(world, &now.tool) else { continue };
        if let Some(params) = lower(&was.params, &now.params, &tool, (from, to), document) {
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

    fn settles_feeds(&self) -> bool {
        true
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}

#[cfg(test)]
#[path = "block_material_tests.rs"]
mod tests;
