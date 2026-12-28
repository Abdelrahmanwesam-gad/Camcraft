//! #9636, #9696: a feed of an operation that nobody gave follows the material
//! of the stock, in each chain of changes.
//!
//! An operation stores a number, and not who gave it. So a feed counts as a
//! start value while it is a number that its tool can give: the feed of ANY of
//! its rows (not only the row of the material before), its general feed, or the
//! start value of the kind. A plunge feed counts as one while it is the quarter
//! of such a feed, or of the feed that the operation runs ([`plunge_of`]), or the
//! start value of the kind.
//!
//! - Another material: from the row of the material before, and from the start
//!   value of the kind, a feed goes to the new row up or down
//!   (`cutting_rows::reseeded_params`). From each other start value it only goes
//!   down ([`lower`]).
//! - An edit of the tool, or another tool, can take a number out of that set, and
//!   the feed would then read as one that somebody typed. So it goes along: to the
//!   new number of its row, else down to the next number that the tool gives
//!   ([`on_tool`]). Where no number is lower, it stays, below each of them.
//!
//! A number that somebody typed stays, but for one that is equal to such a number.
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use flecs_ecs::prelude::World;

use crate::cutting_rows::row_in;
use crate::operation::{OpParams, seed_params};
use crate::tools::{Tool, WorkMaterial};

/// The most that a feed gets that nobody gave: the start value of a new operation.
pub const MOST: f64 = 1200.0;
/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.25;

/// The plunge feed of the cutting feed `feed`: whole mm/min, rounded down. It is at
/// least 1, because a post can write less as F0, and never above `feed`.
#[must_use]
pub fn plunge_of(feed: f64) -> f64 {
    (PLUNGE_SHARE * feed.min(MOST) + 1e-6).floor().max(1.0).min(feed)
}

fn usable(feed: f64) -> Option<f64> {
    (feed.is_finite() && feed > 0.0).then_some(feed)
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn has(numbers: &[f64], feed: f64) -> bool {
    numbers.iter().any(|n| same(*n, feed))
}

/// The feed that `tool` gives for `material`: the row in force, else its own.
#[must_use]
pub fn feed_for(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    row_in(tool, material).and_then(|r| usable(r.feed)).or_else(|| usable(tool.feed))
}

/// Each feed that `tool` gives.
fn feeds_of(tool: &Tool) -> Vec<f64> {
    let rows = tool.cutting.iter().filter(|r| !r.is_recipe()).map(|r| r.feed);
    rows.chain([tool.feed]).chain(feed_for(tool, None)).filter_map(usable).collect()
}

/// The plunge feeds that belong to `feeds`.
fn plunges_of(feeds: &[f64]) -> Vec<f64> {
    feeds.iter().map(|f| plunge_of(*f)).collect()
}

/// The cutting and the plunge feed of a milling kind that has the two. The feeds of
/// a Drill and a Thread have their own rule (`feed_rating`).
fn feeds_mut(p: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match p {
        OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Contour { feed, plunge_feed, .. }
        | OpParams::Pocket { feed, plunge_feed, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, .. }
        | OpParams::Offset2D { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Circular { feed, plunge_feed, .. }
        | OpParams::Slot { feed, plunge_feed, .. }
        | OpParams::TrochoidalSlot { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Pocket3D { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Bore { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        _ => None,
    }
}

/// The two feeds that a new operation of the kind of `p` starts with.
fn kind_start(p: &OpParams) -> Option<(f64, f64)> {
    feeds_mut(&mut seed_params(p.kind().ordinal())).map(|(f, d)| (*f, *d))
}

/// `feed` of a milling operation on `tool` where `row` is the row of its new
/// material: the lower one of the two, when `feed` is a number that the tool gives.
#[must_use]
pub(crate) fn lower(tool: &Tool, feed: f64, row: f64) -> f64 {
    if has(&feeds_of(tool), feed) { feed.min(row) } else { feed }
}

/// The plunge feed of `params`, whose cutting feed was `before` and is the new one,
/// where `row` is the feed of the new material's row on `tool`. `true` when it moved.
pub(crate) fn follow_plunge(params: &mut OpParams, before: f64, tool: &Tool, row: f64) -> bool {
    let Some(kind) = kind_start(params) else { return false };
    let mut starts = plunges_of(&feeds_of(tool));
    starts.push(plunge_of(before));
    let Some((feed, plunge)) = feeds_mut(params) else { return false };
    let to = plunge_of(feed.min(row));
    let moves = (has(&starts, *plunge) || same(*plunge, kind.1)) && !same(*plunge, to);
    if moves {
        *plunge = to;
    }
    moves
}

/// The highest of `numbers` that is not above `v`; `v` when each one is.
fn next_lower(numbers: &[f64], v: f64) -> f64 {
    numbers.iter().copied().filter(|n| *n <= v).reduce(f64::max).unwrap_or(v)
}

/// `params`, an operation in `material`, when its tool `was` becomes `now` (an edit
/// of the tool, or another tool): a start value that `now` does not give goes to one
/// that it does. `along`: the feed in force takes the new number of its row, also a
/// higher one (at most [`MOST`]). `None` when nothing moves.
#[must_use]
pub fn on_tool(params: &OpParams, was: &Tool, now: &Tool, material: Option<WorkMaterial>, along: bool) -> Option<OpParams> {
    let kind = kind_start(params)?;
    let (old, new) = (feeds_of(was), feeds_of(now));
    let mut next = params.clone();
    let (feed, plunge) = feeds_mut(&mut next)?;
    let before = (*feed, *plunge);
    let in_force = |t: &Tool| feed_for(t, material);
    if has(&old, *feed) && !same(*feed, kind.0) {
        *feed = match in_force(now) {
            Some(to) if along && in_force(was).is_some_and(|f| same(f, *feed)) => to.min(MOST.max(*feed)),
            _ if has(&new, *feed) => *feed,
            _ => next_lower(&new, *feed),
        };
    }
    let (old, new) = (plunges_of(&old), plunges_of(&new));
    let quarter = same(*plunge, plunge_of(before.0));
    if !same(before.0, *feed) && (quarter || has(&old, *plunge) || same(*plunge, kind.1)) {
        *plunge = plunge_of(*feed);
    } else if has(&old, *plunge) && !quarter && !same(*plunge, kind.1) && !has(&new, *plunge) {
        *plunge = next_lower(&new, *plunge);
    }
    (before != (*feed, *plunge)).then_some(next)
}

/// The operations on the tool `name` that go along when it becomes `now`, and their
/// new parameters.
pub(crate) fn along(world: &World, name: &str, was: &Tool, now: &Tool, up: bool) -> Vec<(String, OpParams)> {
    if feeds_of(was) == feeds_of(now) {
        return Vec::new();
    }
    crate::model::named_entities(world)
        .into_iter()
        .filter_map(|(op_name, e)| {
            let op = crate::model::operation_of(world, &e).filter(|op| op.tool == name)?;
            let material = crate::stock_material::in_force(world, op.setup.as_deref());
            on_tool(&op.params, was, now, material, up).map(|p| (op_name, p))
        })
        .collect()
}

/// `params` with the tool `now` in the place of `was`: the row of the new tool
/// (`cutting_rows::retargeted_params`), then a feed of the old one that no row moved
/// goes on as in [`on_tool`], and the plunge feed follows. `None` when nothing moves.
#[must_use]
pub fn retargeted(params: &OpParams, was: Option<&Tool>, now: &Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>) -> Option<OpParams> {
    let by_row = crate::cutting_rows::retargeted_params(params, now, material, document);
    let next = by_row.as_ref().unwrap_or(params);
    was.and_then(|was| off_the_old_tool(params, next, was, now, material)).or(by_row)
}

fn off_the_old_tool(prev: &OpParams, next: &OpParams, was: &Tool, now: &Tool, material: Option<WorkMaterial>) -> Option<OpParams> {
    let feed_of = |p: &OpParams| feeds_mut(&mut p.clone()).map(|(f, _)| *f);
    let before = feed_of(prev)?;
    if same(before, feed_of(next)?) {
        return on_tool(next, was, now, material, false);
    }
    // The row of the new tool gave the feed; the plunge feed is still that of the old one.
    let mut after = next.clone();
    let (feed, plunge) = feeds_mut(&mut after)?;
    let to = plunge_of(*feed);
    if same(*plunge, to) || !(same(*plunge, plunge_of(before)) || has(&plunges_of(&feeds_of(was)), *plunge)) {
        return None;
    }
    *plunge = to;
    Some(after)
}
