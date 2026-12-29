//! #9727: the first rapids of a 3+2 plane on a machine whose head tilts. The
//! clearance height of the plane is measured along the tilted tool. The post
//! writes the same number as the Z of the upright tool, before the head turns:
//! `G00 Z<clearance>`, `G00 X Y`, then one `G00 X Y Z A B` to the tilted start.
//! The other first-traverse laws read the height along the tilted tool, or the
//! rotaries that turn the work. Two reads close the gap:
//!
//! 1. The upright tool comes from an unknown X/Y at that Z, so the Z has to be
//!    over the stock and the fixtures in the world.
//! 2. The rapid that turns the head is swept with the whole tool (flutes, shank,
//!    holder, spindle housing) against the start stock and the fixtures. The tip
//!    goes on a line and the head turns in proportion, as in each posed rapid
//!    (`verify::midpose`).
//!
//! It does not read a machine whose table tilts too, nor a post that turns the
//! rotaries first (`docs/decisions/9727-tilt-head-first-rapid.md`).
//!
//! Provenance: our own reading of the shop rule "never traverse through uncut
//! stock or steel" and of the move order of our own posts; no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::cl::{Move, MoveKind, TiltedFrame, Toolpath};
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::{Point3, Triangle};
use crate::machine::AxisLimits;
use crate::verify::{self, POSTED_ROUNDING, RoundBar, Warning, Workholding};

use super::material::Z_TOL;
use super::tilted_top::facet_bounds;
use super::{OpParams, Operation};

/// How deep the turn can go in the stock and still be a touch, mm: a facing pass
/// starts with the flank on the edge of the stock.
const TOUCH: f64 = 0.05;
/// A hit that is deeper than this is sure, mm. The sweep takes a step of 0.5 mm at
/// the far end of the tool and grows the tool by the half of it (`midpose`).
const SURE: f64 = 0.3;
/// The step of the second read, mm at the far end of the tool, and the most steps.
const FINE_STEP: f64 = 0.05;
const FINE_MAX: usize = 20_000;

/// The metal that stands when the operation starts, in the world.
pub(super) struct Metal<'a> {
    /// The mesh of the stock, or of what an earlier setup left of it.
    pub stock: Option<&'a [Triangle]>,
    pub stock_box: Option<(Point3, Point3)>,
    /// The source of the operation: the part, or the stock itself.
    pub part: &'a [Triangle],
    /// The true round of a stock that is declared as a cylinder (#9400).
    pub round: Option<RoundBar>,
    /// The highest points of the stock that stands round the setup's own (#9164).
    pub standing: &'a [Point3],
    /// The blocks past the first one, one list for each (#9377).
    pub blocks: &'a [Vec<Point3>],
}

/// Whether each rotary that can lean the tool is in the head.
pub(super) fn rides(rotaries: Option<&[AxisLimits]>) -> bool {
    rotaries.is_some_and(|r| super::first_traverse::tilting_all(r, false))
}

/// Whether this law can read the operation on the machine of its setup: the
/// order that the post declares then decides (`first_traverse_posed::post_order`).
pub(super) fn tilts_head(world: &World, setup: Option<&str>, params: &OpParams) -> bool {
    params.tilt().is_some() && crate::machine::of_setup(world, setup).1.is_some_and(|m| rides(Some(&m.axes)))
}

/// Adds the finding of the first rapids of `path` (in the world) to `warns`.
/// `clearance` is the height that the user set: the number that the post writes.
pub(super) fn judge(
    (world, op): (&World, &Operation),
    path: &Toolpath,
    frame: &TiltedFrame,
    clearance: f64,
    metal: &Metal<'_>,
    fixtures: &[FixtureBox],
    warns: &mut Vec<Warning>,
) {
    let Some(start) = path.start().filter(|p| [p.x, p.y, p.z, clearance].iter().all(|v| v.is_finite())) else { return };
    if frame.is_upright() {
        return;
    }
    // The posted number is rounded and can go under a top that it is on (#9272).
    let low = Toolpath::new(vec![rapid(Point3::new(start.x, start.y, clearance - POSTED_ROUNDING), start, None)]);
    if let Some(Warning::FirstTraverseLow { at, top_mm, fixture, tilted, .. }) = verify::first_traverse_low(&low, top_of(metal), fixtures, |p| p.z, Z_TOL) {
        // The turn starts in or beside that metal: it is read when the height is over it.
        warns.push(Warning::FirstTraverseLow { at, height_mm: clearance, top_mm, fixture, tilted });
        return;
    }
    // `traverseZ`: X and Y at the higher of the clearance and the start.
    let height_mm = clearance.max(start.z);
    let over = Point3::new(start.x, start.y, height_mm);
    let turn = Toolpath::new(vec![
        rapid(Point3::new(over.x, over.y, over.z + 1.0), over, Some([0.0, 0.0, 1.0])),
        rapid(over, start, Some(frame.axis)),
    ]);
    let Some(tool) = Assembly::of(world, op) else { return };
    let setup = op.setup.as_deref();
    // A fixture is read as the fixture law reads it, with the way that the control
    // can leave the path.
    let known = crate::model_fidelity::stock_fidelity_known(world, setup);
    if metal_solids(metal, known).iter().any(|m| tool.cuts(&turn, &[m.aabb], std::slice::from_ref(m))) || tool.cuts(&turn, &metal_boxes(metal, known), &[]) {
        warns.push(Warning::HeadTurnHit { at: 0, height_mm, fixture: false });
    }
    let swell = crate::smoothing::deviation_of(world, op);
    if tool.meets(&turn, fixtures, &crate::fixture::meshes_for(world, setup), swell) {
        warns.push(Warning::HeadTurnHit { at: 0, height_mm, fixture: true });
    }
}

fn rapid(from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move { axis, ..Move::new(MoveKind::Rapid, from, to, None) }
}

/// `turn` with its last move cut into steps of [`FINE_STEP`]. Each letter goes on its
/// own straight line, as in the sweep, so the way of the tool is the same.
fn in_small_steps(turn: &Toolpath, reach: f64) -> Toolpath {
    let Some((last, before)) = turn.moves.split_last() else { return turn.clone() };
    let letters = |m: &Move| crate::cl::axis_to_angles(m.axis.unwrap_or([0.0, 0.0, 1.0]));
    let (a, b) = (before.last().map_or([0.0; 3], letters), letters(last));
    let swing: f64 = a.iter().zip(b).map(|(a, b)| (b - a).abs()).sum::<f64>().to_radians();
    let run = last.to - last.from;
    let span = run.x.hypot(run.y).hypot(run.z) + reach * swing;
    let n = if span.is_finite() { ((span / FINE_STEP).ceil() as usize).clamp(1, FINE_MAX) } else { 1 };
    let at = |k: usize, a: f64, b: f64| a + (b - a) * (k as f64 / n as f64);
    let tip = |k| Point3::new(at(k, last.from.x, last.to.x), at(k, last.from.y, last.to.y), at(k, last.from.z, last.to.z));
    let pose = |k| if k == n { last.axis } else { crate::cl::angles_to_axis([at(k, a[0], b[0]), at(k, a[1], b[1]), at(k, a[2], b[2])]) };
    Toolpath::new(before.iter().cloned().chain((0..n).map(|k| rapid(tip(k), tip(k + 1), pose(k + 1)))).collect())
}

/// The highest Z of the metal in the world.
fn top_of(m: &Metal<'_>) -> f64 {
    let meshes = m.stock.unwrap_or(&[]).iter().chain(m.part).flat_map(|t| [t.a, t.b, t.c]);
    let points = m.standing.iter().chain(m.blocks.iter().flatten()).copied();
    meshes.chain(points).chain(m.stock_box.map(|(_, hi)| hi)).map(|p| p.z).chain(m.round.map(|r| r.top())).fold(f64::NEG_INFINITY, f64::max)
}

/// The metal that has a mesh to read. A mesh that is not closed is read as its box
/// (`fixture_mesh`). A stock whose mesh is coarser than promised is in
/// [`metal_boxes`] too.
fn metal_solids(m: &Metal<'_>, known: bool) -> Vec<MeshedFixture> {
    let round = m.round.map(|r| r.solid());
    [m.stock.filter(|_| known), Some(m.part), round.as_deref()]
        .into_iter()
        .flatten()
        .filter_map(|facets| {
            let (min, max) = facet_bounds(facets)?;
            Some(MeshedFixture::new(String::from("stock"), FixtureBox { min, max }, facets.to_vec().into()))
        })
        .collect()
}

/// The metal that has no mesh to read, each as the box round it.
fn metal_boxes(m: &Metal<'_>, known: bool) -> Vec<FixtureBox> {
    let round = |points: &[Point3]| {
        let mut points = points.iter();
        let first = *points.next()?;
        Some(points.fold(FixtureBox { min: first, max: first }, |b, p| FixtureBox {
            min: Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
            max: Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
        }))
    };
    let stock = m.stock_box.filter(|_| !known || m.stock.is_none_or(<[_]>::is_empty) && m.part.is_empty());
    let stock = stock.map(|(min, max)| FixtureBox { min, max });
    stock.into_iter().chain(round(m.standing)).chain(m.blocks.iter().filter_map(|b| round(b))).collect()
}

/// The tool of an operation as the fixture laws of the post read it
/// (`fixture_struck::op_hits_at`).
struct Assembly {
    geom: crate::tools::ToolGeom,
    stack: camcraft_tools::holder_profile::HolderStack,
    spindle: Option<(f64, f64)>,
}

impl Assembly {
    /// `None` for a tool that is gone or whose body does not fit it: the post
    /// refuses each of them by name.
    fn of(world: &World, op: &Operation) -> Option<Self> {
        let entity = crate::model::find_by_name(world, &op.tool)?;
        let tool = crate::model::tool_of(world, &entity)?;
        let stored = tool.geom();
        let neck = crate::tool_cutter::neck_of(world, &entity, &tool);
        let (tool, body) = crate::tool_body::judged(world, &entity, tool).ok()?;
        let tool = super::planned_tool(tool, &op.params);
        let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
        Some(Self {
            geom: crate::undercut::fixture_geom(&tool),
            stack: crate::tool_body::stack(&tool.geom(), body.as_ref()).with_neck(neck),
            spindle: crate::fixture_struck::housing_of(crate::machine::of_setup(world, op.setup.as_deref()).1.as_ref()),
        })
    }

    /// Whether the turn goes deeper than a [`TOUCH`] in the stock. A hit that can come
    /// from the step of the sweep alone is read again in small steps.
    fn cuts(&self, turn: &Toolpath, boxes: &[FixtureBox], meshes: &[MeshedFixture]) -> bool {
        self.meets(turn, boxes, meshes, -TOUCH)
            && (self.meets(turn, boxes, meshes, -SURE) || self.meets(&in_small_steps(turn, self.reach()), boxes, meshes, -TOUCH))
    }

    /// The far end of the tool over its tip, mm.
    fn reach(&self) -> f64 {
        verify::steel_stack(&self.geom, &self.stack, self.spindle).iter().map(|b| b.hi).fold(0.0, f64::max)
    }

    /// Whether the tool meets one of `boxes` on `path`. A box that has its closed
    /// mesh in `meshes` is read as that mesh. Each is grown by `swell`, or made
    /// smaller where it is negative.
    fn meets(&self, path: &Toolpath, boxes: &[FixtureBox], meshes: &[MeshedFixture], swell: f64) -> bool {
        let steel = Workholding { turning: boxes, fixed: &[], axis: None, a_turn_short: false, chain: None };
        !boxes.is_empty() && !crate::fixture_struck::swollen_hits(path, (&self.geom, &self.stack), &steel, self.spindle, meshes, swell).is_empty()
    }
}
