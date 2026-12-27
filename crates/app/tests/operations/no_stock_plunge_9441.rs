//! #9441: a 2D Pocket with no declared stock - a tool that is not
//! centre-cutting feeds straight down into part metal above Top of
//! Part, and the job posted with no warning. The thin-stock plunge law
//! (d4) now reads the part's own facets when the setup declares no
//! stock and the model is the source, so a feed plunge that reaches the
//! law over part metal is refused by name and the post is held.
//!
//! What these pins hold on THIS tree: the planner does not make the
//! straight feed for the issue's world - with no declared stock the
//! footprint is none, `over_stock` reads true, and plan_core substitutes
//! the axial entry descent (a helix or a ramp), so no raw feed reaches
//! the law and the job posts clean. The (d4) reading is the backstop for
//! the paths that do emit a raw axial feed (the second dive at depth,
//! and any tree whose planner lets the entry descent through, such as
//! #9244's head where levels.rs reads the stock differently); the sim
//! reach-law pin `a_feed_plunge_over_a_hole_reads_air_and_over_metal_
//! convicts` holds that conviction directly with hand-built moves. The
//! upright pin below holds the feed out of the metal band; the tilted
//! pin holds the same for the B90 plane; the declared-stock twin keeps
//! posting.
//!
//! The fixture is the issue's job: Offset rings at optimal load 0.3,
//! stepover 1.8, stepdown 3, entry Plunge, Blend off, Top of Part 1 mm
//! under the part top, over EM-0600-4FL marked not centre-cutting (the
//! issue's tool) and the same tool as the catalog ships it. The no-stock
//! pins run the job over a solid block 30 x 22 x 15 (here Z 0..15): the
//! (d4) reading and the planner substitution do not depend on the
//! fixture, and a solid block is the simplest world that shows the
//! no-stock plunge. The declared-stock twin runs the issue's exact
//! part - a block 30 x 22 x 15 with a 7 x 8 through-hole - under the
//! issue's declared stock, a 30 x 22 x 15 block of the same outline.
//! There the pocket region is the stock minus the part section: the
//! 7 x 8 hole column, which the 6 mm tool fits, and the issue measured
//! that job posts. A solid part cannot carry the issue's same-outline
//! stock (the whole-model validator refuses: the part fills the whole
//! stock outline), and a larger stock leaves a frame whose uncut sliver
//! the thin-stock law convicts - that job must not post.
//!
//! Provenance: the issue's own fixture (block 30 x 22 with a 7 x 8
//! through-hole, metal above Top of Part, Offset rings, Plunge entry);
//! our own tests.
//!
//! Gate map: covers app::operation (generate's upright and tilted
//! thin-stock wiring), sim::verify (thin_stock law (d4)).

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::geometry::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// The issue's tool, marked not centre-cutting.
const NC: &str = "P9441-NC";
/// The issue's tool as the catalog ships it: centre-cutting.
const CC: &str = "P9441-CC";

/// The issue's part: a block 30 x 22 x 15 (Z 0..15) with a 7 x 8
/// rectangular through-hole (x in [-3.5, 3.5], y in [-4, 4]). Built as
/// a closed tube: the caps are triangulated from a `Region` (the outer
/// loop and the hole loop; `Region::new` reads the nested loop as a
/// hole and `Region::triangles` keeps it void), and every loop gets its
/// walls. The winding follows the extrude in
/// `crates/app/src/accessory/nest.rs`: a normalized region keeps its
/// material on the left of every loop, so each wall faces away from the
/// material and the solid is closed and outward-facing.
fn holed_block() -> Mesh {
    let outer = Loop::new(vec![
        Point2::new(-15.0, -11.0),
        Point2::new(15.0, -11.0),
        Point2::new(15.0, 11.0),
        Point2::new(-15.0, 11.0),
    ])
    .expect("outer loop");
    let hole = Loop::new(vec![
        Point2::new(-3.5, -4.0),
        Point2::new(3.5, -4.0),
        Point2::new(3.5, 4.0),
        Point2::new(-3.5, 4.0),
    ])
    .expect("hole loop");
    let region = Region::new(vec![outer, hole]).expect("region");
    let caps = region.triangles().expect("cap triangulation");
    let at = |p: Point2, z: f64| Point3::new(p.x, p.y, z);
    let (z0, z1) = (0.0, 15.0);
    let mut tris: Vec<Triangle> = Vec::new();
    for [a, b, c] in caps {
        let ccw = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) >= 0.0;
        let (b, c) = if ccw { (b, c) } else { (c, b) };
        tris.push(Triangle::new(at(a, z1), at(b, z1), at(c, z1)));
        tris.push(Triangle::new(at(a, z0), at(c, z0), at(b, z0)));
    }
    for l in region.loops() {
        let pts = l.points();
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            tris.push(Triangle::new(at(a, z0), at(b, z0), at(b, z1)));
            tris.push(Triangle::new(at(a, z0), at(b, z1), at(a, z1)));
        }
    }
    Mesh::from_facets(tris)
}

/// The issue's tool, marked not centre-cutting, and the tool as the
/// catalog ships it (centre-cutting).
fn add_tools(h: &mut History, world: &World) {
    let em = |centre_cutting: bool| {
        let t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        Tool { center_cutting: centre_cutting, ..t }
    };
    h.execute(world, AddTool::new(world, NC, em(false)).expect("non-CC tool"));
    h.execute(world, AddTool::new(world, CC, em(true)).expect("CC tool"));
}

/// The no-stock world: the issue's block, 30 x 22 to Z 15, solid, with
/// no declared stock.
fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -11.0, 0.0), Point3::new(15.0, 11.0, 15.0))));
    add_tools(&mut h, &world);
    (world, h)
}

/// The declared-stock twin's world: the issue's part (block 30 x 22 x 15
/// with a 7 x 8 through-hole) under the issue's declared stock, a
/// 30 x 22 x 15 block of the same outline. The pocket region is the
/// stock minus the part section: the 7 x 8 hole column.
fn world_twin() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", holed_block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 22.0, dz: 15.0 }, Location::default()).expect("stock"));
    add_tools(&mut h, &world);
    (world, h)
}

/// B90, the issue's tilted plane: local Z is world X, so a fixed height
/// is measured along the tool axis from the plane's origin.
fn tilt90() -> Tilt {
    Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] }
}

/// The issue's job: Offset rings at optimal load 0.3, stepover 1.8,
/// stepdown 3, entry Plunge, Blend off, Top of Part at `top_z` and the
/// clearance 2 mm above it. `tilt` parks the job on the B90 plane for
/// the tilted pin; the heights are then plane-local (along the tool
/// axis).
fn pocket(top_z: f64, clearance: f64, tilt: Option<Tilt>) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 1.8,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(5.0),
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.3,
        blend_turns: false,
        tilt,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

fn generate(world: &World, tool: &str, params: OpParams) -> Result<(Toolpath, Vec<Warning>), String> {
    let op = Operation {
        tool: tool.into(),
        src: SrcRef::Entity("part".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    match operation::generate(world, &op, "p9441") {
        Ok((t, w)) => Ok((t, w)),
        Err(e) => Err(e.to_string()),
    }
}

fn centre_cut_plunges(w: &[Warning]) -> Vec<&Warning> {
    w.iter().filter(|w| matches!(w, Warning::CenterCutPlunge { .. })).collect()
}

/// A straight feed of the tool down through the metal band above Top of
/// Part: a Feed or Plunge move, straight (no arc), axial in XY, that
/// starts at or above the part top and ends at or below Top of Part.
/// A substituted helix carries an arc and a ramp travels diagonally, so
/// neither is one of these.
fn straight_feeds_through_band(path: &Toolpath, top_z: f64, part_top: f64) -> Vec<&Move> {
    path.moves.iter().filter(|m| {
        !matches!(m.kind, MoveKind::Rapid)
            && m.arc.is_none()
            && (m.from.x - m.to.x).abs() <= 1e-6
            && (m.from.y - m.to.y).abs() <= 1e-6
            && m.from.z >= part_top
            && m.to.z <= top_z
    }).collect()
}

#[test]
fn a_feed_plunge_into_part_metal_above_top_of_part_is_not_made() {
    let (world, _h) = world();
    // Top of Part 1 mm under the part top: the entry feed would fall
    // from 2 mm above Top of Part straight through the 1 mm of part
    // metal. The issue's requirement (1): that feed is refused by name
    // OR not made. On this tree the planner does not make it, so the
    // pin holds the feed out of the metal band and the job posts.
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, None))
        .unwrap_or_else(|e| panic!("the no-stock job must generate; the refusal is a warning, not an error: {e}"));
    assert!(!path.moves.is_empty(), "the job cuts: {w:?}");
    let straight = straight_feeds_through_band(&path, 14.0, 15.0);
    assert!(
        straight.is_empty(),
        "a straight feed of the tool that is not centre-cutting goes through the part metal above Top of Part (#9441): the feed must be refused by name or not made, found {:?}",
        straight.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>()
    );
    assert!(
        centre_cut_plunges(&w).is_empty(),
        "no straight feed is made, so the (d4) law convicts nothing and the job posts: {w:?}"
    );
}

#[test]
fn a_declared_stock_twin_continues_to_post() {
    let (world, _h) = world_twin();
    // The issue's twin: the same job over the declared stock (30 x 22 x
    // 15, the same outline as the holed part). The pocket region is the
    // 7 x 8 hole column, which the 6 mm tool fits: no straight feed goes
    // through metal, and the job posts (the issue's measurement). The
    // stock path is #7469's law, which #9441 leaves as it was.
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, None))
        .unwrap_or_else(|e| panic!("the declared-stock twin must post: {e}"));
    assert!(!path.moves.is_empty(), "the twin cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "with declared stock no straight feed goes through metal: {w:?}");
}

#[test]
fn a_centre_cutting_tool_with_no_stock_is_not_refused() {
    let (world, _h) = world();
    let (path, w) = generate(&world, CC, pocket(14.0, 16.0, None))
        .unwrap_or_else(|e| panic!("the centre-cutting tool must generate: {e}"));
    assert!(!path.moves.is_empty(), "the job cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "a centre-cutting tool has an edge at its centre and may plunge into the part metal: {w:?}");
}

#[test]
fn top_of_part_at_the_true_top_leaves_the_plunge_clean() {
    let (world, _h) = world();
    // No metal stands above Top of Part: the plunge touches the surface.
    let (path, w) = generate(&world, NC, pocket(15.0, 17.0, None))
        .unwrap_or_else(|e| panic!("the job must generate: {e}"));
    assert!(!path.moves.is_empty(), "the job cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "no metal above Top of Part: the plunge is clean: {w:?}");
}

#[test]
fn a_tilted_plane_with_no_stock_does_not_feed_straight_into_the_part_metal() {
    // The issue's B90 tilted plane: local Z is world X, the block's
    // local top is its max world X (15), Top of Part 1 mm under it. The
    // entry feed would fall along the tool axis through the 1 mm of part
    // metal. On this tree the planner does not make that feed and the
    // job posts clean; the (d4) reading covers the tilted plane where a
    // raw feed does reach it.
    let (world, _h) = world();
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, Some(tilt90())))
        .unwrap_or_else(|e| panic!("the tilted no-stock job must generate: {e}"));
    assert!(!path.moves.is_empty(), "the tilted job cuts: {w:?}");
    assert!(
        centre_cut_plunges(&w).is_empty(),
        "on this tree the tilted planner does not make the straight feed, so the (d4) law convicts nothing and the job posts: {w:?}"
    );
}