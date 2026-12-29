//! The B angle of a tool that lies along Y, as the post writes it (#9840).
//! At A 90 and A -90 each B gives the same tool axis, so a path cannot say
//! which B the machine holds there: the letters read it back from rounding.
//! The joint solver of the post does say it. A table that turns without end
//! keeps the B that it held, and a chain with A outside goes to B 0. A swing
//! to or from such a pose sweeps other space for each B, so the steel laws
//! read the swing at the posted B too, and not at the stated one alone.
//!
//! Provenance: RS-274 rotary letters and the singular pose of a two-rotary
//! chain (J. J. Craig, "Introduction to Robotics", ch. 2-4), through our own
//! joint solver; no vendor source consulted.

use flecs_ecs::prelude::World;

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::{Toolpath, angles_to_axis, axis_to_angles};
use crate::fixture::MeshedFixture;
use crate::fixture_struck::padded_hits;
use crate::fixture_table_head::{machine_path_of, same_move, standing_hits};
use crate::machine::{self, Machine, tilt_chain};
use crate::operation;
use crate::schema::Operation;
use crate::tools::ToolGeom;
use crate::verify::{Warning, Workholding};

/// An A this close to 90 is the pole, degrees: the solver's own limit, half
/// the step of an angle in a program.
const POLE: f64 = 5e-4;
/// Two B angles closer than this are one, degrees: the step of an angle.
const SAME_B: f64 = 1e-3;

/// `path` with the B that machine `m` posts at each pose along Y. None when
/// each of them is the stated B already. A pose that the solver refuses keeps
/// its letters: the post refuses it by name.
fn posted(m: &Machine, path: &Toolpath) -> Option<Toolpath> {
    let letters_at_pole = |axis: [f64; 3]| Some(axis_to_angles(axis)).filter(|l| (l[0].abs() - 90.0).abs() < POLE);
    if !path.moves.iter().any(|mv| mv.axis.and_then(letters_at_pole).is_some()) {
        return None;
    }
    let mut track = tilt_chain::JointTrack::new(m);
    if !track.has_pair() {
        return None; // the letters are posted as they come
    }
    let mut out = path.clone();
    let mut changed = false;
    for mv in &mut out.moves {
        let Some(Ok(step)) = track.step(mv).or_else(|| track.step_upright(mv)) else { continue };
        let Some([a, b, _]) = mv.axis.and_then(letters_at_pole) else { continue };
        let off = (step.joints[1] - b).rem_euclid(360.0);
        if off.min(360.0 - off) > SAME_B {
            mv.axis = angles_to_axis([a, step.joints[1], 0.0]).or(mv.axis);
            changed = true;
        }
    }
    changed.then_some(out)
}

/// The steel laws of the post gate on `path`: the steel of `wh`, with the
/// steel that stands still read at the table angle where the table turns
/// under a tilting head (#9778). Where the post writes a different B at a
/// pose along Y, the path with that B is read too, and a strike on either one
/// counts.
///
/// # Errors
/// By name, when the pose of the machine cannot be read.
pub(crate) fn swept_hits(
    world: &World,
    op: &Operation,
    path: &Toolpath,
    tool: (&ToolGeom, &HolderStack),
    wh: &Workholding<'_>,
    (spindle, meshes, swell): (Option<(f64, f64)>, &[MeshedFixture], f64),
) -> Result<Vec<Warning>, String> {
    let read = |path: &Toolpath| -> Result<Vec<Warning>, String> {
        // A table that turns under a tilting head carries the part away from the
        // steel that stands still: that steel is read on its own path.
        let run = if wh.fixed.is_empty() { None } else { machine_path_of(world, op, path)? };
        let in_part_frame = Workholding { fixed: if run.is_some() { &[] } else { wh.fixed }, ..*wh };
        let mut hits = padded_hits(path, tool, &in_part_frame, spindle, meshes, (operation::GOUGE_TOL, swell));
        if let Some(run) = &run {
            add_new(&mut hits, standing_hits(run, tool, wh.fixed, spindle, meshes, swell));
        }
        Ok(hits)
    };
    let mut hits = read(path)?;
    if let Some(at_posted_b) = machine::of_setup(world, op.setup.as_deref()).1.and_then(|m| posted(&m, path)) {
        add_new(&mut hits, read(&at_posted_b)?);
    }
    Ok(hits)
}

/// `more` onto `hits`, one report for each move.
fn add_new(hits: &mut Vec<Warning>, more: Vec<Warning>) {
    for w in more {
        if !hits.iter().any(|h| same_move(h, &w)) {
            hits.push(w);
        }
    }
}

#[cfg(test)]
#[path = "fixture_pole_b_tests.rs"]
mod tests;
