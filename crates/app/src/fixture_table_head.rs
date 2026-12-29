//! Steel that stands still on a machine where one rotary turns the table
//! and one tilts the head (#9778). The pose letters of an operation can
//! post as a turn of the table (B180 under an A head), which carries the
//! part away from a clamp that does not turn. Such steel is judged against
//! the path as the machine runs it: the joints that the post writes
//! (`machine::tilt_chain::JointTrack`), about the table's line through the
//! setup's rotary pivot (`verify::machine_path`). A pose that cannot be read
//! is an `Err`, and the post gate then refuses the operation by name.
//!
//! Provenance: rotation about a fixed line (J. J. Craig, "Introduction to
//! Robotics", ch. 2-4) and RS-274 rotary letters, through our own joint
//! solver and post gate; no vendor source consulted.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::fixture_struck::{grown, padded_hits};
use crate::geometry::Point3;
use crate::machine::{self, AxisLimits, Machine, tilt_chain};
use crate::posting::index_swing::{self, RotaryLine};
use crate::posting::swing_pivot;
use crate::operation;
use crate::schema::Operation;
use crate::verify::{HeadTilt, MachinePath, TablePose, Warning, machine_path};

/// `path` in the frame of the machine, when the op's machine has one
/// rotary of the A/B pair under the part and the other over the head and
/// the post turns the table on this path. None: no such machine, or the
/// table stays at zero, where the frame of the part is that of the machine.
///
/// # Errors
/// By name, when the pose of the machine cannot be read. The steel is then
/// not judged, never read as clear.
pub(crate) fn machine_path_of(world: &World, op: &Operation, path: &Toolpath) -> Result<Option<MachinePath>, String> {
    let Some(m) = machine::of_setup(world, op.setup.as_deref()).1 else { return Ok(None) };
    let Some((tilt, table)) = table_and_head(&m) else { return Ok(None) };
    let pivot = swing_pivot::about(world, op.setup.as_deref()).point;
    read(&m, tilt, table, path, Point3::new(pivot[0], pivot[1], pivot[2])).map_err(|why| {
        format!("a fixture that stands still is not judged: {why} ({} turns the table on {} and tilts the head)", m.model, table.name)
    })
}

/// The head letter and the table rotary of a mixed A/B pair.
fn table_and_head(m: &Machine) -> Option<(HeadTilt, &AxisLimits)> {
    let find = |n: &str| m.axes.iter().find(|a| a.rotary && a.name.trim().eq_ignore_ascii_case(n));
    let (a, b) = (find("A")?, find("B")?);
    match (a.turns_part, b.turns_part) {
        (Some(false), Some(true)) => Some((HeadTilt::A, b)),
        (Some(true), Some(false)) => Some((HeadTilt::B, a)),
        _ => None,
    }
}

fn read(m: &Machine, tilt: HeadTilt, table: &AxisLimits, path: &Toolpath, pivot: Point3) -> Result<Option<MachinePath>, String> {
    if !path.moves.iter().any(|mv| mv.axis.is_some_and(|a| !crate::cl::is_vertical(&a))) {
        return Ok(None); // the letters stay at zero
    }
    let mut track = tilt_chain::JointTrack::new(m);
    if !track.has_pair() {
        return Err("its A and B rotaries do not turn about X and Y".to_owned());
    }
    // A move with no axis keeps the angles. An upright one posts A0 B0, and a table that
    // turns without end goes to the nearest whole turn: the next lean starts from there.
    let mut held = [0.0; 3];
    let mut poses = Vec::with_capacity(path.moves.len());
    for mv in &path.moves {
        match track.step(mv).or_else(|| track.step_upright(mv)) {
            Some(s) => held = s?.joints,
            None if mv.axis.is_some() => held = [0.0; 3],
            None => {}
        }
        let (table, head) = match tilt {
            HeadTilt::A => (held[1], held[0]),
            HeadTilt::B => (held[0], held[1]),
        };
        poses.push(TablePose { table, head });
    }
    if poses.iter().all(|p| p.table == 0.0) {
        return Ok(None);
    }
    let level = match (tilt, index_swing::rotary_line(table)) {
        (HeadTilt::A, RotaryLine::Horizontal(u)) => u[1] >= 1.0 - 1e-9,
        (HeadTilt::B, RotaryLine::Horizontal(u)) => u[0] >= 1.0 - 1e-9,
        _ => false,
    };
    if !level {
        return Err("the line of its table rotary is not along +X or +Y".to_owned());
    }
    if index_swing::off_origin(table) {
        return Err("the stated pivot or offset of its table rotary moves the line off the WCS origin".to_owned());
    }
    machine_path(path, &poses, tilt, pivot).map(Some)
}

/// Two reports of a fixture struck by one move.
pub(crate) fn same_move(a: &Warning, b: &Warning) -> bool {
    matches!((a, b), (Warning::FixtureHit { at: x, .. }, Warning::FixtureHit { at: y, .. }) if x == y)
}

/// #9778: the steel that stands still against the path as the machine runs
/// it, one report for each move of the source path. The steel grows by the
/// pad of that path, as `fixture_struck::op_hits_at` grows it by the smoothing deviation.
pub(crate) fn standing_hits(
    run: &MachinePath,
    tool: (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    fixed: &[FixtureBox],
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
    swell: f64,
) -> Vec<Warning> {
    let steel: Vec<_> = fixed.iter().map(|b| grown(b, run.pad)).collect();
    let meshes: Vec<_> = meshes.iter().map(|m| MeshedFixture::new(m.name.clone(), grown(&m.aabb, run.pad), m.triangles().into())).collect();
    let wh = crate::verify::Workholding { a_turn_short: false, turning: &steel, fixed: &[], axis: None, chain: None };
    let mut out: Vec<Warning> = Vec::new();
    for w in padded_hits(&run.path, tool, &wh, spindle, &meshes, (operation::GOUGE_TOL, swell + run.pad)) {
        let Warning::FixtureHit { at, fixture_part } = w else { continue };
        let Some(&at) = run.source.get(at) else { continue };
        let w = Warning::FixtureHit { at, fixture_part };
        if !out.iter().rev().any(|h| same_move(h, &w)) {
            out.push(w);
        }
    }
    out
}

#[cfg(test)]
#[path = "fixture_table_head_tests.rs"]
mod tests;
