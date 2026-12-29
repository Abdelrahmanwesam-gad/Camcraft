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
//!    holder, spindle housing) against the start stock and the fixtures. A control
//!    can move all axes in proportion, or each axis at its own rapid rate, so the
//!    two ways are read ([`ways`]).
//!
//! A finding of the second read names a clearance height at which both are clear.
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
/// The most that the search for a clear height goes up, mm.
const MOST_RAISE: u32 = 1024;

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
    let Some(tool) = Assembly::of(world, op) else { return };
    let setup = op.setup.as_deref();
    let known = crate::model_fidelity::stock_fidelity_known(world, setup);
    let machine = crate::machine::of_setup(world, setup).1;
    let first = First {
        start,
        axis: frame.axis,
        clearance,
        axes: machine.as_ref().map_or(&[], |m| &m.axes),
        reach: machine.as_ref().and_then(|m| m.axis(2)).and_then(AxisLimits::program_travel).map_or(f64::INFINITY, |(lo, hi)| lo.max(hi)),
        top: top_of(metal),
        solids: metal_solids(metal, known),
        boxes: metal_boxes(metal, known),
        fixtures,
        meshes: crate::fixture::meshes_for(world, setup),
        // A fixture is read as the fixture law reads it, with the way that the
        // control can leave the path.
        swell: crate::smoothing::deviation_of(world, op),
        tool,
    };
    warns.extend(first.crossing(clearance));
    let (stock, fixture) = first.turn_hits(clearance);
    if !stock && !fixture {
        return;
    }
    let (height_mm, clear_mm) = (clearance.max(start.z), first.clear_height());
    let found = [(stock, false), (fixture, true)].into_iter().filter(|(hit, _)| *hit);
    warns.extend(found.map(|(_, fixture)| Warning::HeadTurnHit { at: 0, height_mm, fixture, clear_mm }));
}

/// The first rapids of one operation and the metal round them.
struct First<'a> {
    /// The start at the clearance that the user set, and the tilted tool there.
    start: Point3,
    axis: [f64; 3],
    clearance: f64,
    axes: &'a [AxisLimits],
    /// The highest Z that the machine can reach, where it states one.
    reach: f64,
    top: f64,
    solids: Vec<MeshedFixture>,
    boxes: Vec<FixtureBox>,
    fixtures: &'a [FixtureBox],
    meshes: Vec<MeshedFixture>,
    swell: f64,
    tool: Assembly,
}

impl First<'_> {
    /// The finding of the upright tool that crosses at the clearance height `z`.
    fn crossing(&self, z: f64) -> Option<Warning> {
        // The posted number is rounded and can go under a top that it is on (#9272).
        let low = Toolpath::new(vec![rapid(Point3::new(self.start.x, self.start.y, z - POSTED_ROUNDING), self.start, None)]);
        match verify::first_traverse_low(&low, self.top, self.fixtures, |p| p.z, Z_TOL)? {
            Warning::FirstTraverseLow { at, top_mm, fixture, tilted, .. } => Some(Warning::FirstTraverseLow { at, height_mm: z, top_mm, fixture, tilted }),
            _ => None,
        }
    }

    /// Whether the turn from the clearance height `z` hits the stock, and a fixture.
    /// The start goes along the tilted tool with the height.
    fn turn_hits(&self, z: f64) -> (bool, bool) {
        let up = z - self.clearance;
        let start = Point3::new(self.start.x + up * self.axis[0], self.start.y + up * self.axis[1], self.start.z + up * self.axis[2]);
        // `traverseZ`: X and Y at the higher of the clearance and the start.
        let over = Point3::new(start.x, start.y, z.max(start.z));
        let mut hits = (false, false);
        for turn in ways(over, start, self.axis, self.axes) {
            hits.0 = hits.0 || self.solids.iter().any(|m| self.tool.cuts(&turn, &[m.aabb], std::slice::from_ref(m))) || self.tool.cuts(&turn, &self.boxes, &[]);
            hits.1 = hits.1 || self.tool.meets(&turn, self.fixtures, &self.meshes, self.swell);
        }
        hits
    }

    /// A clearance height, in whole mm, at which the two reads are clear. It is read
    /// itself and not worked out; `None` where the search finds none that the machine
    /// can reach.
    fn clear_height(&self) -> Option<f64> {
        let base = self.clearance.floor();
        let clear = |up: u32| {
            let z = base + f64::from(up);
            self.crossing(z).is_none() && self.turn_hits(z) == (false, false)
        };
        let most = (self.reach - base).floor().clamp(0.0, f64::from(MOST_RAISE)) as u32;
        let (mut held, mut free) = (0, 1.min(most));
        while free == held || !clear(free) {
            if free == most {
                return None;
            }
            (held, free) = (free, (free * 2).min(most));
        }
        while free - held > 1 {
            let mid = held + (free - held) / 2;
            if clear(mid) {
                free = mid;
            } else {
                held = mid;
            }
        }
        Some(base + f64::from(free))
    }
}

/// The ways from the upright tool at `over` to the tilted start, each with a move
/// before it that holds the tool upright. X and Y stand still. The control moves Z,
/// A and B in proportion, or each at its own rapid rate, and then the first one that
/// is there waits. Where the machine does not state each rate, the two ends are
/// read: Z before the head, and the head before Z.
fn ways(over: Point3, start: Point3, axis: [f64; 3], axes: &[AxisLimits]) -> Vec<Toolpath> {
    const DONE: [f64; 3] = [1.0; 3];
    let letters = crate::cl::axis_to_angles(axis);
    let way = |stops: &[[f64; 3]]| {
        let mut moves = vec![rapid(Point3::new(over.x, over.y, over.z + 1.0), over, Some([0.0, 0.0, 1.0]))];
        let mut from = over;
        for s in stops {
            let to = Point3::new(over.x, over.y, over.z + (start.z - over.z) * s[0]);
            let pose = if *s == DONE { Some(axis) } else { crate::cl::angles_to_axis([letters[0] * s[1], letters[1] * s[2], letters[2]]) };
            moves.push(rapid(from, to, pose));
            from = to;
        }
        Toolpath::new(moves)
    };
    let rate = |rotary: bool, k: usize| {
        let along = |a: &&AxisLimits| a.rotary == rotary && a.axis.map_or(!rotary && a.name.eq_ignore_ascii_case("Z"), |v| v[k].abs() > 0.9);
        axes.iter().find(along).and_then(|a| a.rapid).filter(|r| r.is_finite() && *r > 0.0)
    };
    // The time of each axis; an axis that stands still needs no rate.
    let time = |travel: f64, rate: Option<f64>| if travel.abs() < 1e-9 { Some(0.0) } else { rate.map(|r| travel.abs() / r) };
    let times = [time(start.z - over.z, rate(false, 2)), time(letters[0], rate(true, 0)), time(letters[1], rate(true, 1))];
    let mut out = vec![way(&[DONE])];
    if let [Some(z), Some(a), Some(b)] = times {
        let mut ends = [z, a, b];
        ends.sort_by(f64::total_cmp);
        let stops: Vec<[f64; 3]> = ends.iter().filter(|t| **t > 0.0).map(|t| [z, a, b].map(|own| if own <= *t { 1.0 } else { t / own })).collect();
        out.push(way(&stops));
    } else {
        out.extend([way(&[[1.0, 0.0, 0.0], DONE]), way(&[[0.0, 1.0, 1.0], DONE])]);
    }
    out
}

fn rapid(from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move { axis, ..Move::new(MoveKind::Rapid, from, to, None) }
}

/// `turn` with each move after the first cut into steps of [`FINE_STEP`]. Each letter
/// goes on its own straight line, as in the sweep, so the way of the tool is the same.
fn in_small_steps(turn: &Toolpath, reach: f64) -> Toolpath {
    let letters = |m: &Move| crate::cl::axis_to_angles(m.axis.unwrap_or([0.0, 0.0, 1.0]));
    let mut moves: Vec<Move> = turn.moves.first().cloned().into_iter().collect();
    for pair in turn.moves.windows(2) {
        let [before, m] = pair else { continue };
        let (a, b) = (letters(before), letters(m));
        let swing: f64 = a.iter().zip(b).map(|(a, b)| (b - a).abs()).sum::<f64>().to_radians();
        let run = m.to - m.from;
        let span = run.x.hypot(run.y).hypot(run.z) + reach * swing;
        let n = if span.is_finite() { ((span / FINE_STEP).ceil() as usize).clamp(1, FINE_MAX) } else { 1 };
        let at = |k: usize, a: f64, b: f64| a + (b - a) * (k as f64 / n as f64);
        let tip = |k| Point3::new(at(k, m.from.x, m.to.x), at(k, m.from.y, m.to.y), at(k, m.from.z, m.to.z));
        let pose = |k| if k == n { m.axis } else { crate::cl::angles_to_axis([at(k, a[0], b[0]), at(k, a[1], b[1]), at(k, a[2], b[2])]) };
        moves.extend((0..n).map(|k| rapid(tip(k), tip(k + 1), pose(k + 1))));
    }
    Toolpath::new(moves)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(name: &str, axis: [f64; 3], rapid: Option<f64>) -> AxisLimits {
        AxisLimits { name: name.into(), rotary: name != "Z", axis: Some(axis), rapid, ..AxisLimits::default() }
    }

    /// The end of each move of a way: the height, and the A and B of the head.
    fn stops(way: &Toolpath) -> Vec<[f64; 3]> {
        way.moves[1..]
            .iter()
            .map(|m| {
                let l = crate::cl::axis_to_angles(m.axis.unwrap());
                [m.to.z, l[0], l[1]].map(|v| (v * 1e6).round() / 1e6)
            })
            .collect()
    }

    /// Z goes 20 mm down, A turns 30 degrees and B 60.
    fn ways_at(z: Option<f64>, a: Option<f64>, b: Option<f64>) -> Vec<Vec<[f64; 3]>> {
        let axes = [axis("Z", [0.0, 0.0, 1.0], z), axis("A", [1.0, 0.0, 0.0], a), axis("B", [0.0, 1.0, 0.0], b)];
        let pose = crate::cl::angles_to_axis([30.0, 60.0, 0.0]).unwrap();
        ways(Point3::new(0.0, 0.0, 50.0), Point3::new(0.0, 0.0, 30.0), pose, &axes).iter().map(stops).collect()
    }

    #[test]
    fn each_axis_at_its_own_rate_stops_when_it_is_there() {
        // Z needs 1 s, A 2 s and B 4 s.
        let read = ways_at(Some(20.0), Some(15.0), Some(15.0));
        assert_eq!(read, [vec![[30.0, 30.0, 60.0]], vec![[30.0, 15.0, 15.0], [30.0, 30.0, 30.0], [30.0, 30.0, 60.0]]]);
    }

    #[test]
    fn a_rate_that_is_not_stated_reads_the_two_ends() {
        let ends = [vec![[30.0, 30.0, 60.0]], vec![[30.0, 0.0, 0.0], [30.0, 30.0, 60.0]], vec![[50.0, 30.0, 60.0], [30.0, 30.0, 60.0]]];
        for (z, a, b) in [(None, Some(15.0), Some(15.0)), (Some(20.0), None, Some(15.0)), (Some(20.0), Some(15.0), Some(0.0)), (Some(f64::NAN), Some(1.0), Some(1.0))] {
            assert_eq!(ways_at(z, a, b), ends);
        }
    }

    #[test]
    fn small_steps_end_where_the_way_ends() {
        let pose = crate::cl::angles_to_axis([90.0, 0.0, 0.0]).unwrap();
        for way in ways(Point3::new(0.0, 0.0, 43.0), Point3::new(0.0, 0.0, 20.0), pose, &[]) {
            let fine = in_small_steps(&way, 100.0);
            let (last, end) = (fine.moves.last().unwrap(), way.moves.last().unwrap());
            assert_eq!((last.to, last.axis), (end.to, end.axis));
            assert!(fine.moves.len() > 3000, "{}", fine.moves.len());
            assert!(fine.moves.windows(2).all(|m| m[0].to == m[1].from));
        }
    }
}
