//! The fixture laws on a swing to or from a tool that lies along Y, as the
//! machine turns it (#9840). At A 90 and A -90 each B gives the same tool
//! axis, and the joints that the post writes decide the way of the swing
//! ([`crate::pole_swing`]). So the steel laws read the swing on that way too,
//! and not on the stated one alone.
//!
//! Provenance: our own composition of the workholding laws and the joint
//! solver of the post; no vendor source consulted.

use flecs_ecs::prelude::World;

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::Toolpath;
use crate::fixture::MeshedFixture;
use crate::fixture_struck::padded_hits;
use crate::fixture_table_head::{machine_path_of, same_move, standing_hits};
use crate::machine;
use crate::operation;
use crate::schema::Operation;
use crate::tools::ToolGeom;
use crate::verify::{Warning, Workholding};

/// The steel laws of the post gate on `path`: the steel of `wh`, with the
/// steel that stands still read at the table angle where the table turns
/// under a tilting head (#9778). Where the machine makes a swing to or from a
/// pose along Y on a different way than the path states, that way is read
/// too, and a strike on either one counts. `joints` says that the post writes
/// the joints of the solver ([`crate::pole_swing::JointsOf`]).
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
    joints: bool,
) -> Result<Vec<Warning>, String> {
    let laws = |path: &Toolpath, wh: &Workholding<'_>| padded_hits(path, tool, wh, spindle, meshes, (operation::GOUGE_TOL, swell));
    // A table that turns under a tilting head carries the part away from the
    // steel that stands still: that steel is read on its own path, which
    // takes the joints of the post at each move.
    let run = if wh.fixed.is_empty() { None } else { machine_path_of(world, op, path)? };
    let in_part_frame = Workholding { fixed: if run.is_some() { &[] } else { wh.fixed }, ..*wh };
    let mut hits = laws(path, &in_part_frame);
    if let Some(run) = &run {
        add_new(&mut hits, standing_hits(run, tool, wh.fixed, spindle, meshes, swell));
    }
    if let Some(swings) = machine::of_setup(world, op.setup.as_deref()).1.and_then(|m| crate::pole_swing::of(&m, path, joints)) {
        // The track of stacked rotaries has the joints of each move of the
        // whole path, not of the pieces: its steel is read above.
        let stacked = wh.chain.is_some_and(crate::verify::TurningChain::stacked);
        let on_swing = Workholding { fixed: if stacked { &[] } else { in_part_frame.fixed }, chain: wh.chain.filter(|_| !stacked), ..in_part_frame };
        let struck = laws(&swings.posted.path, &on_swing).into_iter().filter_map(|w| match w {
            Warning::FixtureHit { at, fixture_part } => swings.posted.source(at).map(|at| Warning::FixtureHit { at, fixture_part }),
            _ => None,
        });
        add_new(&mut hits, struck);
    }
    Ok(hits)
}

/// `more` onto `hits`, one report for each move.
fn add_new(hits: &mut Vec<Warning>, more: impl IntoIterator<Item = Warning>) {
    for w in more {
        if !hits.iter().any(|h| same_move(h, &w)) {
            hits.push(w);
        }
    }
}

#[cfg(test)]
#[path = "fixture_pole_b_tests.rs"]
mod tests;
