//! A shipped tool that has no row for the material of the setup and that states its own
//! material (owner, 23 Dec): a new operation starts with the suggestion of the chip table,
//! the speed, the feed and the plunge feed together, inside the limits of the machine. It
//! goes into the operation and never into the tool. The user's own tools keep their general
//! values, with the warning and the button.
//!
//! [`row_for`] is that suggestion as the row that the tool does not have, so the numbers of
//! an operation with a speed of its own are made in one place (`numbers::own`), also when
//! another speed is typed later. It leaves out the raise for a thin chip of an adaptive cut:
//! the entry of such an operation cuts at its full width with the same feed.
//!
//! Provenance: our own rule over our own chip tables (`cutting`, `cutting_hole`).

use std::sync::OnceLock;

use flecs_ecs::prelude::World;

use super::OpParams;
use super::numbers::{Cut, own, usable};
use super::origins::{Number, Origin};
use crate::schema::Operation;
use crate::tools::{Tool, ToolKind, WorkMaterial};
use crate::{cutting, cutting_hole, cutting_rows, posting};
use camcraft_tools::cutting_rows::CuttingRow;

/// Is `tool` one of the shipped tools as it was shipped? Its own material and flutes, stated
/// where the catalog states none, and rows added for a material do not change what it is;
/// another cutter, other general values or another value in a shipped row make it the user's
/// own. A speed that was held to the spindle's `max` when the tool was added is no change,
/// and so are the flute and the free shank of a drill: an older build shipped other ones.
#[must_use]
pub(crate) fn is_shipped(tool: &Tool, max: Option<f64>) -> bool {
    static CATALOG: OnceLock<Vec<Tool>> = OnceLock::new();
    let drill = tool.kind == ToolKind::Drill;
    let general = |t: &Tool| cutting_rows::row_in(t, None).map_or((t.rpm, t.feed), |r| (r.rpm, r.feed));
    CATALOG.get_or_init(|| crate::tools::catalog().into_iter().map(|(_, t)| t).collect()).iter().filter(|c| c.kind == tool.kind && c.diameter == tool.diameter).any(|c| {
        let ((s, f), (s0, f0)) = (general(tool), general(c));
        let held = max.is_some_and(|m| s0 > m && (s - m.floor()).abs() < 1.0 && (f - f0 * s / s0).abs() <= 1.0);
        let stated = |own: bool, shipped: bool, same: bool| same || (own && !shipped);
        ((s, f) == (s0, f0) || held)
            && stated(tool.tool_material.is_some(), c.tool_material.is_some(), tool.tool_material == c.tool_material)
            && stated(tool.flutes.is_some(), c.flutes.is_some(), tool.flutes == c.flutes)
            && c.cutting.iter().filter(|r| !r.is_unknown()).all(|r| tool.cutting.contains(r))
            && (tool.corner_r, tool.tip_angle, tool.pitch, tool.width, tool.tip_diameter) == (c.corner_r, c.tip_angle, c.pitch, c.width, c.tip_diameter)
            && (drill || (tool.flute_len, tool.shank_len) == (c.flute_len, c.shank_len))
            && (tool.shank_d, tool.center_cutting) == (c.shank_d, c.center_cutting)
            && (&tool.outline, &tool.form, &tool.indexable) == (&c.outline, &c.form, &c.indexable)
    })
}

/// The suggestion for the material of `cut`, as the row that its shipped tool does not have;
/// without the limits of the machine. `None`: another source gives the numbers of `p`.
pub(super) fn row_for(p: &OpParams, cut: &Cut<'_>) -> Option<CuttingRow> {
    let (tool, material) = (cut.tool, cut.material?);
    let edge = tool.tool_material?;
    let hole = matches!(p, OpParams::Drill { .. });
    let drills = hole && cutting_hole::tabulated(tool.kind);
    let mills = cutting::tabulated(tool.kind) && (hole || cutting::feed_of(p).is_some());
    if !(drills || mills) || matches!(p, OpParams::Thread { .. }) || posting::feed_depends_on_spindle(p, Some(tool.kind)) {
        return None;
    }
    if cutting_rows::row_in(tool, Some(material)).is_some_and(|r| r.material.is_some()) || !is_shipped(tool, cut.hold.spindle) {
        return None;
    }
    let s = if drills { cutting_hole::compute(cut.name, tool, edge, material, None) } else { cutting::compute(cut.name, tool, tool.flutes?, edge, material, None, None) }.ok()?;
    Some(CuttingRow::plain(Some(material), usable(s.rpm)?, usable(s.feed)?))
}

/// The new operation `op`, whose tool gave its feeds, with the suggestion in their place.
pub(crate) fn made(world: &World, op: Operation) -> Operation {
    let main = if matches!(op.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
    if op.spindle_rpm.is_some() || op.origins.of(main) != Origin::Given {
        return op;
    }
    let Some(tool) = crate::tool_change::tool_named(world, &op.tool) else { return op };
    let setup = op.setup.as_deref();
    let cut = Cut::of(world, setup, &op.tool, &tool);
    let Some(row) = row_for(&op.params, &cut) else { return op };
    let least = crate::cutting_limits::judged_machine(world, setup).0.and_then(|m| m.spindle_min).map_or(0.0, f64::ceil);
    let rpm = cut.hold.spindle.map_or(row.rpm, |top| row.rpm.min(top)).max(least);
    let its = own(&op.params, Some(rpm), &cut);
    let mut op = Operation { spindle_rpm: Some(rpm), ..op };
    for n in [Number::Feed, Number::Plunge, Number::Return] {
        if op.origins.of(n) == Origin::Given {
            super::origins::put(&mut op.params, n, &its);
        }
    }
    op.origins.held_speed = true;
    op
}

/// "from the suggestion for Mild steel: the tool has no values for it", where the operation
/// `op` runs it; where another feed was typed, of the speed alone.
#[must_use]
pub fn words(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let cut = Cut::of(world, op.setup.as_deref(), &op.tool, tool);
    let material: WorkMaterial = cut.material.filter(|_| op.origins.held_speed)?;
    let (row, rpm) = (row_for(&op.params, &cut)?, op.spindle_rpm?);
    // The speed of the suggestion, or that of the machine under it.
    if rpm != row.rpm && cut.hold.spindle.is_none_or(|top| rpm != top || row.rpm < top) {
        return None;
    }
    let (its, feeds) = (own(&op.params, Some(rpm), &cut), |p: &OpParams| super::cut_feeds::feeds(p));
    let main = super::cut_feeds::main_feed(&op.params);
    let same = feeds(&its).iter().find(|(w, _)| *w == main) == feeds(&op.params).iter().find(|(w, _)| *w == main);
    Some(format!("{}from the suggestion for {}: the tool has no values for it", if same { "" } else { "speed " }, material.label()))
}
