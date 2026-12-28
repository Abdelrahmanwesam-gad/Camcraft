//! The operation page's "Cutting data" group on the Feeds tab (M13.2):
//! which values run for the material of the stock (a click shows the stock), the warning
//! where the tool has none for it, the tool's edge material (read only) and flute count, and the "Suggest feeds & speeds" readout with its one
//! explicit Apply. Every write is a command -
//! `ChangeTool`, `ApplyCuttingData` - so undo puts each back; nothing
//! here overwrites a number on its own, and the Apply waits until the
//! page's own draft is applied (a suggestion never clobbers typing).
//!
//! Provenance: our own UI over the handbook formulas in
//! `camcraft_tools::cutting` (public sources named there); no vendor
//! material or text.

use egui::Ui;

use camcraft_app::cutting;
use camcraft_app::operation::recipe;
use camcraft_app::model;
use camcraft_app::tools::ToolMaterial;
use camcraft_app::units;

use super::fields::combo;
use super::layout::{button_enabled, group, hint, list_row, list_row_wrapped, prop_row, prop_row_hint};
use crate::state::{CommandKind, State};

/// The flute counts the combo offers (a stated odd count outside it is
/// shown as its own row, never rewritten).
const FLUTES: [u32; 7] = [1, 2, 3, 4, 5, 6, 8];

/// Draw the group for the operation `name` (the live one; a page whose
/// op is gone draws nothing).
pub(super) fn cutting_group(ui: &mut Ui, state: &mut State, name: &str) {
    let Some(op) = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e))
    else {
        return;
    };
    group(ui, "Cutting data", None, |ui| body(ui, state, name, &op));
}

fn body(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    // The rows show the tool and the speed of the page; what is not applied
    // yet holds the suggestion back.
    let dirty = state.has_page_edits();
    let shown = state.drafted_operation(name, op.clone());
    let op = &shown;
    let u = state.units();
    for words in state.feed_notes(name, op) {
        list_row_wrapped(ui, words);
    }

    // The op's tool: edge material and flutes, edited through ChangeTool
    // (the tool is shared by every op that names it - the hover says so).
    let tool_name = op.tool.clone();
    if let Some(tool) = model::find_by_name(&state.world, &tool_name).and_then(|t| model::tool_of(&state.world, &t)) {
        prop_row_hint(ui, "Tool material", "a fact of the tool: it is set in the tool library", |ui| {
            list_row_wrapped(ui, tool.tool_material.map_or("Not stated", ToolMaterial::label))
        });
        // A combo, not a drag: one discrete pick is one command.
        let mut z_idx = tool.flutes.and_then(|z| FLUTES.iter().position(|f| *f == z)).map_or(0, |i| i + 1);
        let z_names: Vec<String> = std::iter::once("Not stated".to_owned())
            .chain(FLUTES.iter().map(u32::to_string))
            .chain(tool.flutes.filter(|z| !FLUTES.contains(z)).map(|z| z.to_string()))
            .collect();
        if tool.flutes.is_some_and(|z| !FLUTES.contains(&z)) {
            z_idx = z_names.len() - 1;
        }
        let z_refs: Vec<&str> = z_names.iter().map(String::as_str).collect();
        prop_row(ui, "Flutes", |ui| combo(ui, "cut.flutes", &mut z_idx, &z_refs));
        let flutes = match z_idx {
            0 => None,
            i => z_names.get(i).and_then(|n| n.parse::<u32>().ok()),
        };
        if flutes != tool.flutes {
            state.pending.push_back(CommandKind::ChangeTool {
                name: tool_name.clone(),
                tool: camcraft_app::tools::Tool { flutes, ..tool.clone() },
            });
        } else {
            // #225: the spindle speed, editable as rpm or surface speed.
            // (Skipped on a frame that already queued a tool change, so
            // two ChangeTools never race on one tool.)
            super::spindle_row::row(ui, state, &tool_name, &tool, op);
            // #8143: the speed that posts, not the tool's own, is what the op row names.
            let posted = camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), &tool);
            super::spindle_row::op_row(ui, state, name, op, &camcraft_app::tools::Tool { rpm: posted, ..tool.clone() });
            recipe_rows(ui, state, name, op);
            for note in cutting::spindle_override_notes(&state.world, op, &tool) {
                hint(ui, &note);
            }
            // Vc and fz of this operation read the speed it runs at: its
            // own spindle speed when set (#5172), else the tool's.
            let op_tool = camcraft_app::tools::Tool { rpm: op.spindle_rpm.unwrap_or_else(|| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), &tool)), ..tool.clone() };
            op_chip_load_rows(ui, state, &op_tool, u);
        }
    }

    // The suggestion readout, then the one explicit Apply.
    // The table speaks for the operation as the document has it: with edits on
    // the page (another tool, another diameter) its numbers would be those of the
    // tool that the page no longer shows.
    let suggestion = if dirty { Err("the page has edits that are not applied: apply or revert them first".to_owned()) } else { cutting::suggest(&state.world, name) };
    match suggestion {
        Err(why) => {
            list_row(ui, egui::RichText::new(format!("No suggestion: {why}")).weak());
        }
        Ok(s) => {
            let thin = s.thinning.map_or(String::new(), |f| {
                format!(", feed raised x{:.2} for radial chip thinning (hex = fz sin phi)", 1.0 / f)
            });
            // #891: a turning suggestion speaks surface speed and feed
            // per REV, read at the stock's swing diameter.
            // #897: a drill suggestion speaks feed per REV too, read at
            // the diameter that bears the chip.
            let per_rev_at = s.turning.map(|t| t.diameter).or(s.hole.map(|h| h.diameter));
            let readout = match per_rev_at {
                Some(dia) => format!(
                    "Vc {:.0} m/min · f {} {}/rev at Ø {} {}",
                    s.vc,
                    units::len(s.fz, u, 3),
                    u.suffix(),
                    units::len(dia, u, 1),
                    u.suffix()
                ),
                None => format!("Vc {:.0} m/min · fz {} {}", s.vc, units::len(s.fz, u, 3), u.suffix()),
            };
            prop_row_hint(
                ui,
                "Suggested",
                &format!("{} ({}){thin}", s.material.label(), s.tool_material.label()),
                |ui| list_row_wrapped(ui, readout),
            );
            let (feed_now, rpm_now, _) = runs_now(state, op, &s);
            // #7529: a suggestion row says what it is. "Spindle" and "Feed"
            // here repeated the group's own "Spindle speed" and "Feed" rows,
            // so two rows of one group carried one label; a reader of the
            // pane and a screen reader could not tell them apart.
            prop_row(ui, "Suggested spindle speed", |ui| list_row_wrapped(ui, format!("{rpm_now:.0} -> {:.0} rpm", s.rpm)));
            prop_row(ui, "Suggested feed", |ui| list_row_wrapped(ui, format!("{} -> {}", units::feed(feed_now, u), units::feed(s.feed, u))));
            for n in &s.notes {
                hint(ui, n);
            }
            // In the warning the button stands beside the words.
            let live = model::find_by_name(&state.world, &tool_name).and_then(|t| model::tool_of(&state.world, &t));
            if live.is_some_and(|t| recipe::missing(&state.world, op, &t).is_none()) {
                use_suggestion(ui, state, name, op, dirty);
            }
        }
    }
}

/// Under the speed and the feed: which values run for the material of the stock (a click shows
/// the stock, the one place that states it), and the warning where the tool has none, with its
/// button.
pub(super) fn recipe_rows(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    let Some(tool) = model::find_by_name(&state.world, &op.tool).and_then(|t| model::tool_of(&state.world, &t)) else { return };
    if let Some(line) = recipe::line(&state.world, op, &tool) {
        let line = egui::Label::new(egui::RichText::new(line).weak()).wrap().sense(egui::Sense::click());
        if ui.add(line).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("show the stock, which states the material").clicked() {
            match camcraft_app::stock_material::source_setup(&state.world, op.setup.as_deref()) {
                Some(s) => super::browser_pane::click(state, super::browser_tree::Leaf::Stock(s)),
                None => crate::actions::target(state, crate::state::UiTarget::Stock),
            }
        }
    }
    let Some(missing) = recipe::missing(&state.world, op, &tool) else { return };
    ui.add(egui::Label::new(egui::RichText::new(format!("\u{26a0} {}", missing.text())).color(super::theme::current().warn_ink)).wrap());
    let dirty = state.has_page_edits();
    match missing.remedy {
        recipe::Remedy::UseSuggestion => use_suggestion(ui, state, name, op, dirty),
        recipe::Remedy::SaveInTool => {
            let help = format!("each operation of {} on this material runs them then", op.tool);
            if button_enabled(ui, !dirty, "Save in the tool").on_hover_text(help).on_disabled_hover_text("apply or revert the page's own edits first").clicked() {
                state.pending.push_back(CommandKind::ApplyCuttingData(name.to_owned()));
            }
        }
        recipe::Remedy::OpenTool => {
            if super::layout::button(ui, "Open the tool").clicked() {
                state.open_tool_in_library(&op.tool);
            }
        }
    }
}

/// The feed and the speed that `op` runs, and are they those of the suggestion `s`?
fn runs_now(state: &State, op: &camcraft_app::schema::Operation, s: &cutting::Suggestion) -> (f64, f64, bool) {
    // #897: a Drill op's feed is read by reference first, so no frame clones its hole list.
    let feed_now = camcraft_app::cutting_hole::hole_feed(&op.params)
        .or_else(|| cutting::feed_of(&op.params))
        .or_else(|| {
            let mut q = op.params.clone();
            camcraft_app::cutting_turn::turn_feeds_mut(&mut q).map(|(f, _)| *f)
        })
        .unwrap_or(0.0);
    let tool_now = model::find_by_name(&state.world, &op.tool).and_then(|t| model::tool_of(&state.world, &t));
    let rpm_now = op.spindle_rpm.unwrap_or_else(|| tool_now.as_ref().map_or(0.0, |t| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), t)));
    // #5172: an operation that states its own spindle speed does not write the shared tool, so
    // a tool whose Vc still differs is not a reason to offer the suggestion again.
    let data_same = op.spindle_rpm.is_some() || s.turning.is_none() || tool_now.and_then(|t| t.turning).is_some_and(|d| d.vc == s.vc && d.feed_per_rev == s.fz);
    (feed_now, rpm_now, data_same && (feed_now - s.feed).abs() < 1e-9 && (rpm_now - s.rpm).abs() < 1e-9)
}

/// "Use suggestion", where there is one that the operation does not run: in the warning, or
/// under the suggested numbers.
fn use_suggestion(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation, dirty: bool) {
    let same = match cutting::suggest(&state.world, name) {
        Ok(s) => runs_now(state, op, &s).2,
        Err(_) if dirty => false,
        Err(_) => return,
    };
    let why = if dirty { "apply or revert the page's own edits first - a suggestion never overwrites typing" } else { "the operation already runs the suggestion" };
    let clicked = button_enabled(ui, !dirty && !same, "Use suggestion")
        .on_hover_text("write the suggested spindle and feed (one undoable command)")
        .on_disabled_hover_text(why)
        .clicked();
    if clicked {
        state.pending.push_back(CommandKind::ApplyCuttingData(name.to_owned()));
    }
}

fn op_chip_load_rows(ui: &mut Ui, state: &mut State, tool: &camcraft_app::tools::Tool, u: units::Unit) {
    use super::tool_library_dialog::{recipes_derived, recipes_fill, recipes_speeds};
    let vc_line = recipes_fill::surface_speed(tool.diameter, tool.rpm).map_or_else(
        || "not stated (needs tool diameter and spindle rpm)".to_owned(),
        |vc| recipes_derived::vc_text(vc, u),
    );
    prop_row(ui, "Surface speed (Vc)", |ui| list_row(ui, vc_line));
    let refusal = recipes_speeds::fz_refusal(tool.rpm, tool.flutes);
    let (prec, speed) = match u {
        units::Unit::Millimeters => (3, 0.001),
        units::Unit::Inches => (4, 0.0001),
    };
    // A tap feeds at its pitch: a feed per tooth would write a feed that does
    // not post.
    let taps = super::holes_page::says::tap_feed(state).is_some();
    let mut rows = vec![("feed", "Feed per tooth (fz)", "cutting feed", cutting::feed_of(state.op_ui.params()))];
    if !taps {
        rows.push(("plunge_feed", "Plunge fz", "plunge feed", camcraft_app::plunge_feed::plunge_or_drill_feed(state.op_ui.params())));
    }
    for (what, label, edits, feed) in rows {
        let Some(feed) = feed else { continue };
        let fz = recipes_fill::feed_per_tooth(feed, tool.rpm, tool.flutes).unwrap_or_default();
        let line = refusal.map_or_else(|| format!("{} per tooth (edits {edits})", recipes_derived::fz_text(fz, u)), str::to_owned);
        let mut committed = None;
        let typed = super::fields::numeric::typed_in(ui, |ui| {
            prop_row(ui, label, |ui| {
                committed = recipes_speeds::field(ui, recipes_speeds::fz_display(fz, u), recipes_speeds::fz_suffix(u), prec, speed, refusal, label, &line);
            });
        });
        let feed = match committed.map(|v| recipes_speeds::feed_for(recipes_speeds::fz_metric(v, u), tool.rpm, tool.flutes)) {
            Some(Ok(feed)) => feed,
            // The feed per tooth that stood there, typed again.
            None if typed && refusal.is_none() => feed,
            _ => continue,
        };
        state.op_ui.feed_by_user(what, feed);
    }
}

#[cfg(test)]
#[path = "feeds_page_tests.rs"]
mod tests;
