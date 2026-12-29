//! Issue #6125: a tap drill paired with its thread - a Drill operation whose every hole is threaded on the same axis by a Tap or Thread operation of its setup may cut its hole's wall inside the thread's internal minor-diameter band (the maintainer's rule, option A, as corrected); ISO 724 basic minor diameter, ISO 965-1 tolerance TD1 of the 6H class, our own reading of tapping practice, no vendor material consulted.
//!
//! CAD models a tapped hole at the thread's basic minor diameter D1, and
//! the tap drill (Ø6.8 for M8 x 1.25) is wider than that wall. A tapped
//! hole's minor diameter may lie anywhere from D1 to D1 + TD1 (ISO 965-1;
//! 6H for M8 x 1.25: Ø6.647 to Ø6.912), so a drill inside that band cuts
//! the hole the thread needs. A drill larger than the band leaves too
//! little thread: it keeps its full verdict (a gouge) and is named on its
//! path. Without a pair - a hole off every thread's axis, a hole no thread
//! op names, a tilted op - the drill keeps its full verdict too. The
//! thread's tolerance class is not recorded, so the 6H band is used.
//!
//! A Thread operation that declares a wire thread insert (STI,
//! `operation::ThreadInsert`) is cut round a model hole drawn at the
//! INSERT's nominal diameter, not at the thread's minor. Its tap drill may
//! then cut anywhere from that drawn wall up to the same top (D1 + TD1 of
//! the STI thread): the band's floor is the drawn wall, and the drill is
//! judged at its diameter less `D1 + TD1 - nominal`, so a drill at the
//! band's top just meets the drawn wall and one past it still gouges.
//!
//! #9909: the band is for a wall that is drawn at the thread's minor
//! diameter. A hole that the model draws wider (a pilot hole at its real
//! size) has no band: a drill wider than that wall cuts the part. The
//! stock simulation sweeps the drill at its true radius, and the verdict
//! credits the ring past the drawn wall ([`tap_bores`]).

use flecs_ecs::prelude::World;

use camcraft_tools::thread_mill as form;
use camcraft_tools::thread_table::{STD_METRIC, STD_UN, StdName, td1_6h};

use crate::drilling::CycleChoice;
use crate::geo2d::Point2;
use crate::model;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind};
use camcraft_sim::stock_sim::{TapBore, other_wall};

/// How far a drilled hole's axis may stand from a thread's axis and
/// still be the same hole, mm. Recognised holes share one lattice point;
/// this only absorbs float noise in typed coordinates.
pub const PAIR_AXIS_TOL: f64 = 0.01;

/// How far a pitch may stand from a table row's and still be it, mm.
const SAME_PITCH: f64 = 1e-3;
/// How far a hole may stand outside a table row's minor band and still be
/// read as that size, mm on the diameter (a wall rounded to 0.01).
const SAME_MINOR: f64 = 0.01;

/// One internal thread an operation cuts: its axis, nominal (major)
/// diameter and pitch - and, for a declared wire thread insert, the
/// insert's nominal diameter the model draws the hole at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Thread {
    xy: Point2,
    major: f64,
    pitch: f64,
    insert: Option<f64>,
    /// The minor diameter was read from the operation's hole (a thread
    /// mill), and not from the size of a tap.
    from_hole: bool,
}

impl Thread {
    /// ISO 724 basic minor diameter D1.
    fn minor(self) -> f64 {
        self.major - 2.0 * crate::machining2d::THREAD_DEPTH_PER_PITCH * self.pitch
    }

    /// The diameter the model draws the hole's wall at: the insert's
    /// nominal for a declared insert, else D1.
    fn wall(self) -> f64 {
        self.insert.unwrap_or_else(|| self.minor())
    }

    /// The radius the model must draw the wall at for the band to apply
    /// (#9909). A thread mill's minor is the wall that its hole has, so a
    /// hole inside the band of a table size is read as that size: its D1,
    /// and not the wider pilot hole. A size in no table is its own D1.
    fn drawn_radius(self) -> f64 {
        let minor = self.minor();
        let table = || {
            let rows = STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un));
            rows.filter(|r| (r.pitch_mm() - self.pitch).abs() <= SAME_PITCH)
                .filter_map(|r| r.band().ok())
                .find(|(lo, hi)| minor >= lo - SAME_MINOR && minor <= hi + SAME_MINOR)
                .map(|(lo, _)| lo)
        };
        0.5 * match self.insert {
            Some(nominal) => nominal,
            None if self.from_hole => table().unwrap_or(minor),
            None => minor,
        }
    }
}

/// The band a drill of diameter `d` meets on `t`: `Ok(allowance)` when
/// it lies from the drawn wall ([`Thread::wall`]) up to D1 + TD1 (6H) -
/// the diameter allowance it is judged less, so the band's top just meets
/// the drawn wall - `Err(Some(top))` when it is larger than the band,
/// `Err(None)` when ISO 965-1 has no TD1 for the pitch, and `Ok(None)`
/// for a drill under the wall (no grant needed, none given).
fn band(t: Thread, d: f64) -> Result<Option<f64>, Option<f64>> {
    if d < t.wall() - 1e-9 || !d.is_finite() {
        return Ok(None);
    }
    let td1 = td1_6h(t.pitch).filter(|v| v.is_finite()).ok_or(None)?;
    let top = t.minor() + td1;
    // TD1 itself without an insert, so no paired drill's stamp moves.
    let allow = t.insert.map_or(td1, |n| top - n);
    if d <= top + 1e-9 { Ok(Some(allow)) } else { Err(Some(top)) }
}

/// What the threads on a Drill op's axes make of it.
#[derive(Clone, Debug, PartialEq)]
pub enum TapPair {
    /// Every hole is threaded and the drill lies in each band: the drill
    /// is judged at its diameter less `allow` on the diameter (the least
    /// TD1 over its threads), where the model draws the hole at one of
    /// the radii `walls`, one for each thread (#9909).
    Band { allow: f64, walls: Vec<f64> },
    /// A hole is threaded and the drill is larger than its band: the
    /// full verdict stands, and this sentence names why.
    Over(String),
}

/// Whether `params` with `tool` taps (a Tap-kind tool in a tapping cycle).
fn taps(tool: &Tool, params: &OpParams) -> bool {
    tool.kind == ToolKind::Tap
        && matches!(params, OpParams::Drill { cross, cycle: CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap | CycleChoice::Auto, .. } if cross.is_empty())
}

/// The internal threads `params` with `tool` cuts. Empty for anything
/// that is not a tap or an internal thread mill, or whose pitch does not
/// resolve. A Thread op's hole is its modelled minor wall: its nominal is
/// that wall plus twice the thread depth.
fn threads_of(tool: &Tool, params: &OpParams) -> Vec<Thread> {
    if params.tilt().is_some() {
        return Vec::new();
    }
    match params {
        OpParams::Drill { holes, .. } if taps(tool, params) => {
            holes.iter().map(|h| Thread { xy: h.xy, major: tool.diameter, pitch: tool.pitch, insert: None, from_hole: false }).collect()
        }
        OpParams::Thread { holes, pitch, external: false, insert, .. } if form::is_thread_mill(tool.kind) => match form::resolve_pitch(tool, *pitch) {
            // A declared insert the door refuses (`ThreadInsert::refusal`)
            // widens nothing: the thread pairs as if none were declared.
            Ok(p) => {
                let insert = insert
                    .filter(|i| i.refusal(p, tool.thread_form, false, holes).is_none())
                    .map(|i| i.nominal_diameter);
                holes
                    .iter()
                    .map(|h| Thread { xy: h.xy, major: 2.0 * (h.radius + crate::machining2d::THREAD_DEPTH_PER_PITCH * p), pitch: p, insert, from_hole: true })
                    .collect()
            }
            Err(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// What the unsuppressed Tap and Thread operations of its setup make of a
/// plain Drill operation (`op_name`, mounting `tool_name`, with `params`,
/// in `setup`), or `None` - the full verdict, nothing said.
/// [`TapPair::Over`] when a hole stands within [`PAIR_AXIS_TOL`] of a
/// thread whose 6H band (D1 .. D1 + TD1) the drill is larger than; else
/// [`TapPair::Band`] when EVERY hole is so threaded and the drill lies
/// inside each band (D1 <= d <= D1 + TD1); else `None`.
#[must_use]
pub fn pair_of(world: &World, op_name: &str, tool_name: &str, params: &OpParams, setup: Option<&str>) -> Option<TapPair> {
    let OpParams::Drill { holes, cross, .. } = params else { return None };
    if holes.is_empty() || !cross.is_empty() || params.tilt().is_some() {
        return None;
    }
    let tool = model::find_by_name(world, tool_name).and_then(|t| model::tool_of(world, &t))?;
    if taps(&tool, params) || form::is_thread_mill(tool.kind) {
        return None;
    }
    let d = tool.diameter;
    let here = crate::setup::effective(world, setup);
    let threads: Vec<Thread> = crate::setup::operation_order(world)
        .into_iter()
        .filter(|(name, _)| name != op_name)
        .filter_map(|(_, e)| model::operation_of(world, &e))
        // A suppressed thread is not posted: it cuts no thread, so it
        // pairs nothing (and its suppression moves the drill's stamp).
        .filter(|op| !op.suppressed && crate::setup::effective(world, op.setup.as_deref()) == here)
        .flat_map(|op| match model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) {
            Some(t) => threads_of(&t, &op.params),
            None => Vec::new(),
        })
        .collect();
    let mut allow: Option<f64> = Some(f64::INFINITY);
    let mut walls: Vec<f64> = Vec::new();
    for h in holes {
        let on_axis: Vec<&Thread> = threads.iter().filter(|t| (t.xy.x - h.xy.x).hypot(t.xy.y - h.xy.y) <= PAIR_AXIS_TOL).collect();
        if on_axis.is_empty() {
            allow = None;
            continue;
        }
        for t in on_axis {
            // Under the drawn wall (the thread's minor diameter, or a
            // declared insert's nominal) the drill needs no grant and
            // gets none: its full verdict stands (a drill of another size
            // on the axis, or a pilot).
            match band(*t, d) {
                Ok(None) => allow = None,
                Ok(Some(v)) => {
                    allow = allow.map(|a| a.min(v));
                    let wall = t.drawn_radius();
                    if !walls.contains(&wall) {
                        walls.push(wall);
                    }
                }
                Err(top) => {
                    let name = match t.insert {
                        Some(n) => format!("the STI hole of a {} x {} insert", (n * 100.0).round() / 100.0, t.pitch),
                        None => format!("M{} x {}", (t.major * 100.0).round() / 100.0, t.pitch),
                    };
                    let band = top.map_or_else(|| "none in ISO 965-1 for this pitch".to_owned(), |top| format!("Ø{:.3} to Ø{top:.3}", t.wall()));
                    return Some(TapPair::Over(format!(
                        "the {d:.3} mm drill at ({:.3}, {:.3}) is larger than the tap drill band of {name} \
                         ({band}, ISO 965-1 6H): it leaves too little thread, and is judged at its full diameter",
                        h.xy.x + 0.0,
                        h.xy.y + 0.0,
                    )));
                }
            }
        }
    }
    allow.filter(|a| a.is_finite() && *a > 0.0 && *a < d).map(|allow| TapPair::Band { allow, walls })
}

/// #9909: the bores the program verdict credits for a paired tap drill
/// `op` of radius `drill` and point slope `cot`: one for each hole and each
/// radius its thread's wall may be drawn at, down to the lowest tip that
/// `moves` reach on that axis. Empty for every other operation.
#[must_use]
pub(crate) fn tap_bores(world: &World, op_name: &str, op: &crate::schema::Operation, drill: f64, cot: f64, moves: &[crate::cl::Move]) -> Vec<TapBore> {
    let (Some(TapPair::Band { allow, walls }), OpParams::Drill { holes, .. }) =
        (pair_of(world, op_name, &op.tool, &op.params, op.setup.as_deref()), &op.params)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for h in holes {
        let tip = moves
            .iter()
            .filter(|m| (m.to.x - h.xy.x).hypot(m.to.y - h.xy.y) <= PAIR_AXIS_TOL)
            .map(|m| m.to.z)
            .fold(f64::INFINITY, f64::min);
        out.extend(walls.iter().map(|&wall| TapBore { x: h.xy.x, y: h.xy.y, wall, drill, reach: drill - 0.5 * allow, cot, tip }));
    }
    out
}

/// The diameter allowance a pair grants, or `None` (full verdict).
#[must_use]
pub fn allowance(pair: Option<&TapPair>) -> Option<f64> {
    match pair {
        Some(TapPair::Band { allow, .. }) => Some(*allow),
        _ => None,
    }
}

/// `path` with the sentence of a [`TapPair::Over`] pair among its notes.
#[must_use]
pub(super) fn noted(mut path: crate::cl::Toolpath, pair: Option<&TapPair>) -> crate::cl::Toolpath {
    if let Some(TapPair::Over(why)) = pair
        && !path.notes.contains(why)
    {
        path.notes.push(why.clone());
    }
    path
}

/// #6125: the pair as an input of a Drill operation's stamp: `P` and the
/// allowance, or `O` and the sentence; nothing for a drill with no
/// thread on its axes, so its stamp does not move. Creating, editing,
/// suppressing or deleting the paired operation reads the drill Stale.
pub(super) fn stamp_into(h: &mut impl std::hash::Hasher, world: &World, op_name: &str, tool_name: &str, params: &OpParams, setup: Option<&str>) {
    match pair_of(world, op_name, tool_name, params, setup) {
        Some(TapPair::Band { allow, .. }) => {
            h.write_u8(b'P');
            h.write_u64(allow.to_bits());
        }
        Some(TapPair::Over(why)) => {
            h.write_u8(b'O');
            h.write(why.as_bytes());
        }
        None => {}
    }
}

/// The allowance and `path` [`super::tap_core::acquit`] re-reads a paired
/// drill (`tool`, `params`) with, or `None` (full verdict). #9909: none
/// where one of `parts`, in the frame of `path`, draws a hole of the
/// operation wider than its thread's minor and narrower than the drill.
#[must_use]
pub(super) fn on_path<'a>(
    pair: Option<&TapPair>,
    path: &'a crate::cl::Toolpath,
    (tool, params): (&Tool, &OpParams),
    parts: &[&[crate::geometry::Triangle]],
) -> Option<(f64, &'a crate::cl::Toolpath)> {
    let (Some(TapPair::Band { allow, walls }), OpParams::Drill { holes, .. }) = (pair, params) else { return None };
    let tip = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    let r = 0.5 * tool.diameter - crate::stock_sim::DEV_TOL;
    let wider = holes.iter().any(|h| parts.iter().any(|f| other_wall(f, [h.xy.x, h.xy.y], walls, r, tip)));
    (!wider).then_some((*allow, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic M3 x 0.5 STI thread: declared minor r 1.5648.
    fn sti(insert: Option<f64>) -> Thread {
        Thread { xy: Point2::new(0.0, 0.0), major: 2.0 * (1.5648 + crate::machining2d::THREAD_DEPTH_PER_PITCH * 0.5), pitch: 0.5, insert, from_hole: true }
    }

    #[test]
    fn a_tap_drill_for_an_insert_is_judged_from_the_drawn_wall() {
        // Without the insert: the 6H TD1 (0.14 at 0.5 pitch), so a Ø3.15
        // drill is judged at Ø3.01 - still past a Ø3.0 drawn wall.
        let plain = band(sti(None), 3.15).expect("in the band").expect("granted");
        assert!((plain - 0.14).abs() < 1e-12, "{plain}");
        // With it: judged at Ø3.15 less (D1 + TD1 - 3.0), inside the wall.
        let ins = band(sti(Some(3.0)), 3.15).expect("in the band").expect("granted");
        let top = 2.0 * 1.5648 + 0.14;
        assert!((ins - (top - 3.0)).abs() < 1e-9 && 3.15 - ins < 3.0, "{ins}");
        // A drill under the drawn wall gets nothing; one past the top none.
        assert_eq!(band(sti(Some(3.0)), 2.9), Ok(None));
        assert!(band(sti(Some(3.0)), top + 0.01).is_err());
        // Between the nominal and D1 is the insert's band, not the plain one's.
        assert_eq!(band(sti(None), 3.05), Ok(None));
        assert!(matches!(band(sti(Some(3.0)), 3.05), Ok(Some(_))));
    }

    #[test]
    fn a_thread_mills_hole_in_a_table_band_is_drawn_at_that_sizes_d1() {
        let mill = |d: f64, pitch: f64| {
            Thread { xy: Point2::new(0.0, 0.0), major: d + 2.0 * crate::machining2d::THREAD_DEPTH_PER_PITCH * pitch, pitch, insert: None, from_hole: true }
        };
        let d1 = 0.5 * (8.0 - 1.0825 * 1.25);
        // M8 x 1.25: the hole at D1, at a Ø6.8 pilot and at Ø6.65.
        for d in [6.647, 6.8, 6.65] {
            assert!((mill(d, 1.25).drawn_radius() - d1).abs() < 1e-3, "{d}: {}", mill(d, 1.25).drawn_radius());
        }
        // No table size: the hole is its own minor. A tap states its size.
        assert!((mill(7.5, 1.25).drawn_radius() - 3.75).abs() < 1e-9);
        let tap = Thread { from_hole: false, ..mill(6.8, 1.25) };
        assert!((tap.drawn_radius() - 3.4).abs() < 1e-9);
    }
}
