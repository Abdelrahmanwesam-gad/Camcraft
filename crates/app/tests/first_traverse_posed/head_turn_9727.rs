//! #9727: a 3+2 pocket in the front face of a block on a machine whose head
//! tilts. The post writes the clearance height of the plane as the Z of the
//! upright tool, goes to X/Y there, and turns the head in one rapid to the
//! tilted start. The block is 40 mm high and its front face is at Y-20:
//!
//! - Plane origin Z20, clearance 25 (5 mm off the face): the upright tool
//!   crosses at Z25, 15 mm under the top, 3 mm in the face.
//! - Plane origin Z40, clearance 43 or 45 (3 or 5 mm off the face): the traverse
//!   is over the block, and the rapid that turns the head goes 2.66 or 1.00 mm
//!   through its top edge.
//! - 15 mm off the face, and at the default clearance (Z65), the way is free.
//!
//! Provenance: the job of the issue, our own synthetic block; no vendor material.
//!
//! Gate map (#9727): covers app::operation (first_traverse_head,
//! first_traverse_live), sim::verify (warning).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt, first_traverse_entity_warnings};
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const HEAD: &str = "Tilt-head 5-axis";

/// The block X -30..30, Y -20..20, Z 0..40 with a round blind pocket in its front
/// face: 24 mm in diameter, 8 mm deep, centre X0 Z20.
fn part() -> Mesh {
    let ring: Vec<(f64, f64)> = (0..64).map(|i| (std::f64::consts::TAU * f64::from(i) / 64.0).sin_cos()).map(|(s, c)| (12.0 * c, 12.0 * s)).collect();
    let up = super::pocket_support::block_with_pocket(30.0, 20.0, &ring, 32.0, 40.0);
    // A quarter turn about X puts the open side (+Z) on -Y.
    let turned = |p: Point3| Point3::new(p.x, 20.0 - p.z, p.y + 20.0);
    Mesh::from_facets(up.facets.iter().map(|t| Triangle::new(turned(t.a), turned(t.b), turned(t.c))).collect::<Vec<_>>())
}

struct Job<'a> {
    machine: &'a str,
    post: &'a str,
    /// The height of the plane's origin on the face.
    origin: f64,
    clearance: f64,
    /// The box of a clamp.
    clamp: Option<(Point3, Point3)>,
}

const JOB: Job<'static> = Job { machine: HEAD, post: "Fanuc", origin: 20.0, clearance: 65.0, clamp: None };

fn world_of(job: &Job<'_>) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 40.0 }, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, job.machine).expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(job.post.into())).expect("post"));
    let em = catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == camcraft_app::tools::ToolKind::EndMill).expect("a flat end mill");
    let em = Tool { diameter: 16.0, flute_len: 40.0, shank_d: 16.0, shank_len: 20.0, holder_d: 40.0, holder_len: 60.0, rpm: 8000.0, ..em };
    h.execute(&world, AddTool::new(&world, "EM16", em).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", part()));
    if let Some((lo, hi)) = job.clamp {
        h.execute(&world, ImportModel::from_mesh("clamp", cube(lo, hi)));
        h.execute(&world, TagFixture::new(&world, "clamp", None).expect("fixture"));
    }
    let params = OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, -20.0, job.origin] }),
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(job.clearance),
        retract_z: None,
        top_z: Height::fixed(job.origin),
        bottom_z: Height::fixed(job.origin - 8.0),
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "P", "EM16", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P").expect("generate"));
    world
}

/// The findings that hold the post, as the user reads them, and the program.
fn run(job: &Job<'_>) -> (Vec<Warning>, Result<String, String>) {
    let world = world_of(job);
    let op = model::find_by_name(&world, "P").expect("op");
    let held = first_traverse_entity_warnings(&world, &op).into_iter().filter(Warning::blocks_post).collect();
    (held, posting::post_setup_unwritten(&world).map(|p| p.program).map_err(|e| e.to_string()))
}

#[test]
fn the_upright_tool_under_the_top_of_the_block_is_held() {
    let (held, posted) = run(&Job { clearance: 25.0, ..JOB });
    assert!(matches!(held[..], [Warning::FirstTraverseLow { at: 0, height_mm: 25.0, top_mm: 40.0, fixture: false, tilted: false }]), "{held:?}");
    let refusal = posted.expect_err("the program must not post");
    assert!(refusal.contains("the first rapid (move 0)") && refusal.contains("Z25.000, under the stock top at Z40.000"), "{refusal}");
}

#[test]
fn the_rapid_that_turns_the_head_through_the_edge_is_held() {
    // 3 mm and 5 mm off the face: 2.66 mm and 1.00 mm deep.
    for clearance in [43.0, 45.0] {
        let (held, posted) = run(&Job { origin: 40.0, clearance, ..JOB });
        assert!(matches!(held[..], [Warning::HeadTurnHit { at: 0, height_mm, fixture: false }] if height_mm == clearance), "{clearance}: {held:?}");
        let refusal = posted.expect_err("the program must not post");
        assert!(refusal.contains("turns the head on the way") && refusal.contains("goes through the stock"), "{clearance}: {refusal}");
    }
}

/// The first rapids of the program: each line up to the one that turns the head.
fn first_rapids(program: &str) -> Vec<&str> {
    let lines: Vec<&str> = program.lines().map(str::trim).collect();
    let from = lines.iter().position(|l| l.contains("G43.4")).expect("tool centre point control");
    let turn = lines.iter().position(|l| l.contains("A90.")).expect("the head turns");
    lines[from + 1..=turn].to_vec()
}

#[test]
fn a_start_clear_of_the_face_posts_as_before() {
    for (origin, clearance, z, y) in [(40.0, 55.0, "Z55.", "Y-35."), (20.0, 65.0, "Z65.", "Y-65.")] {
        let (held, posted) = run(&Job { origin, clearance, ..JOB });
        assert!(held.is_empty(), "{origin}, {clearance}: {held:?}");
        let program = posted.unwrap_or_else(|e| panic!("{origin}, {clearance}: {e}"));
        let rapids = first_rapids(&program);
        let [up, over, turn] = rapids[..] else { panic!("{rapids:?}") };
        assert!(up.ends_with(z) && !up.contains('X'), "{rapids:?}");
        assert!(over.contains(y) && !over.contains('Z') && !over.contains('A'), "{rapids:?}");
        assert!(turn.contains(y) && turn.contains("A90.") && turn.contains("B0."), "{rapids:?}");
    }
}

/// A clamp is read as the stock is: over it, and on the way of the turn.
#[test]
fn a_clamp_in_the_way_of_the_first_rapids_is_held() {
    let clear = Job { origin: 40.0, clearance: 55.0, ..JOB };
    let beside = |top: f64| Some((Point3::new(-10.0, -32.0, 0.0), Point3::new(10.0, -26.0, top)));
    let (held, _) = run(&Job { clamp: beside(60.0), ..clear });
    assert!(held.iter().any(|w| matches!(w, Warning::FirstTraverseLow { height_mm: 55.0, top_mm: 60.0, fixture: true, tilted: false, .. })), "{held:?}");
    let (held, _) = run(&Job { clamp: beside(50.0), ..clear });
    assert!(held.iter().any(|w| matches!(w, Warning::HeadTurnHit { fixture: true, .. })), "{held:?}");
}

/// The posts that turn the head at the safe Z before they go to X/Y do not write
/// this rapid. The law does not read a machine that turns the part.
#[test]
fn another_order_and_a_table_that_tilts_keep_their_verdict() {
    let near = Job { origin: 40.0, clearance: 43.0, ..JOB };
    for post in ["Haas", "Tormach PathPilot"] {
        let (held, _) = run(&Job { post, ..near });
        assert!(!held.iter().any(|w| matches!(w, Warning::HeadTurnHit { .. })), "{post}: {held:?}");
    }
    let world = world_of(&near);
    let mut table = camcraft_app::machine::of_setup(&world, None).1.expect("machine");
    table.axes.iter_mut().filter(|a| a.rotary).for_each(|a| a.turns_part = Some(true));
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "table.mch".into(), Some(table)).expect("machine"));
    let op = model::find_by_name(&world, "P").expect("op");
    let held = first_traverse_entity_warnings(&world, &op);
    assert!(!held.iter().any(|w| matches!(w, Warning::HeadTurnHit { .. })), "{held:?}");
}
