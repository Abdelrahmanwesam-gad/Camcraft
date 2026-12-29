//! #9909, the review cases: each hole of a paired tap drill is judged alone,
//! against the D1 of its own thread, from what stands directly under the foot
//! of its wall; and no cut that the reduced sweep of #6125 convicts goes free.
//!
//! Provenance: ISO 724, ISO 965-1 and ISO 2306 sizes; our own fixtures.

use flecs_ecs::prelude::World;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{GenStamp, OpParams, OpStatus, SrcRef, ThreadInsert};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::{Tool, ToolKind};

use crate::thread_support::*;

/// A round block about `at` with a blind hole that follows `profile`, (r, z)
/// pairs from the mouth down, drawn with `sides` flats.
fn block(at: [f64; 2], outer: f64, profile: &[(f64, f64)], sides: usize) -> Vec<Triangle> {
    let p = |r: f64, k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % sides) as f64 / sides as f64;
        Point3::new(at[0] + r * a.cos(), at[1] + r * a.sin(), z)
    };
    let mut line = vec![(0.0, BOTTOM), (outer, BOTTOM), (outer, TOP)];
    line.extend_from_slice(profile);
    line.push((0.0, profile[profile.len() - 1].1));
    let mut f = Vec::new();
    for k in 0..sides {
        for w in line.windows(2) {
            let ((r0, z0), (r1, z1)) = (w[0], w[1]);
            let (a, b, c, d) = (p(r0, k, z0), p(r0, k + 1, z0), p(r1, k + 1, z1), p(r1, k, z1));
            if r0 > 0.0 {
                f.push(Triangle::new(a, b, c));
            }
            if r1 > 0.0 {
                f.push(Triangle::new(a, c, d));
            }
        }
    }
    f
}

/// One hole of a job: its axis, and the thread on it.
#[derive(Clone, Copy, Debug)]
struct Threaded {
    at: [f64; 2],
    by: By,
}

#[derive(Clone, Copy, Debug)]
enum By {
    /// A tap of this size and pitch.
    Tap(f64, f64),
    /// The catalog M8 mill (pitch 1.25) on a hole of this radius.
    Mill(f64),
    /// An M3 x 0.5 wire insert.
    Insert,
}

const INSERT_MILL: &str = "TM-STI";
const STI: f64 = 1.5648;

fn add(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) {
    let op = CreateOperation::new(world, name, tool, SrcRef::Entity("disc".into()), params);
    h.execute(world, op.unwrap_or_else(|e| panic!("{name}: {e}")));
}

fn generate(world: &World, h: &mut History, name: &str) {
    h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
}

/// `facets` as the part, one drill of `diameter` down to `floor` in all the
/// `holes`, and the thread of each.
fn job(facets: Vec<Triangle>, holes: &[Threaded], diameter: f64, floor: f64) -> (World, History) {
    let mill = Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 15.0) };
    let (world, mut h) = bare_world_of(Mesh::from_facets(facets), &[(MULTI, catalog_tool(MULTI)), (INSERT_MILL, mill)]);
    h.execute(&world, AddTool::new(&world, DRILL, tap_drill(diameter)).expect("drill"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let mut params = drill(0.5 * diameter, floor);
    if let OpParams::Drill { holes: list, .. } = &mut params {
        let one = list[0];
        *list = holes.iter().map(|t| camcraft_app::drilling::Hole { xy: Point2::new(t.at[0], t.at[1]), ..one }).collect();
    }
    add(&world, &mut h, "Drill1", DRILL, params);
    for (k, t) in holes.iter().enumerate() {
        let name = format!("Thread{k}");
        let (tool, mut params) = match t.by {
            By::Tap(major, pitch) => {
                let tap = Tool { kind: ToolKind::Tap, diameter: major, shank_d: major.min(6.0), pitch, flute_len: 20.0, ..catalog_tool("DR-0600") };
                let tool = format!("TAP{k}");
                h.execute(&world, AddTool::new(&world, &tool, tap).expect("tap"));
                let mut params = drill(0.5 * major - 0.54125 * pitch, FLOOR);
                if let OpParams::Drill { cycle, .. } = &mut params {
                    *cycle = CycleChoice::Tap;
                }
                (tool, params)
            }
            By::Mill(r) => (MULTI.to_owned(), thread(r, None, ThreadHand::Right, true)),
            By::Insert => {
                let mut params = thread(STI, Some(0.5), ThreadHand::Right, true);
                if let OpParams::Thread { insert, .. } = &mut params {
                    *insert = Some(ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 });
                }
                (INSERT_MILL.to_owned(), params)
            }
        };
        if let OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. } = &mut params {
            holes[0].xy = Point2::new(t.at[0], t.at[1]);
        }
        add(&world, &mut h, &name, &tool, params);
    }
    // The drill after its threads are there, so that it reads its pairs.
    generate(&world, &mut h, "Drill1");
    (0..holes.len()).for_each(|k| generate(&world, &mut h, &format!("Thread{k}")));
    (world, h)
}

/// One hole of `profile` in a block of radius 18 with 96 flats.
fn one(profile: &[(f64, f64)], by: By, diameter: f64, floor: f64) -> World {
    job(block([0.0, 0.0], 18.0, profile, 96), &[Threaded { at: [0.0, 0.0], by }], diameter, floor).0
}

/// What refuses the post (not the feed limits of the default machine), and
/// the gouge cells of the program.
fn verdict(world: &World) -> (Vec<String>, usize) {
    let lines = verification_gate(world).into_iter().filter(|l| !l.starts_with("default machine")).collect();
    (lines, simulate_document(world).expect("the program simulates").dev.gouge_cells)
}

fn drill_status(world: &World) -> OpStatus {
    camcraft_app::operation::status_of(world, &model::find_by_name(world, "Drill1").expect("Drill1"))
}

fn assert_posts(world: &World, what: &str) {
    assert_eq!(verdict(world), (Vec::new(), 0), "{what}: a right job posts");
}

fn assert_refused(world: &World, what: &str) {
    let (lines, cells) = verdict(world);
    assert!(!lines.is_empty() && cells > 0, "{what}: refused, and by the simulation: {lines:?}, {cells} cells");
}

/// The wall of a straight hole of radius `r`.
fn straight(r: f64) -> [(f64, f64); 2] {
    [(r, TOP), (r, DRILL_FLOOR)]
}

#[test]
fn a_drill_wider_than_the_pilot_hole_of_a_small_thread_is_refused() {
    // (size, pitch, pilot hole, a drill in the 6H band that is wider)
    for (major, pitch, pilot, wide) in
        [(1.6, 0.35, 1.25, 1.3), (2.0, 0.4, 1.6, 1.65), (2.5, 0.45, 2.05, 2.1), (2.5, 0.35, 2.15, 2.2), (3.0, 0.35, 2.65, 2.7), (3.0, 0.5, 2.5, 2.55)]
    {
        let (by, what) = (By::Tap(major, pitch), format!("M{major} x {pitch}"));
        assert_refused(&one(&straight(0.5 * pilot), by, wide, DRILL_FLOOR), &what);
        assert_posts(&one(&straight(0.5 * pilot), by, pilot, DRILL_FLOOR), &format!("{what}, its own drill"));
        assert_posts(&one(&straight(0.5 * major - 0.54125 * pitch), by, pilot, DRILL_FLOOR), &format!("{what}, drawn at D1"));
    }
}

#[test]
fn the_thread_of_one_hole_never_excuses_the_cut_in_another() {
    let (left, right) = ([-9.0, 0.0], [9.0, 0.0]);
    let part = |r0: f64, r1: f64| [block(left, 8.0, &straight(r0), 96), block(right, 8.0, &straight(r1), 96)].concat();
    let m8 = Threaded { at: left, by: By::Tap(8.0, 1.25) };
    // The left hole is a drawn Ø6.8 pilot; 5/16-24 has its D1 at Ø6.792.
    let un = Threaded { at: right, by: By::Tap(7.9375, 25.4 / 24.0) };
    assert_refused(&job(part(3.4, 3.396), &[m8, un], 6.9, DRILL_FLOOR).0, "M8 in a pilot hole beside 5/16-24");
    // The same drill where each hole is at the D1 of its own thread.
    assert_posts(&job(part(R_M8, 3.396), &[m8, un], 6.9, DRILL_FLOOR).0, "each hole at its own D1");
}

#[test]
fn a_hole_at_d1_that_opens_into_a_room_or_a_relief_posts() {
    let floor = 3.0;
    for (what, wide) in [("a flange over a cavity", 10.0), ("a relief under the thread", R_M8 + 0.4)] {
        let profile = [(R_M8, TOP), (R_M8, 10.0), (wide, 10.0), (wide, floor)];
        for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
            assert_posts(&one(&profile, by, 6.8, 5.5), &format!("{what}, {by:?}"));
        }
        // Into the floor of the room it is a gouge as before.
        assert_refused(&one(&profile, By::Tap(8.0, 1.25), 6.8, floor - 1.0), what);
    }
}

#[test]
fn an_insert_may_be_drawn_at_its_nominal_or_at_its_minor() {
    for wall in [1.5, STI] {
        assert_posts(&one(&straight(wall), By::Insert, 3.15, DRILL_FLOOR), &format!("the wall at r {wall}"));
    }
}

#[test]
fn a_steep_lead_in_and_a_fillet_at_the_mouth_post() {
    let mut fillet: Vec<(f64, f64)> =
        (0..=24).map(|k| (90.0 - 3.75 * f64::from(k)).to_radians()).map(|a| (R_M8 + 1.0 - a.cos(), TOP - 1.0 + a.sin())).collect();
    fillet.push((R_M8, DRILL_FLOOR));
    let lead_in = vec![(R_M8 + 0.5, TOP), (R_M8, TOP - 1.374), (R_M8, DRILL_FLOOR)];
    for (what, profile) in [("a 40 degree lead-in", lead_in), ("a fillet of 1 mm", fillet)] {
        assert_posts(&one(&profile, By::Tap(8.0, 1.25), 6.8, DRILL_FLOOR), what);
    }
}

#[test]
fn a_cut_of_the_thread_itself_in_a_coarse_hole_stays_held() {
    // The chords of a coarse hole stand inside its circle. The thread mill, and
    // the tap at its floor, cut the slivers between them, and `main` refuses
    // that. The drill's credit must not answer for them.
    let at = [0.13, 0.07];
    for (sides, by) in [(24, By::Mill(R_M8 - 1e-4)), (32, By::Tap(8.0, 1.25))] {
        let (world, _) = job(block(at, 17.0, &straight(R_M8), sides), &[Threaded { at, by }], 6.8, DRILL_FLOOR);
        assert_refused(&world, &format!("{by:?} at the circle of a {sides}-sided hole"));
    }
}

#[test]
fn each_copy_of_a_pattern_folder_is_read_at_its_own_hole() {
    let (left, right) = ([-9.0, 0.0], [9.0, 0.0]);
    let own = |world: &World| {
        let e = model::find_by_name(world, "Drill1").expect("Drill1");
        model::toolpath_of(world, &e).expect("path").warnings.iter().filter(|w| w.blocks_post()).count()
    };
    for (second, held) in [(3.4, true), (R_M8, false)] {
        let part = [block(left, 8.0, &straight(R_M8), 96), block(right, 8.0, &straight(second), 96)].concat();
        let (world, mut h) = job(part, &[Threaded { at: left, by: By::Tap(8.0, 1.25) }], 6.9, DRILL_FLOOR);
        assert_eq!(own(&world), 0, "the first hole alone is at D1");
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 18.0 };
        let members = ["Drill1".to_owned(), "Thread0".to_owned()];
        h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &members).expect("folder"));
        assert_eq!(drill_status(&world), OpStatus::Stale, "a new copy asks the drill again");
        generate(&world, &mut h, "Drill1");
        assert_eq!(own(&world) > 0, held, "copy 2 at r {second}");
    }
}

#[test]
fn a_paired_drill_that_an_older_version_saved_is_asked_again() {
    // The stamp of this drill by the rule before the salt: `P` and the allowance.
    let world = one(&straight(R_M8), By::Tap(8.0, 1.25), 6.8, DRILL_FLOOR);
    assert_eq!(drill_status(&world), OpStatus::Ok);
    let e = model::find_by_name(&world, "Drill1").expect("Drill1");
    let mut op = model::operation_of(&world, &e).expect("Drill1");
    op.stamp = Some(GenStamp(2_031_479_998_909_356_885));
    e.entity_view(&world).set(op);
    assert_eq!(drill_status(&world), OpStatus::Stale);
}
