//! #9441: a 2D Pocket with no declared stock - a tool that is not
//! centre-cutting feeds straight down into part metal above Top of
//! Part, and the job posted with no warning. The thin-stock plunge law
//! (d4) now reads the part's own facets when the setup declares no
//! stock and the model is the source, so a feed plunge that reaches the
//! law over part metal is refused by name and the post is held.
//!
//! What these pins hold on THIS tree: on the solid block the planner
//! substitutes the axial entry descent (with no declared stock the
//! footprint is none, `over_stock` reads true, and plan_core makes a
//! helix or a ramp), so no raw feed reaches the law and the job posts
//! clean. On the issue's own holed block the planner DOES make the
//! straight feed, at the point the issue names (m3-jay, PR #9475), and
//! the (d4) reading refuses it by name - upright and on the B90 plane;
//! the wiring pins below hold that. The sim reach-law pin
//! `a_feed_plunge_over_a_hole_reads_air_and_over_metal_convicts` holds
//! the conviction directly with hand-built moves. A job with a program
//! ahead that cannot be staged is not judged against the uncut mesh:
//! both readings hold back and the path carries the "did not run" note
//! (the class of mkinney: a law that reads the uncut part needs a
//! readable program ahead).
//!
//! The fixture is the issue's job: Offset rings at optimal load 0.3,
//! stepover 1.8, stepdown 3, entry Plunge, Blend off, Top of Part 1 mm
//! under the part top, over EM-0600-4FL marked not centre-cutting (the
//! issue's tool) and the same tool as the catalog ships it. The no-stock
//! pins run the job over a solid block 30 x 22 x 15 (here Z 0..15): a
//! solid block is the simplest world that shows the substitution line,
//! where the feed never reaches the law. The review-fix pins run the
//! issue's own holed block with no stock: there the planner makes the
//! feed and the law refuses it, a program ahead posts with the note,
//! and deleting that program makes the job Stale. The declared-stock
//! twin runs the issue's exact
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
//! thin-stock wiring, stamp_9441's ahead term), sim::verify
//! (thin_stock law (d4)).

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, DeleteOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef, Tilt, status_of};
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

/// A world: the part, an optional declared stock, both tools.
fn make(part: Mesh, stock: Option<StockShape>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    if let Some(s) = stock {
        h.execute(&world, SetStock::new(&world, s, Location::default()).expect("stock"));
    }
    add_tools(&mut h, &world);
    (world, h)
}

/// The no-stock world: the issue's block, 30 x 22 to Z 15, solid, with
/// no declared stock.
fn world() -> (World, History) {
    make(cube(Point3::new(-15.0, -11.0, 0.0), Point3::new(15.0, 11.0, 15.0)), None)
}

/// The issue's own part, no declared stock: the world where the planner
/// makes the straight feed and the law refuses it.
fn world_holed() -> (World, History) {
    make(holed_block(), None)
}

/// The issue's part turned for the B90 plane, no declared stock.
fn world_holed_tilted() -> (World, History) {
    make(turned(&holed_block()), None)
}

/// (x, y, z) -> (z, x, y): a proper rotation; the part's Z runs along
/// world X, the tool axis of the B90 plane.
fn turned(m: &Mesh) -> Mesh {
    let t = |p: Point3| Point3::new(p.z, p.x, p.y);
    Mesh::from_facets(m.facets.iter().map(|f| Triangle::new(t(f.a), t(f.b), t(f.c))).collect::<Vec<_>>())
}

/// The declared-stock twin's world: the issue's part (block 30 x 22 x 15
/// with a 7 x 8 through-hole) under the issue's declared stock, a
/// 30 x 22 x 15 block of the same outline. The pocket region is the
/// stock minus the part section: the 7 x 8 hole column.
fn world_twin() -> (World, History) {
    make(holed_block(), Some(StockShape::Box { dx: 30.0, dy: 22.0, dz: 15.0 }))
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
    pocket_with(PocketStrategy::OffsetRings, top_z, clearance, tilt)
}

/// The issue's job with another pocket strategy (the zigzag row of
/// mkinney, PR #9475).
fn pocket_with(strategy: PocketStrategy, top_z: f64, clearance: f64, tilt: Option<Tilt>) -> OpParams {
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
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.3,
        blend_turns: false,
        tilt,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

/// The issue's 2D Offset job: the same numbers as `pocket`, the Offset
/// operation of the issue's screenshot (m3-jay's probe fixture).
fn offset(top_z: f64, tilt: Option<Tilt>) -> OpParams {
    OpParams::Offset2D {
        stepover: 1.8,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(top_z + 2.0),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(5.0),
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links: camcraft_app::links::Links::PLANAR,
        blend_turns: false,
        blend_radius: None,
        corner_relief: Default::default(),
        tilt,
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

/// The operation ahead of the issue's job: a centre-cutting pocket that
/// cuts from the true top (15) down to `bottom` - it takes the metal
/// above Top of Part away (m3-jay's section 2 fixture).
fn ahead_cc(bottom: f64, tilt: Option<Tilt>) -> OpParams {
    let mut p = pocket(15.0, 17.0, tilt);
    if let OpParams::Pocket { bottom_z, .. } = &mut p {
        *bottom_z = Height::fixed(bottom);
    }
    p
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

#[test]
fn the_issue_s_holed_block_refuses_the_plunge_upright_and_on_the_plane() {
    // m3-jay's section 1, PR #9475: on the issue's own holed block the
    // planner DOES make the straight feed at (10.200, -6.200), and the
    // (d4) reading refuses it by name - upright and on the B90 plane,
    // 2D Pocket and 2D Offset. These pins go red with the readings off.
    for tilted in [false, true] {
        let (world, _h) = if tilted { world_holed_tilted() } else { world_holed() };
        let tilt = tilted.then(tilt90);
        for p in [pocket(14.0, 16.0, tilt), offset(14.0, tilt)] {
            let (path, w) = generate(&world, NC, p)
                .unwrap_or_else(|e| panic!("the no-stock job must generate; the refusal is a warning, not an error: {e}"));
            assert!(
                !centre_cut_plunges(&w).is_empty(),
                "the holed block's straight feed into part metal above Top of Part must be refused by name (#9441): {w:?}"
            );
            if !tilted {
                let straight = straight_feeds_through_band(&path, 14.0, 15.0);
                assert!(
                    straight.iter().any(|m| (m.from.x - 10.2).abs() < 0.01 && (m.from.y + 6.2).abs() < 0.01),
                    "the planner makes the feed at the point the issue names and the law refuses it: {straight:?}"
                );
            }
        }
    }
}

#[test]
fn an_operation_ahead_that_cut_the_metal_posts_with_a_note() {
    // m3-jay's section 2 and mkinney's section 2, PR #9475: operation A
    // (centre-cutting pocket) cut the metal above Top of Part away; B,
    // the issue's job, must post - the readings hold back on a program
    // ahead that cannot be staged, and the path says it did not judge.
    // B stands in the world as a real operation (m3-jay's zz_ahead
    // fixture): the prior plan reads the world's chain of the named
    // operation, so a generated path for an op that is not in the world
    // sees no program ahead and no doubt.
    let (world, mut h) = world_holed();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, None)).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, None)).expect("create B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    let op = camcraft_app::model::operation_of(&world, &b).expect("B op");
    let (path, w) = operation::generate(&world, &op, "B")
        .unwrap_or_else(|e| panic!("B must generate: {e}"));
    assert!(!path.moves.is_empty(), "B cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "A cut the metal away; B's feed must not be refused: {w:?}");
    assert!(
        path.notes.iter().any(|n| n.contains("did not run")),
        "the reading held back, so the path must say it did not judge: {:?}",
        path.notes
    );
    h.execute(&world, GenerateOperation::new(&world, "B").expect("generate B"));
    camcraft_app::posting::post_setup_unwritten(&world)
        .expect("the job with a program ahead that cut the metal must post (m3-jay, PR #9475)");
}

#[test]
fn an_operation_ahead_on_a_tilted_plane_posts_with_a_note() {
    // m3-jay's section 3: the same two operations on B90. `has_ahead()`
    // is false on every tilted plane (stage gives a tilted job no plan,
    // also with a program ahead), so the old guard never held anything
    // back and the note never showed; `doubted` holds the reading back
    // and the note shows. Generate only, no machine (the B90 rows of
    // the probes). B stands in the world as a real operation (m3-jay's
    // zz_tilted_ahead fixture) for the same reason as the upright pin:
    // the prior plan reads the world's chain of the named operation.
    let (world, mut h) = world_holed_tilted();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, Some(tilt90()))).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, Some(tilt90()))).expect("create B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    let op = camcraft_app::model::operation_of(&world, &b).expect("B op");
    let (path, w) = operation::generate(&world, &op, "B")
        .unwrap_or_else(|e| panic!("B must generate: {e}"));
    assert!(!path.moves.is_empty(), "B cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "A cut the metal away; B's feed must not be refused on the plane: {w:?}");
    assert!(
        path.notes.iter().any(|n| n.contains("did not run")),
        "the reading held back, so the path must say it did not judge: {:?}",
        path.notes
    );
}

#[test]
fn a_deleted_operation_ahead_makes_the_tilted_job_stale() {
    // uma-tbob, PR #9475: the held-back reading makes B's verdict depend
    // on the program ahead, so a posed tilted B digests the ahead chain
    // (stamp_9441): deleting A makes B Stale and the post refuses until
    // B generates again.
    let (world, mut h) = world_holed_tilted();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, Some(tilt90()))).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, Some(tilt90()))).expect("create B"));
    h.execute(&world, GenerateOperation::new(&world, "B").expect("generate B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    assert_eq!(status_of(&world, &b), OpStatus::Ok, "B generated against the world it stands in");
    h.execute(&world, DeleteOperation::new(&world, "A").expect("delete A"));
    assert_eq!(status_of(&world, &b), OpStatus::Stale, "deleting the program ahead must make B Stale (uma-tbob, PR #9475)");
    assert!(camcraft_app::posting::post_setup_unwritten(&world).is_err(), "a Stale B must refuse to post");
}

#[test]
fn the_true_top_refuses_zigzag_but_not_offset_rings_on_the_holed_block() {
    // mkinney's section 3, PR #9475: Top of Part at the true part top on
    // the holed block - the offset rings post, but the zigzag feeds dive
    // into part metal below the top (the metal is real; mkinney measured
    // it under the feeds), and a tool that is not centre-cutting is
    // refused by name. The PR's true-top pin ran the solid block only,
    // where the planner substitutes. mkinney's adaptive row (it falls
    // back, `StrategyFallback`; refused with 8 findings) stays as
    // measured evidence and is not pinned here: the reconstructed 2D
    // Adaptive operation (Spiral, Plunge) generates a clean path on this
    // tree, and no field combination was found that forces the
    // reviewer's fallback path (the decision file records this).
    let (world, _h) = world_holed();
    for (what, params, refused) in [
        ("zigzag", pocket_with(PocketStrategy::Zigzag, 15.0, 17.0, None), true),
        ("offset rings", pocket(15.0, 17.0, None), false),
    ] {
        let (path, w) = generate(&world, NC, params)
            .unwrap_or_else(|e| panic!("the {what} job must generate: {e}"));
        assert!(!path.moves.is_empty(), "the {what} job cuts: {w:?}");
        let found = centre_cut_plunges(&w);
        assert_eq!(
            !found.is_empty(),
            refused,
            "{what} at the true top on the holed block: {:?} findings",
            found.len()
        );
    }
}

#[test]
fn a_suppressed_operation_ahead_refuses_the_tilted_job_by_name() {
    // PR #9475 blocker (rock-tbacon/mkinney): suppressing the program
    // ahead does NOT move the stamp (the digest reads the chain as
    // planned, `with_suppressed` keeps the toolpath and the stamp), so
    // B stays Ok - and the post gate is what refuses: it walks the
    // operations ahead of each operation whose #9441 verdict reads the
    // program ahead (`reads_ahead_of_own_setup`). The deleted row above
    // refused by Stale; this row refuses by name. The blocker's table:
    // "suppressed + Ok" posted the fault before the fix.
    let (world, mut h) = world_holed_tilted();
    h.execute(&world, CreateOperation::new(&world, "A", CC, SrcRef::Entity("part".into()), ahead_cc(14.0, Some(tilt90()))).expect("create A"));
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    h.execute(&world, CreateOperation::new(&world, "B", NC, SrcRef::Entity("part".into()), pocket(14.0, 16.0, Some(tilt90()))).expect("create B"));
    h.execute(&world, GenerateOperation::new(&world, "B").expect("generate B"));
    let b = camcraft_app::model::find_by_name(&world, "B").expect("B");
    assert_eq!(status_of(&world, &b), OpStatus::Ok, "B generated against the world it stands in");
    h.execute(&world, EditOperationParams::with_suppressed(&world, "A", true).expect("suppress A"));
    assert_eq!(status_of(&world, &b), OpStatus::Ok, "suppressing A must not move the stamp - the gate is what refuses");
    let err = camcraft_app::posting::post_setup_unwritten(&world)
        .map(|_| ())
        .expect_err("a suppressed A ahead of a tilted B must refuse to post (PR #9475 blocker)");
    assert!(err.contains("operation B was generated against the cut of suppressed A"), "{err}");
    // Regenerating B does not launder the suppression: A is still
    // suppressed, and B was still generated against its cut.
    h.execute(&world, GenerateOperation::new(&world, "B").expect("regenerate B"));
    assert!(
        camcraft_app::posting::post_setup_unwritten(&world).is_err(),
        "the regenerated B must still refuse while A is suppressed"
    );
}

#[test]
fn the_tilted_refusal_names_the_move_of_the_returned_path() {
    // PR #9475 blocker (SHOULD-FIX): the thin-stock law judges the
    // LOCAL path, so its `CenterCutPlunge` named a local move (11 on
    // the blocker's job), while the refusal words read the index on
    // the path they are given - the returned world path, where the
    // convicted feed is move 39. The generate arm re-points each
    // convicted move through the world map before the return. B90
    // turns the plane ((x, y, z) -> (z, x, y)), so the convicted
    // straight feed is the one world move with y and z constant and x
    // descending: the ring chords vary y and z, and a chord named by a
    // local index fails this. Red before the re-point, green after.
    let (world, _h) = world_holed_tilted();
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, Some(tilt90())))
        .unwrap_or_else(|e| panic!("the tilted job must generate: {e}"));
    let found = centre_cut_plunges(&w);
    assert!(!found.is_empty(), "the feed into the metal band must be convicted on the plane: {w:?}");
    for w in found {
        let Warning::CenterCutPlunge { at } = *w else { unreachable!() };
        let m = path.moves.get(at).unwrap_or_else(|| panic!("the convicted move {at} must exist on the returned path ({} moves)", path.moves.len()));
        assert!(m.arc.is_none(), "move {at} must be the straight feed, not a chord: {m:?}");
        assert!(
            (m.from.y - m.to.y).abs() < 1e-6 && (m.from.z - m.to.z).abs() < 1e-6,
            "move {at} must hold y and z (the B90 tool axis is world X): {m:?}"
        );
        assert!(m.to.x < m.from.x, "move {at} must descend in world X: {m:?}");
    }
}