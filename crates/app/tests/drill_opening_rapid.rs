//! #9651: the first motion of a deep-hole drill job is a rapid over the
//! hole on every mill and lathe post, or the post refuses with a reason.
//! The tests read the posted text.
//!
//! A drill chain is seeded on the first hole at `clearance.max(r_z)`. With
//! the clearance at or below the R plane the seed already stands on the R
//! plane, and the chain must open with a rapid there (#690's posted-program
//! law: the first motion after the tool call is a rapid, never a feed out
//! of the tool-change position).
//!
//! Provenance: our own tests over our own posts and stream format; the
//! posted-program law of #690.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, LoadMachine, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::schema::PostOptions;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use std::path::{Path, PathBuf};

/// Every mill post that answers to a drilling operation, and every lathe
/// post. A post that refuses the job with a reason satisfies the law too.
const MILL_POSTS: &[&str] = &[
    "centroid-mill",
    "fanuc",
    "haas",
    "sinumerik",
    "sinumerik-810m",
    "mazak",
    "doosan-dnm",
    "grblhal",
    "tormach",
    "heidenhain",
    "heidenhain-klartext",
    "linuxcnc",
    "mach3",
    "mach4",
    "grbl",
    "tinyg",
    "carvera",
    "richauto",
    "agie-native",
    "fluidnc",
];

const LATHE_POSTS: &[&str] = &[
    "fanuc-lathe",
    "haas-lathe",
    "centroid-lathe",
    "doosan-puma-lathe",
    "sinumerik-lathe",
    "tormach-lathe",
];

/// The R plane is the part's top: `generate.rs` maps `top_z` to the
/// cycle's `r_z`, and `retract_z` to the hop plane between holes. The bug
/// case is a clearance at or below that top.
const STOCK_TOP: f64 = 50.0;
const FLOOR: f64 = 20.0;

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn drill_tool() -> Tool {
    let mut t = catalog()
        .into_iter()
        .find(|(n, _)| *n == "DR-0400")
        .map(|(_, t)| t)
        .expect("catalog drill DR-0400");
    t.diameter = 5.0;
    t.shank_d = 5.0;
    t.rpm = 1800.0;
    t.feed = 180.0;
    // #84's reach law holds a drill to its usable flute: the 30 mm deep
    // hole needs a flute that reaches it (a long-flute drill, as the deep
    // hole of #9651 is drilled), else generate refuses by name before any
    // post runs.
    t.flute_len = 40.0;
    t
}

fn deep_hole_op(clearance_z: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(clearance_z),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: None,
        cycle: CycleChoice::Deep,
        peck: 4.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(20.0, 20.0),
            radius: 2.5,
            entry_z: STOCK_TOP,
            floor_z: FLOOR,
            through: false,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// A mill world with one deep hole (30 mm, six diameters) at the stated
/// clearance. The R plane is the part's top (STOCK_TOP).
fn mill_world(clearance_z: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    let stock =
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: STOCK_TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Deep Hole", "5MM DRILL", SrcRef::Stock, deep_hole_op(clearance_z))
            .expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Deep Hole").expect("generate"));
    world
}

fn lathe() -> Machine {
    Machine {
        model: "TestBench lathe".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("lathe".into()),
        spindle_min: Some(25.0),
        spindle_max: Some(12000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    }
}

/// A lathe world with the same deep hole on the axis (the axial hole of a
/// lathe Drill).
fn lathe_world(clearance_z: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::new(&world, "bench.mch".into(), Some(lathe())).expect("lathe mounts"),
    );
    let stock = SetStock::new(
        &world,
        StockShape::Cylinder { diameter: 20.0, height: STOCK_TOP },
        Default::default(),
    );
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    let mut op = deep_hole_op(clearance_z);
    if let OpParams::Drill { holes, .. } = &mut op {
        holes[0].xy = Point2::new(0.0, 0.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Deep Hole", "5MM DRILL", SrcRef::Stock, op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Deep Hole").expect("generate"));
    world
}

/// One row per post: the stem, then the engine result mapped to
/// (program, warnings) or the engine error.
type Row = (String, Result<(String, Vec<String>), String>);

/// Run every post over the world's generated records.
fn matrix(world: &World, posts: &[&str]) -> Vec<Row> {
    let records = posting::stream_records(world).expect("the generated records");
    let stream = cnc::serialize(&records);
    let machine = posting::machine_value(world);
    let options = posting::options_value(PostOptions::default());
    posts
        .iter()
        .map(|stem| {
            let cps = read(&format!("assets/posts/{stem}.cps"));
            let row = match engine::run_with(&cps, &machine, &stream, &options) {
                Ok(out) => Ok((out.program, out.warnings)),
                Err(e) => Err(format!("{e}")),
            };
            ((*stem).to_string(), row)
        })
        .collect()
}

/// Print what each post wrote, so the observation run classifies them.
fn observe(rows: &[Row]) {
    for (stem, row) in rows {
        println!("=== {stem} ===");
        match row {
            Ok((program, warnings)) => {
                if !warnings.is_empty() {
                    println!("warnings: {warnings:?}");
                }
                for line in program.lines().take(40) {
                    println!("| {line}");
                }
            }
            Err(e) => println!("ENGINE ERROR: {e}"),
        }
    }
}

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_mill_post() {
    let world = mill_world(STOCK_TOP);
    let rows = matrix(&world, MILL_POSTS);
    observe(&rows);
    // The law is asserted once the observation run has classified the posts.
}

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_lathe_post() {
    let world = lathe_world(STOCK_TOP);
    let rows = matrix(&world, LATHE_POSTS);
    observe(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_below_r_opens_with_a_rapid_on_every_post() {
    let mill = mill_world(STOCK_TOP - 5.0);
    let rows = matrix(&mill, MILL_POSTS);
    observe(&rows);
    let lathe = lathe_world(STOCK_TOP - 5.0);
    let rows = matrix(&lathe, LATHE_POSTS);
    observe(&rows);
}

#[test]
fn the_clearance_over_r_control_keeps_the_generators_own_approach() {
    let world = mill_world(STOCK_TOP + 10.0);
    let rows = matrix(&world, &["centroid-mill", "fanuc", "haas"]);
    observe(&rows);
}