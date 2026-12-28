//! #9631: the feed of a turning operation for one turn of the work, as its
//! insert states it.
//!
//! An operation stores its feeds in mm/min, and a lathe post writes
//! F = feed / S with S the speed that the section commands
//! (`posting::posted_rpm_in`), also under constant surface speed, where the
//! spindle turns at another speed. So a feed that is made as (feed per turn) x
//! (that S) posts as the stated feed per turn, whatever the spindle does and
//! whatever maximum the machine, the chuck or the tool has.
//!
//! - A new operation starts at the feed that its insert states, and plunges at
//!   half of it, the share of "Suggested" (`cutting_turn::compute`).
//! - Another insert, or another material, moves a feed that is still such a
//!   start value. A number that somebody typed stays.
//! - An operation that feeds above what its insert states gets a note
//!   ([`finding`]). The note never holds the post.
//!
//! A blade, a form gauge and a threading insert go into the work at the plunge
//! feed. The program has no other feed of theirs: a thread runs at its lead.
//!
//! Provenance: feed per minute = feed per turn x turns per minute, the turning
//! relation of any machining handbook; the rest is our own rule.

use flecs_ecs::prelude::World;

use crate::chip_pair::{BLOCK_FACTOR, Finding};
use crate::cutting_rows::row_in;
use crate::operation::{OpParams, seed_params};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, MM_PER_INCH, Unit};

/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.5;
/// Half of the last digit of a posted feed per turn: less than this is no
/// difference in the program.
const SLACK: f64 = 5e-5;
/// Two feeds (mm/min) that are the same number.
const SAME: f64 = 1e-6;

/// The cutting and the plunge feed, mm/min.
type Feeds = (f64, f64);

/// The feed for one turn (mm) that `tool` states for `material`: its turning
/// data. Else its feed and its speed, from the row in force. A row that names
/// the material can lower the turning data, and never raise it. `None` when the
/// tool states no usable pair.
#[must_use]
pub fn stated(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    let per = |feed: f64, rpm: f64| Some(feed / rpm).filter(|f| rpm > 0.0 && f.is_finite() && *f > 0.0);
    let row = row_in(tool, material);
    let pair = row.as_ref().and_then(|r| per(r.feed, r.rpm)).or_else(|| per(tool.feed, tool.rpm));
    match tool.turning.filter(camcraft_tools::turning_data::TurningData::is_sane).map(|t| t.feed_per_rev) {
        Some(own) if row.is_some_and(|r| r.material.is_some()) => Some(pair.map_or(own, |p| p.min(own))),
        Some(own) => Some(own),
        None => pair,
    }
}

/// The feeds that `tool` gives a turning operation: at `own`, the speed of the
/// operation, else at the speed of the tool for `material`.
fn start(tool: &Tool, material: Option<WorkMaterial>, own: Option<f64>) -> Option<Feeds> {
    let feed = stated(tool, material)? * own.unwrap_or_else(|| crate::cutting_rows::rpm_for(tool, material));
    (feed.is_finite() && feed > 0.0).then_some((feed, PLUNGE_SHARE * feed))
}

/// The cutting and the plunge feed of a turning kind, Threading too.
fn feeds_mut(params: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match params {
        OpParams::Threading { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        other => crate::cutting_turn::turn_feeds_mut(other),
    }
}

/// Does the program of `params` have the plunge feed alone?
fn plunges_only(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::GrooveRough { .. } | OpParams::GrooveFinish { .. } | OpParams::Part { .. } | OpParams::FormTurning { .. } | OpParams::Threading { .. }
    )
}

/// The feeds of `params`, for a kind that feeds per turn.
fn feeds_of(params: &OpParams) -> Option<Feeds> {
    feeds_mut(&mut params.clone()).map(|(f, p)| (*f, *p))
}

/// The fixed start values of the kind of `params`.
fn kind_start(params: &OpParams) -> Option<Feeds> {
    feeds_of(&seed_params(params.kind().ordinal()))
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME
}

/// `params` with the feeds `now`, for each feed that nobody typed: it is still
/// the start value of the kind, or the one of `was`. `None` when nothing moves.
fn follow(params: &OpParams, was: Option<Feeds>, now: Option<Feeds>) -> Option<OpParams> {
    let (kind, now) = (kind_start(params)?, now?);
    let was = was.unwrap_or(kind);
    let mut next = params.clone();
    let (feed, plunge) = feeds_mut(&mut next)?;
    let mut moved = false;
    for (field, starts, to) in [(feed, [kind.0, was.0], now.0), (plunge, [kind.1, was.1], now.1)] {
        if starts.iter().any(|s| same(*s, *field)) && !same(*field, to) {
            *field = to;
            moved = true;
        }
    }
    moved.then_some(next)
}

/// The feeds of a NEW operation, from its insert `tool` for `material`. Every
/// other kind, and an insert that states no feed, keeps the numbers.
pub(crate) fn seed_into(params: &mut OpParams, tool: &Tool, material: Option<WorkMaterial>) {
    if let (Some(now), Some((feed, plunge))) = (start(tool, material, None), feeds_mut(params)) {
        (*feed, *plunge) = now;
    }
}

/// The start values `params` of a new operation on the active setup, at the
/// speed `own` that it is made with.
#[must_use]
pub(crate) fn at_own_speed(world: &World, params: OpParams, tool: &str, own: f64) -> OpParams {
    let Some(tool) = tool_named(world, tool) else { return params };
    let material = crate::stock_material::in_force(world, crate::setup::active(world).as_deref());
    follow(&params, start(&tool, material, None), start(&tool, material, Some(own))).unwrap_or(params)
}

/// `params` of an operation on `setup` with its own speed `own`, when its tool
/// `old` is replaced by `new`. `None` when nothing moves.
#[must_use]
pub fn on_tool_change(world: &World, setup: Option<&str>, params: &OpParams, own: Option<f64>, old: &str, new: &Tool) -> Option<OpParams> {
    let material = crate::stock_material::in_force(world, setup);
    let was = tool_named(world, old).and_then(|t| start(&t, material, own));
    follow(params, was, start(new, material, own))
}

/// The parameters of `op` on `tool` when the material goes from `prev` to
/// `next`. `None` when nothing moves.
#[must_use]
pub(crate) fn on_material_change(op: &Operation, tool: &Tool, prev: Option<WorkMaterial>, next: Option<WorkMaterial>) -> Option<OpParams> {
    follow(&op.params, start(tool, prev, op.spindle_rpm), start(tool, next, op.spindle_rpm))
}

fn tool_named(world: &World, name: &str) -> Option<Tool> {
    crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e))
}

/// A feed per turn in the document's unit.
fn per_turn(mm: f64, unit: Unit) -> String {
    match unit {
        Unit::Millimeters => format!("{mm:.4} mm"),
        Unit::Inches => format!("{:.5} in", mm / MM_PER_INCH),
    }
}

/// The note on the operation `op`, named `name`, that posts the speed `rpm`:
/// it feeds above what its insert states, or its insert states no feed and it
/// still has the start value. A note only: its factor never blocks a post.
#[must_use]
pub(crate) fn finding(world: &World, name: &str, op: &Operation, tool: &Tool, rpm: f64) -> Option<Finding> {
    let (feed, plunge) = feeds_of(&op.params)?;
    if !(rpm.is_finite() && rpm > 0.0) {
        return None;
    }
    let unit = units::of(world);
    let Some(most) = stated(tool, crate::stock_material::in_force(world, op.setup.as_deref())) else {
        return kind_start(&op.params).is_some_and(|s| same(s.0, feed) || same(s.1, plunge)).then(|| Finding {
            factor: 1.0,
            message: format!("{name}: tool {} states no feed per turn, so the feed of this operation is a start value - state the feed of the insert", op.tool),
            phrase: format!("the feed is a start value: {} states no feed per turn", op.tool),
        });
    };
    let (what, feed) = if plunge > feed || plunges_only(&op.params) { ("plunge feed", plunge) } else { ("feed", feed) };
    let runs = feed / rpm;
    (runs > most + SLACK).then(|| {
        let (runs_at, states) = (per_turn(runs, unit), per_turn(most, unit));
        Finding {
            factor: (runs / most).min(BLOCK_FACTOR),
            message: format!("{name}: the {what} is {runs_at} per turn at {rpm:.0} rpm, above the {states} that tool {} states - lower the {what}, or state the higher feed on the tool", op.tool),
            phrase: format!("{what} {runs_at} per turn, above the {states} that {} states", op.tool),
        }
    })
}
