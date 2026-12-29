//! Steel that stands still on a machine where one rotary turns the table
//! and one tilts the head (#9778). The pose letters of an operation can
//! post as a turn of the table (B180 under an A head), which carries the
//! part away from a clamp that does not turn. Such steel is judged against
//! the path as the machine runs it: the joints that the post writes
//! (`machine::tilt_chain::JointTrack`), about the table's line through the
//! setup's rotary pivot (`verify::machine_path`). A pose that cannot be read
//! is an `Err`, and the post gate then refuses the operation by name.
//!
//! A table that states `rollover: true`, or does not state it, can go round
//! the other way to the same pose (#9841). Its path is then read on each way.
//! Steel that rides the part is read on the other ways too, in the frame of
//! the part (#9929): there the tool goes round the part on the other side.
//! Under a B head the letters of the path do not turn as an A table does, so
//! the posted way is read by the joints there too (#9934).
//!
//! Provenance: rotation about a fixed line (J. J. Craig, "Introduction to
//! Robotics", ch. 2-4) and RS-274 rotary letters, through our own joint
//! solver and post gate; no vendor source consulted.

use flecs_ecs::prelude::World;

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::Toolpath;
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::fixture_struck::{grown, padded_hits};
use crate::geometry::Point3;
use crate::machine::{self, AxisLimits, Machine, tilt_chain};
use crate::posting::index_swing::{self, RotaryLine};
use crate::posting::swing_pivot;
use crate::operation;
use crate::schema::Operation;
use crate::tools::ToolGeom;
use crate::verify::{HeadTilt, MachinePath, PartTurn, TablePose, Warning, machine_path, other_ways, part_turns, posted_turns, steel_stack};

/// `path` in the frame of the machine, when the op's machine has one
/// rotary of the A/B pair under the part and the other over the head and
/// the post turns the table on this path. None: no such machine, or the
/// table stays at zero, where the frame of the part is that of the machine.
/// The first path is the turn as posted; the others are the ways that the
/// control can take instead (#9841). The steel must clear each of them.
///
/// # Errors
/// By name, when the pose of the machine cannot be read. The steel is then
/// not judged, never read as clear.
pub(crate) fn machine_path_of(world: &World, op: &Operation, path: &Toolpath) -> Result<Option<Vec<MachinePath>>, String> {
    let Some(m) = machine::of_setup(world, op.setup.as_deref()).1 else { return Ok(None) };
    on_machine(&m, path, || swing_pivot::about(world, op.setup.as_deref()).point)
}

/// [`machine_path_of`] on machine `m`, its rotary pivot at `pivot`.
fn on_machine(m: &Machine, path: &Toolpath, pivot: impl FnOnce() -> [f64; 3]) -> Result<Option<Vec<MachinePath>>, String> {
    if let Some(a) = half_stated(m).filter(|_| leans(path)) {
        return Err(format!(
            "a fixture that stands still is not judged: {} states for one rotary of its A/B pair whether it turns the part, and not for {} - load the machine again",
            m.model, a.name
        ));
    }
    let Some((tilt, table)) = table_and_head(m) else { return Ok(None) };
    let [x, y, z] = pivot();
    read(m, tilt, table, path, Point3::new(x, y, z)).map_err(|why| {
        format!("a fixture that stands still is not judged: {why} ({} turns the table on {} and tilts the head)", m.model, table.name)
    })
}

/// True when a move of `path` stands off the upright.
pub(crate) fn leans(path: &Toolpath) -> bool {
    path.moves.iter().any(|mv| mv.axis.is_some_and(|a| !crate::cl::is_vertical(&a)))
}

/// The rotaries A and B of `m`, when it has the two.
fn pair(m: &Machine) -> Option<(&AxisLimits, &AxisLimits)> {
    let find = |n: &str| m.axes.iter().find(|a| a.rotary && a.name.trim().eq_ignore_ascii_case(n));
    Some((find("A")?, find("B")?))
}

/// The rotary of the A/B pair that does not state what it turns, when the
/// other one does. The post still writes a pose of one letter there, so the
/// table can turn and nothing here says which way the steel stands. A pair
/// that states nothing is a job saved before #804 (#9702).
fn half_stated(m: &Machine) -> Option<&AxisLimits> {
    let (a, b) = pair(m)?;
    match (a.turns_part, b.turns_part) {
        (None, Some(_)) => Some(a),
        (Some(_), None) => Some(b),
        _ => None,
    }
}

/// The head letter and the table rotary of a mixed A/B pair.
fn table_and_head(m: &Machine) -> Option<(HeadTilt, &AxisLimits)> {
    let (a, b) = pair(m)?;
    match (a.turns_part, b.turns_part) {
        (Some(false), Some(true)) => Some((HeadTilt::A, b)),
        (Some(true), Some(false)) => Some((HeadTilt::B, a)),
        _ => None,
    }
}

/// True when the line of rotary `a` stands on the positive world axis `k` (0 is X, 1 is Y).
fn along(a: &AxisLimits, k: usize) -> bool {
    matches!(index_swing::rotary_line(a), RotaryLine::Horizontal(u) if u[k] >= 1.0 - 1e-9)
}

fn read(m: &Machine, tilt: HeadTilt, table: &AxisLimits, path: &Toolpath, pivot: Point3) -> Result<Option<Vec<MachinePath>>, String> {
    if !leans(path) {
        return Ok(None); // the letters stay at zero
    }
    let poses = posted_poses(m, tilt, path)?;
    if poses.iter().all(|p| p.table == 0.0) {
        return Ok(None);
    }
    exact_lines(m, tilt, table)?;
    if index_swing::off_origin(table) {
        return Err("the stated pivot or offset of its table rotary moves the line off the WCS origin".to_owned());
    }
    let mut runs = vec![machine_path(path, &poses, tilt, pivot)?];
    if way_unknown(table) {
        for way in other_ways(&poses) {
            runs.push(machine_path(path, &way, tilt, pivot).map_err(|why| {
                format!("{why} on {}", other_way(table))
            })?);
        }
    }
    Ok(Some(runs))
}

/// `has_pair` takes a line that stands a little off X or Y; the readings of this module turn about the exact one.
fn exact_lines(m: &Machine, tilt: HeadTilt, table: &AxisLimits) -> Result<(), String> {
    let (table_on, head_on) = match tilt {
        HeadTilt::A => (1, 0),
        HeadTilt::B => (0, 1),
    };
    if !along(table, table_on) {
        return Err("the line of its table rotary is not along +X or +Y".to_owned());
    }
    if !pair(m).is_some_and(|(a, b)| along(if tilt == HeadTilt::A { a } else { b }, head_on)) {
        return Err("the line of its head rotary is not along +X or +Y".to_owned());
    }
    Ok(())
}

/// The angles of the table and the head that the post writes at the end of each move.
fn posted_poses(m: &Machine, tilt: HeadTilt, path: &Toolpath) -> Result<Vec<TablePose>, String> {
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
    Ok(poses)
}

/// A control that wraps an axis can show it one step short of a whole turn
/// (0 to 359.999): a travel this near to 360 deg is not a shorter stroke.
const DISPLAY_STEP: f64 = 0.01;

/// #9841: the control can turn `table` to a pose on a way that is not the
/// posted one. A stated `rollover` decides, whatever the travel says. When it
/// is not stated, only a travel shorter than a whole turn keeps the posted
/// way: the two ways together cover the circle, so the other one leaves it.
fn way_unknown(table: &AxisLimits) -> bool {
    table.rollover.unwrap_or_else(|| table.travel.is_none_or(|(lo, hi)| hi - lo >= 360.0 - DISPLAY_STEP - 1e-9))
}

/// The other way round of `table` by name, and the keys that say it is not taken. With
/// `rollover: false` alone, a table with no travel turns without end: its posted angles change.
fn other_way(table: &AxisLimits) -> String {
    let keys = if table.travel.is_some() { "rollover false" } else { "rollover false and the travel" };
    format!("the other way round of table {0}, not the posted one (if the control always turns {0} the posted way, state {keys} for {0} in the machine file)", table.name)
}

/// What a refusal adds for a strike that no posted turn has (#9841).
pub(crate) fn other_way_note(world: &World, op: &Operation) -> Option<String> {
    let m = machine::of_setup(world, op.setup.as_deref()).1?;
    table_and_head(&m).map(|(_, table)| format!(" on {}", other_way(table)))
}

/// Two reports of a fixture struck by one move.
pub(crate) fn same_move(a: &Warning, b: &Warning) -> bool {
    matches!((a, b), (Warning::FixtureHit { at: x, .. }, Warning::FixtureHit { at: y, .. }) if x == y)
}

/// #9778: the steel that stands still against each path that the machine can
/// run, one report for each move of the source path. The steel grows by the
/// pad of that path, as `fixture_struck::op_hits_at` grows it by the smoothing deviation.
/// Each report says if its move is clear on the posted way, the first of `runs`.
pub(crate) fn standing_hits(
    runs: &[MachinePath],
    tool: (&ToolGeom, &HolderStack),
    fixed: &[FixtureBox],
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
    swell: f64,
) -> Vec<(Warning, bool)> {
    let mut out: Vec<(Warning, bool)> = Vec::new();
    for (way, run) in runs.iter().enumerate() {
        let source = |at: usize| run.source.get(at).copied();
        for w in hits_on((&run.path, run.pad), source, tool, fixed, (spindle, meshes, swell)) {
            if !out.iter().rev().any(|(h, _)| same_move(h, &w)) {
                out.push((w, way > 0));
            }
        }
    }
    out
}

/// The hits of `steel`, grown by `pad`, on a path in pieces. `source` gives the move
/// that a piece is from, and None for a piece that is no motion.
fn hits_on(
    (path, pad): (&Toolpath, f64),
    source: impl Fn(usize) -> Option<usize>,
    tool: (&ToolGeom, &HolderStack),
    steel: &[FixtureBox],
    (spindle, meshes, swell): (Option<(f64, f64)>, &[MeshedFixture], f64),
) -> Vec<Warning> {
    let steel: Vec<_> = steel.iter().map(|b| grown(b, pad)).collect();
    let meshes: Vec<_> = meshes.iter().map(|m| MeshedFixture::new(m.name.clone(), grown(&m.aabb, pad), m.triangles().into())).collect();
    let wh = crate::verify::Workholding { a_turn_short: false, turning: &steel, fixed: &[], axis: None, chain: None };
    padded_hits(path, tool, &wh, spindle, &meshes, (operation::GOUGE_TOL, swell + pad))
        .into_iter()
        .filter_map(|w| match w {
            Warning::FixtureHit { at, fixture_part } => source(at).map(|at| Warning::FixtureHit { at, fixture_part }),
            _ => None,
        })
        .collect()
}

/// #9929: the steel that rides the part, on each way round that the table of the op's
/// machine can take instead of the posted one. #9934: and on the posted one, where the
/// letters that the caller has read do not turn as the table does. One report for each
/// move, and if only another way round has it.
///
/// # Errors
/// By name, when the angles of the table cannot be read. The steel is then not judged
/// on that way, never read as clear.
pub(crate) fn riding_hits(
    world: &World,
    op: &Operation,
    path: &Toolpath,
    tool: (&ToolGeom, &HolderStack),
    riding: &[FixtureBox],
    (spindle, meshes, swell): (Option<(f64, f64)>, &[MeshedFixture], f64),
) -> Result<Vec<(Warning, bool)>, String> {
    if riding.is_empty() || !leans(path) {
        return Ok(Vec::new());
    }
    let Some(m) = machine::of_setup(world, op.setup.as_deref()).1 else { return Ok(Vec::new()) };
    let bands = steel_stack(tool.0, tool.1, spindle);
    let reach = bands.iter().map(|b| b.lo.abs().max(b.hi.abs()).hypot(b.r)).fold(0.0, |a, b| if b > a || b.is_nan() { b } else { a });
    // The smoothing deviation grows a band at its end and at its side.
    let reach = reach + std::f64::consts::SQRT_2 * swell.abs();
    let mut out: Vec<(Warning, bool)> = Vec::new();
    // The posted turn is the first one: its strike is not one of another way only.
    for (turn, other) in riding_turns(&m, path, reach)? {
        for w in hits_on((&turn.path, turn.pad), |at| turn.source(at), tool, riding, (spindle, meshes, swell)) {
            if !out.iter().rev().any(|(h, _)| same_move(h, &w)) {
                out.push((w, other));
            }
        }
    }
    Ok(out)
}

/// The turns of [`riding_hits`] on machine `m`, for a tool that reaches `reach` mm from its
/// tip, each with "not the posted way".
fn riding_turns(m: &Machine, path: &Toolpath, reach: f64) -> Result<Vec<(PartTurn, bool)>, String> {
    let Some((tilt, table)) = table_and_head(m) else { return Ok(Vec::new()) };
    let mut turns = Vec::new();
    // The letters have B outside, as a B table under an A head has it.
    if tilt == HeadTilt::B {
        let read = || -> Result<PartTurn, String> {
            let turn = posted_turns(path, &posted_poses(m, tilt, path)?, tilt, reach)?;
            if !turn.path.moves.is_empty() {
                exact_lines(m, tilt, table)?;
            }
            Ok(turn)
        };
        let turn = read().map_err(|why| format!("a fixture that rides the part is not judged: {why} ({} turns the table on {} and tilts the head)", m.model, table.name))?;
        turns.push((turn, false));
    }
    if !way_unknown(table) {
        return Ok(turns);
    }
    let read = || -> Result<Vec<PartTurn>, String> {
        let posted = posted_poses(m, tilt, path)?;
        let ways = other_ways(&posted);
        if !ways.is_empty() {
            exact_lines(m, tilt, table)?;
        }
        ways.iter().map(|way| part_turns(path, &posted, way, tilt, reach)).collect()
    };
    let others = read().map_err(|why| format!("a fixture that rides the part is not judged: {}: {why} on {}", m.model, other_way(table)))?;
    turns.extend(others.into_iter().map(|turn| (turn, true)));
    Ok(turns)
}

#[cfg(test)]
#[path = "fixture_table_head_tests.rs"]
pub(crate) mod tests;
