//! Which values an operation runs for the material of its stock, in words: the quiet line of
//! its page, and the warning where its tool has none for that material. The one answer for
//! the page, Issues and an agent.
//!
//! Provenance: our own words over our own rules (`numbers`, `shipped_start`).

use flecs_ecs::prelude::World;

use super::numbers::Cut;
use super::{OpParams, cut_feeds, shipped_start};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, Unit};
use crate::{cutting, cutting_hole, cutting_rows, posting};

/// Where the values come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum From {
    /// The stock states no material.
    NoMaterial,
    Tool,
    Suggestion,
    /// The tool has none for the material: its general values.
    Missing,
}

/// Has a tool of this kind values for each material, in an operation like `p`?
fn speaks(p: &OpParams, tool: &Tool) -> bool {
    let hole = matches!(p, OpParams::Drill { .. });
    (hole && cutting_hole::tabulated(tool.kind) || cutting::tabulated(tool.kind) && (hole || cutting::feed_of(p).is_some()))
        && !matches!(p, OpParams::Thread { .. })
        && !posting::feed_depends_on_spindle(p, Some(tool.kind))
}

fn read(op: &Operation, cut: &Cut<'_>) -> Option<(From, Option<WorkMaterial>)> {
    if !speaks(&op.params, cut.tool) {
        return None;
    }
    let Some(m) = cut.material else { return Some((From::NoMaterial, None)) };
    let has = cutting_rows::row_in(cut.tool, Some(m)).is_some_and(|r| r.material.is_some());
    let from = if has {
        From::Tool
    } else if shipped_start::runs(op, cut) {
        From::Suggestion
    } else {
        From::Missing
    };
    Some((from, Some(m)))
}

/// "Mild steel, from the tool", or "Mild steel, suggested: the tool has no values for it".
/// `None`: a kind of tool that has no values for each material.
#[must_use]
pub fn line(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let (from, m) = read(op, &Cut::of(world, op.setup.as_deref(), &op.tool, tool))?;
    let label = m.map_or("", WorkMaterial::label);
    Some(match from {
        From::NoMaterial => "The stock has no material: general values of the tool".to_owned(),
        From::Tool => format!("{label}, from the tool"),
        From::Suggestion => format!("{label}, suggested: the tool has no values for it"),
        From::Missing => format!("{label}: the tool has no values for it"),
    })
}

/// "S1500 F120".
fn pair(rpm: f64, feed: f64, u: Unit) -> String {
    format!("S{rpm:.0} F{}", units::feed(feed, u))
}

/// The warning where the tool of `op` has no values for the material of the stock: "T1 has no
/// values for Mild steel. S5800 F2320 are its general values. Suggested: S5889 F1413". `None`
/// also where the user typed both the speed and the feed.
#[must_use]
pub fn warning(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let cut = Cut::of(world, op.setup.as_deref(), &op.tool, tool);
    let (from, material) = read(op, &cut)?;
    let material = material.filter(|_| matches!(from, From::Suggestion | From::Missing))?;
    if op.spindle_rpm.is_some() && !op.origins.held_speed && !shipped_start::feed_is_its(op) {
        return None;
    }
    let u = units::of(world);
    let main = cut_feeds::main_feed(&op.params);
    let feed = cut_feeds::feeds(&op.params).into_iter().find(|(what, _)| *what == main)?.1;
    let runs = pair(posting::posted_rpm_in(world, op, tool), feed, u);
    let head = format!("{} has no values for {}", op.tool, material.label());
    if from == From::Suggestion {
        return Some(format!("{head}. The suggestion runs: {runs}"));
    }
    Some(match cutting::suggest_for(world, op, tool, material) {
        Ok(s) if s.rpm == posting::posted_rpm_in(world, op, tool) && s.feed == feed => return None,
        Ok(s) => format!("{head}. It runs {runs}. Suggested: {}", pair(s.rpm, s.feed, u)),
        Err(why) => format!("{head}. It runs {runs}. No suggestion: {why}"),
    })
}
