//! A tilt about a line that the WCS origin is not on (#9837): the clause
//! of the program gate that refuses it by name.
//!
//! A post with no tool tip control turns the program itself: it indexes
//! the work-turning rotary and writes the tip turned about the work
//! offset (`post::rotary_a`, and the same law in linuxcnc.cps, tormach.cps,
//! haas.cps and grblhal.cps). That program is correct only when the work
//! offset is on the rotary's line. A setup states where its origin is from
//! that line (`SetupDef::wcs_from_pivot`, #5455), and no post reads the
//! figure, so a stated distance would post a cut beside the part.
//!
//! Provenance: our own design (issue #9837). The geometry is rigid body
//! motion: a turn about a line and the same turn about a parallel line
//! `d` away differ by a shift of up to `2 d`, and a shift along the line
//! changes nothing. No vendor implementation inspected.
//!
//! The laws:
//! - **What is judged.** Each posted operation with a tilted move, whose
//!   setup states a figure, on a machine whose work-turning rotary the
//!   swing clauses judge. An upright operation keeps the rotary at 0, where
//!   the line moves no word: it posts. A setup that states no figure is
//!   refused by `posting_swing_pivot.rs`; nested rotaries by the chain
//!   clause (`fixture_turning::chain_refusal`).
//! - **What is exempt.** A script that declares `toolTipControl = true`
//!   (it writes G43.4), on a control that has it: there the control finds
//!   the tip, wherever the line is. A script that declares nothing is read
//!   the strict way.
//! - **The distance.** Across the line for one rotary. Two rotaries turn
//!   the work about the point where their lines meet, so there each
//!   direction counts.

use super::index_swing::{Verdict, index_angle, verdict};
use super::swing_pivot::stated;
use crate::{machine, model, setup};
use flecs_ecs::prelude::World;

/// The name of the refusal, one for each operation.
pub const OFF_LINE: &str = "WCS origin off the rotary line";

/// The distance that still reads as on the line, mm: half of the last
/// digit that a post writes in mm.
const ON_LINE_MM: f64 = 5e-4;

/// Whether the control of `m` has tool centre point control: the rule of
/// the script's own `machine.rtcp` (`post::machine_rotary`).
fn has_rtcp(m: &machine::Machine) -> bool {
    m.controller_rtcp != Some(false) && machine::can_tilt(m)
}

/// How far the figure `v` puts the origin from `line` (a unit vector), or
/// from the pivot point when more than one rotary turns the work.
fn distance(v: [f64; 3], line: [f64; 3], stacked: bool) -> f64 {
    let along = if stacked { 0.0 } else { v[0] * line[0] + v[1] * line[1] + v[2] * line[2] };
    let across = [v[0] - along * line[0], v[1] - along * line[1], v[2] - along * line[2]];
    across[0].hypot(across[1]).hypot(across[2])
}

/// The clause: one problem for each tilted operation whose setup states
/// its WCS origin off the rotary's line, in program order. `tip_control`
/// says whether the script that posts a setup declares tool tip control.
pub(super) fn problems(world: &World, tip_control: &dyn Fn(Option<&str>) -> bool) -> Vec<String> {
    let Ok(ops) = super::program_ops(world) else {
        return Vec::new(); // the post refuses the program by name first
    };
    let mut out = Vec::new();
    for (name, e) in ops {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let declared = op.setup.as_deref();
        let Some(v) = stated(world, declared) else { continue };
        let Some(m) = machine::of_setup(world, declared).1 else { continue };
        let Some(Verdict::Judged { letter, line, stacked, .. }) = verdict(&m) else { continue };
        let off = distance(v, line, stacked);
        if off <= ON_LINE_MM {
            continue;
        }
        let Some(cache) = model::toolpath_of(world, &e) else { continue };
        if !cache.path.moves.iter().any(|mv| mv.axis.is_some_and(|a| !crate::cl::is_vertical(&a))) {
            continue;
        }
        if has_rtcp(&m) && tip_control(declared) {
            continue;
        }
        let who = setup::effective(world, declared).map_or_else(|| "the document's setup".to_owned(), |n| format!("setup {n}"));
        let from = if stacked { "the rotary pivot".to_owned() } else { format!("the {letter} centerline") };
        out.push(format!(
            "{name}: {OFF_LINE}: {who} states its WCS origin {off:.3} mm from {from} (wcs_from_pivot [{:.3}, {:.3}, \
             {:.3}]), and the operation tilts to {letter}{:.3}. The post writes no tool tip control on {}: it turns \
             the program about the work offset, so the cut would be in the wrong place and the post is refused. Put \
             the WCS origin of {who} on {from}, or correct the stated figure",
            v[0],
            v[1],
            v[2],
            index_angle(&cache.path, line),
            m.model
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_distance_across_one_line_counts_and_each_direction_from_a_pivot_point() {
        let x = [1.0, 0.0, 0.0];
        assert_eq!(distance([5.0, 0.0, 0.0], x, false), 0.0);
        assert_eq!(distance([5.0, 3.0, 4.0], x, false), 5.0);
        assert_eq!(distance([5.0, 0.0, 0.0], x, true), 5.0);
        // A line that is not along an axis of the document.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert!(distance([7.0, 7.0, 0.0], [s, s, 0.0], false) < 1e-12);
        assert!((distance([7.0, -7.0, 0.0], [s, s, 0.0], false) - 7.0 * std::f64::consts::SQRT_2).abs() < 1e-12);
    }
}
