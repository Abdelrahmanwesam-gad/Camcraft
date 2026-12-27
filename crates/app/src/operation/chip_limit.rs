//! The maximum chip load that a tool states (`Tool::max_chip_load`, mm for each tooth)
//! as a limit of the feeds: a suggested one is held to it, a typed one is judged by the
//! post (`chip_pair`). A tool without a number of flutes is not judged, as in the tool
//! editor.
//!
//! Provenance: our own rule; F = fz z n of any machining handbook.

use super::OpParams;
use super::origins::{self, Number};
use crate::commands::tool::clamp::whole_down;
use crate::posting;
use crate::tools::Tool;

/// The stated maximum in mm for each tooth, and the teeth.
pub(crate) fn of(tool: &Tool) -> Option<(f64, f64)> {
    let most = tool.max_chip_load.filter(|v| v.is_finite() && *v > 0.0)?;
    let teeth = tool.flutes.filter(|z| *z > 0)?;
    (tool.turning.is_none() && posting::spins_spindle(tool.kind)).then_some((most, f64::from(teeth)))
}

/// The highest whole feed of `tool` at `rpm`.
pub(crate) fn top(tool: &Tool, rpm: f64) -> Option<f64> {
    of(tool).filter(|_| rpm.is_finite() && rpm > 0.0).map(|(most, teeth)| whole_down(most * teeth * rpm))
}

/// Hold the cutting and the plunge feed of `p`, which `tool` gives, at `rpm`.
pub(super) fn hold(p: &mut OpParams, tool: &Tool, rpm: Option<f64>) {
    let Some(top) = rpm.and_then(|rpm| top(tool, rpm)) else { return };
    if posting::feed_depends_on_spindle(p, Some(tool.kind)) {
        return;
    }
    for n in [Number::Feed, Number::Plunge] {
        if origins::number(p, n).is_some_and(|v| v > top) {
            origins::set(p, n, top);
        }
    }
}

/// Hold the feed of a suggestion, with a note.
pub(crate) fn hold_suggestion(s: &mut crate::cutting::Suggestion, tool: &Tool) {
    let Some(top) = top(tool, s.rpm).filter(|top| s.turning.is_none() && s.feed > *top) else { return };
    s.notes.push(format!("{:.0} mm/min held to {top:.0}: the tool states at most {} mm/tooth", s.feed, tool.max_chip_load.unwrap_or_default()));
    s.feed = top;
    if let Some(hole) = &mut s.hole {
        hole.plunge_feed = top;
    }
}
