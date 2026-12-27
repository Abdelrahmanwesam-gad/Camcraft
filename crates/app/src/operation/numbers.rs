//! The speed, the feeds and the steps of an operation for its tool, material
//! and machine as they are now. The one place that calculates them; every door
//! (a new operation, another tool, another material, another setup, a paste, a
//! typed speed, an edit of the tool or the machine) asks it.
//!
//! - [`own`]: the numbers that nobody typed. The feed of the tool for the
//!   material, a quarter of it down; under a typed speed the feed per tooth of
//!   the tool at that speed. Never a stored number, and never compared with one.
//! - [`land`] (`landing`): the same, and the typed numbers from what they mean (`intents`): a
//!   typed speed keeps its surface speed, a typed feed its feed per tooth, and none
//!   goes above the number that the last landed change left.
//! - Another machine alone changes nothing: the post names what is over (#1241), and
//!   Generate takes the numbers that stand.
//! - A feed that is made from another one is rounded down (`whole_down`).
//! - Each feed is held to the machine: across to X and Y, down to Z. One that nobody
//!   typed is held to the maximum chip load of the tool too (`chip_limit`).
//! - A Drill and a Thread never get more than their tool states: the post
//!   refuses more (`feed_rating`).
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use flecs_ecs::prelude::World;

use super::{OpParams, chip_limit};
use super::cut_feeds::feeds;
use super::feed_hold::FeedHold;
pub(crate) use super::intents::{SPEED, fill, is_given, key, landed, settle};
pub(crate) use super::landing::{Changed, Limit, Moved, MovedSpeed, land};
use super::landing;
use super::origins::{self, Number, Origin, Value};
use crate::machining2d::Lead;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::commands::tool::clamp::whole_down;
use crate::{cutting, cutting_rows};

/// What the numbers of an operation are made for.
#[derive(Clone, Copy)]
pub(crate) struct Cut<'a> {
    pub name: &'a str,
    pub tool: &'a Tool,
    pub material: Option<WorkMaterial>,
    /// The material of the document: the running feed of the tool follows it
    /// (#2724).
    pub document: Option<WorkMaterial>,
    pub hold: FeedHold,
}

pub(crate) fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// A kind whose feed is the one that its tool states (#2598).
fn is_rated(p: &OpParams) -> bool {
    matches!(p, OpParams::Drill { .. } | OpParams::Thread { .. })
}

impl<'a> Cut<'a> {
    /// `tool`, named `name`, on `setup` as the document is now.
    pub(crate) fn of(world: &World, setup: Option<&str>, name: &'a str, tool: &'a Tool) -> Self {
        Self { name, tool, material: crate::stock_material::in_force(world, setup), document: cutting::material_of(world), hold: FeedHold::of(world, setup) }
    }

    /// The speed of the tool for the material: its row, else its own.
    pub(crate) fn tool_speed(&self) -> Option<f64> {
        cutting_rows::row_in(self.tool, self.material).and_then(|r| usable(r.rpm)).or_else(|| usable(self.tool.rpm))
    }

    /// The speed that runs: the `typed` one, else that of the tool, at most
    /// the maximum of the spindle.
    pub(crate) fn speed(&self, typed: Option<f64>) -> Option<f64> {
        typed.and_then(usable).or_else(|| self.tool_speed().map(|s| self.hold.spindle.map_or(s, |top| s.min(top))))
    }

    /// Does the tool state a feed for the kind of `p`?
    pub(crate) fn states_a_feed(&self, p: &OpParams) -> bool {
        if is_rated(p) { self.rated().is_some() } else { super::tool_seed::proposed_feed(self.tool, self.material).is_some() }
    }

    /// The most that a Drill and a Thread get.
    pub(super) fn rating(&self, p: &OpParams) -> Option<f64> {
        self.rated().filter(|_| is_rated(p))
    }

    /// The feed that the post judges a Drill and a Thread by.
    fn rated(&self) -> Option<f64> {
        super::feed_rating::rated_feed(self.tool, self.material, self.document)
    }
}

/// The numbers that the tool gives, at a speed that the spindle runs.
fn take(p: &mut OpParams, cut: &Cut<'_>) {
    let tool = &*cut.hold.tool(cut.tool);
    super::tool_seed::seed_from_tool(p, tool, cut.material);
    cutting_rows::seed_into(p, tool, cut.material);
    super::feed_rating::seed_into(p, tool, cut.material, cut.document);
    super::tool_seed::fit_steps(p, tool);
}

/// The numbers of a new operation.
pub(super) fn seed(p: &mut OpParams, cut: &Cut<'_>) {
    take(p, cut);
    chip_limit::hold(p, cut.tool, cut.speed(None));
    cut.hold.axes(p);
}

/// `params` with every number that the tool gives: what stands there when
/// nobody typed any. `speed`: the one that the operation states. A Face in one
/// level and a lead that is no arc stay so.
#[must_use]
pub(crate) fn own(params: &OpParams, speed: Option<f64>, cut: &Cut<'_>) -> OpParams {
    let mut q = params.clone();
    let start = super::seed_params(params.kind().ordinal());
    // From the start values of the kind: a feed or a step that the row of
    // another tool or material gave is taken back.
    for n in [Number::Feed, Number::Plunge, Number::Stepover, Number::Stepdown] {
        origins::put(&mut q, n, &start);
    }
    let at = speed.and_then(usable).zip(cut.tool_speed()).map(|(s, its)| s / its);
    // The feed of the typed speed is held below, not that of the tool's speed.
    take(&mut q, &Cut { hold: if at.is_some() { FeedHold::default() } else { cut.hold }, ..*cut });
    if let Some(k) = at {
        let feed = origins::number(&q, Number::Feed);
        for n in [Number::Feed, Number::Plunge] {
            // The share of the feed before it is a whole number: one rounding.
            let its = if n == Number::Plunge && !is_rated(&q) { feed.map(|f| f * super::tool_seed::PLUNGE_SHARE) } else { origins::number(&q, n) };
            if let Some(v) = its {
                let v = rated(whole_down(v * k), &q, cut);
                origins::set(&mut q, n, v);
            }
        }
    }
    chip_limit::hold(&mut q, cut.tool, cut.speed(speed));
    cut.hold.axes(&mut q);
    if matches!(params, OpParams::Face { stepdown: None, .. }) {
        origins::put(&mut q, Number::Stepdown, params);
    }
    if !matches!(origins::read(params).of(Number::Lead), Some(Value::Shape(Lead::Arc { .. }))) {
        origins::put(&mut q, Number::Lead, params);
    }
    q
}

/// `f`, and for a Drill and a Thread at most what the tool states.
fn rated(f: f64, p: &OpParams, cut: &Cut<'_>) -> f64 {
    cut.rating(p).map_or(f, |top| f.min(top))
}

/// The numbers of `op` that nobody typed, for `cut`; each typed one stays.
#[must_use]
pub(crate) fn given(op: &Operation, cut: &Cut<'_>) -> OpParams {
    let its = own(&op.params, op.spindle_rpm, cut);
    let mut p = op.params.clone();
    for n in origins::read(&op.params).numbers().filter(|n| op.origins.of(*n) == Origin::Given) {
        origins::put(&mut p, n, &its);
    }
    p
}

/// After an edit from `before` to `next` that the user made. `stated`: the numbers that he
/// gave, by their names in the file, also where the value is the one of before; what the
/// edit changed was given too. Those stand as they are. Under another speed each other
/// feed goes with it.
#[must_use]
pub(crate) fn after_edit(world: &World, before: &Operation, mut next: Operation, stated: &[String]) -> Operation {
    // Before any number is made: the mark comes from the typing.
    for what in stated {
        next.origins.state(what);
    }
    let Some(tool) = tool_of(world, &next.tool) else { return next };
    let cut = Cut::of(world, next.setup.as_deref(), "", &tool);
    let stood = feeds(&before.params);
    let is_stated = |what: &str| stated.iter().any(|s| *s == key(what));
    let fresh: Vec<&str> = feeds(&next.params).into_iter().filter(|(what, v)| is_stated(what) || !stood.iter().any(|(w, was)| w == what && origins::close(*was, *v))).map(|(what, _)| what).collect();
    let mut was = before.clone();
    fill(&mut was, &cut);
    for (what, _) in &stood {
        let old = next.origins.intent(&key(what)).is_none() && !fresh.contains(what) && !is_given(&next, what);
        if let Some(i) = was.origins.intent(&key(what)).filter(|_| old) {
            next.origins.intend(&key(what), i.clone());
        }
    }
    if before.spindle_rpm != next.spindle_rpm || before.params.kind() != next.params.kind() {
        let mut params = given(&next, &cut);
        if let Some(rpm) = cut.speed(next.spindle_rpm) {
            landing::put_typed(&next, &mut params, next.spindle_rpm, rpm, &cut, &|what| !fresh.contains(&what));
        }
        if params != next.params {
            (next.params, next.stamp) = (params, None);
        }
    }
    if before.spindle_rpm != next.spindle_rpm {
        next.origins.drop_intent(SPEED);
    }
    settle(&mut next, &cut);
    next
}

fn tool_of(world: &World, name: &str) -> Option<Tool> {
    crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e))
}

/// `op` after a door of the user: each typed number has what it means.
#[must_use]
pub(crate) fn settled(world: &World, mut op: Operation) -> Operation {
    if let Some(tool) = tool_of(world, &op.tool) {
        let cut = Cut::of(world, op.setup.as_deref(), "", &tool);
        settle(&mut op, &cut);
    }
    op
}

/// What the numbers of an operation are made for but the machine, for "did it
/// change?".
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inputs {
    material: (Option<WorkMaterial>, Option<WorkMaterial>),
    /// The tool with everything that gives no number left out.
    tool: Tool,
}

impl Inputs {
    pub(crate) fn of(cut: &Cut<'_>) -> Self {
        let plain = Tool { material_group: String::new(), shank_d: 0.0, shank_len: 0.0, holder_d: 0.0, holder_len: 0.0, ..cut.tool.clone() };
        Self {
            material: (cut.material, cut.document),
            tool: plain,
        }
    }
}
