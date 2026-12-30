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
//! The rows that carry the job of issue #9651 itself set the deep-hole
//! GROUP (#4095): the app refuses the group on a lathe machine at its
//! command door, so that chain is built by the motion generator and dumped
//! straight to the posts the issue names (`MUST_WRITE`), and one row posts
//! the same group through the app's own path at heights a user can post.
//!
//! Provenance: our own tests over our own posts and stream format; the
//! posted-program law of #690.
//!
//! Gate map (M4.4): covers motion::drilling (the opening rapid),
//! cl::cycle, camcraft_post (every mill and lathe post), app::posting
//! (the app path and the post refusal).
//! Lane shape: seconds.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{DeepPeck, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, LoadMachine, SelectPost, SetStock};
use camcraft_app::drilling::{drill, BreakThroughFrom, CycleChoice, CycleParams, Hole, THROUGH_CLEAR};
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::{cnc, dump, engine, Dump};
use camcraft_app::posting;
use camcraft_app::schema::{PostOptions, PostRef};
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

/// The posts the issue names (#9651 rework decision): with the deep-hole
/// group set and the clearance at the R plane, each of these must WRITE the
/// job and open it with a rapid over the hole. The list is the point of the
/// row: a post that starts refusing the group chain can no longer turn the
/// test green by refusing it.
const MUST_WRITE: &[&str] = &[
    "centroid-mill",
    "fanuc-lathe",
    "haas-lathe",
    "centroid-lathe",
    "doosan-puma-lathe",
    "sinumerik-lathe",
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

/// The deep-hole group of the issue's job: a 0.5 mm decrement per peck off
/// the 4 mm peck down to a 1 mm least peck, chip break at 2 mm with its
/// retract at 1 mm, advance stop 0.5 mm, no deepened start. Every value
/// passes the group's own law (`crates/cl/src/cl/deep_peck.rs`) at peck 4.0.
fn group() -> DeepPeck {
    DeepPeck {
        decrement: 0.5,
        min_peck: 1.0,
        chip_break_depth: 2.0,
        chip_break_retract: 1.0,
        advance_stop: 0.5,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

fn deep_hole_op(clearance_z: f64) -> OpParams {
    deep_hole_op_at(clearance_z, STOCK_TOP, None)
}

/// The deep-hole op at the stated clearance, R plane (`top_z`) and group.
fn deep_hole_op_at(clearance_z: f64, top_z: f64, deep_peck: Option<DeepPeck>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(clearance_z),
        retract_z: None,
        top_z: Height::fixed(top_z),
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
        deep_peck,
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

/// #9651: the job of the issue as the motion generator makes it - one deep
/// hole on the spindle axis (0, 0), the deep-hole group set, the clearance
/// AT the R plane (the part's top). Built by `drilling::drill` itself, not
/// by the app's command door: the app refuses the group on a lathe machine
/// by name, and the posts the issue names include four lathes, so the chain
/// goes straight to the dump. The hole stands where `generate.rs` would put
/// an axial hole of a lathe job, and `BreakThroughFrom::Tip` is the shape
/// that resolution states for it.
fn issue_chain() -> Toolpath {
    let tool = drill_tool();
    let hole = Hole {
        xy: Point2::new(0.0, 0.0),
        radius: 2.5,
        entry_z: STOCK_TOP,
        floor_z: FLOOR,
        through: false,
        stepped: false,
    };
    let params = CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::Tip,
        clearance_z: STOCK_TOP,
        r_z: STOCK_TOP,
        hop_z: None,
        bottom_z: Some(FLOOR),
        cycle: CycleChoice::Deep,
        peck: 4.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        tool: &tool,
        holes: &[hole],
        deep: Some(group()),
    };
    drill(&params).expect("the generator makes the chain of the issue's job")
}

/// The issue's chain as the posts read it: the dump of the chain with the
/// tool and stock of the job, serialized to the stream format.
fn issue_stream() -> String {
    let d = Dump {
        op_name: "Deep Hole",
        tool_number: 1,
        tool_name: "5MM DRILL",
        tool_kind: "drill",
        tool_diameter: 5.0,
        rpm: 1800.0,
        clearance_z: STOCK_TOP,
        retract_z: STOCK_TOP,
        top_z: STOCK_TOP,
        stock: [-30.0, 30.0, -20.0, 20.0],
        stock_top_z: STOCK_TOP,
        stock_bottom_z: Some(0.0),
        ..Dump::default()
    };
    cnc::serialize(&dump(&issue_chain(), &d))
}

/// The machine value each named post reads - the same files the #4095 chain
/// audit gives them: the raw machine JSON for the lathes and the mill post,
/// and for Sinumerik the lathe file parsed and mirrored, whose script walks
/// the checker's machine grammar.
fn machine_for(stem: &str) -> serde_json::Value {
    if stem == "sinumerik-lathe" {
        let parsed = camcraft_post::machine::parse_mch(&read("assets/machines/lathe.mch")).expect("the lathe file");
        return camcraft_post::post::machine::mirror(&parsed);
    }
    let file = if LATHE_POSTS.contains(&stem) { "lathe.mch" } else { "3axis-vmc.mch" };
    serde_json::from_str(&read(&format!("assets/machines/{file}"))).expect("machine json")
}

/// Run one named post over the issue's stream, with the machine options the
/// #4095 audit gives Doosan and Sinumerik.
fn run_issue_post(stem: &str, stream: &str) -> Result<(String, Vec<String>), String> {
    let cps = read(&format!("assets/posts/{stem}.cps"));
    let machine = machine_for(stem);
    let res = if stem == "doosan-puma-lathe" {
        let opts = serde_json::json!({
            "gcodeSystem": "A",
            "machineUnits": "mm",
            "dpiMode": "0",
            "leastInputIncrement": "0.001mm",
            "tWordDigits": "4",
            "spindlePWord": "none",
            "extendedOffsets": "48",
            "rigidTapOption": "enabled",
            "g76Format": "two-block"
        });
        engine::run_with(&cps, &machine, stream, &opts)
    } else if stem == "sinumerik-lathe" {
        let opts = serde_json::json!({
            "variant": "808d",
            "toolChangeMode": "direct",
            "toolChangeFixedPoint": "fp1"
        });
        engine::run_with(&cps, &machine, stream, &opts)
    } else {
        engine::run(&cps, &machine, stream)
    };
    res.map(|out| (out.program, out.warnings)).map_err(|e| format!("{e}"))
}

/// #9651 decision row: the same job a user can post end to end - the group
/// set, the R plane 2 mm over the part's top and the clearance 1 mm over
/// it. Below R, so the chain opens with the approach rapid; above the stock
/// top, so #9585's gate holds nothing.
fn postable_world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    let stock =
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: STOCK_TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("Haas serves the mill"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Deep Hole",
            "5MM DRILL",
            SrcRef::Stock,
            deep_hole_op_at(STOCK_TOP + 1.0, STOCK_TOP + 2.0, Some(group())),
        )
        .expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Deep Hole").expect("generate"));
    world
}

/// One G-code word of a posted line: a letter and the number that follows
/// it (`G00`, `X20.`, `Z+50`). Richauto writes its words fused
/// (`N40G00Z50.000`), the other posts separate them with spaces, so the
/// scan reads letter runs, not whitespace.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    for c in line.chars() {
        if c.is_ascii_alphabetic() {
            if in_word {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(c);
            in_word = true;
        } else if in_word && (c.is_ascii_digit() || c == '.' || c == '+' || c == '-') {
            cur.push(c);
        } else {
            in_word = false;
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    if in_word && !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The code of one posted line: everything from a `;` or `(` comment on
/// is dropped, and the `%` program markers and empty lines carry no code.
fn stripped(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('%') {
        return None;
    }
    let end = line.find([';', '(']).unwrap_or(line.len());
    let body = line[..end].trim();
    if body.is_empty() {
        None
    } else {
        Some(body)
    }
}

/// A rapid: `G0` or `G00`, and nothing else - `G1`/`G01` is a feed.
fn is_rapid(w: &str) -> bool {
    w.starts_with('G') && (1..=2).contains(&(w.len() - 1)) && w[1..].bytes().all(|b| b == b'0')
}

/// A canned drilling cycle: `G81` to `G89`. `G80` cancels, it is not one.
fn is_canned(w: &str) -> bool {
    w.starts_with('G')
        && w.len() >= 3
        && w.as_bytes()[1] == b'8'
        && w.as_bytes()[2].is_ascii_digit()
        && w.as_bytes()[2] != b'0'
}

/// An axis word: `X`, `Y` or `Z` with a number (`Z+50`, `X20.`, `Z50.000`).
fn is_axis(w: &str) -> bool {
    matches!(w.as_bytes().first(), Some(b'X') | Some(b'Y') | Some(b'Z'))
        && w.len() >= 2
        && (w.as_bytes()[1].is_ascii_digit() || w.as_bytes()[1] == b'+' || w.as_bytes()[1] == b'-')
}

/// A motion line: it carries an axis word or a canned cycle. The setup
/// words (`G21`, `G90 G17 G40 G49 G80`, `T01 M6`, `S1800 M3`) are not.
fn is_motion(line: &str) -> bool {
    words(line).iter().any(|w| is_axis(w) || is_canned(w))
}

/// The first motion line of the posted program, comments removed.
fn first_motion(program: &str) -> Option<String> {
    program
        .lines()
        .filter_map(stripped)
        .find(|line| is_motion(line))
        .map(str::to_string)
}

/// The line opens the job with a rapid or a canned cycle, never a feed.
fn opens_with_a_rapid(line: &str) -> bool {
    words(line).iter().any(|w| is_rapid(w) || is_canned(w))
}

/// True when one posted motion line moves Z to the stated height.
fn moves_z_to(program: &str, height: f64) -> bool {
    program
        .lines()
        .filter_map(stripped)
        .filter(|line| is_motion(line))
        .any(|line| {
            words(line)
                .iter()
                .any(|w| w.starts_with('Z') && w[1..].parse::<f64>().is_ok_and(|v| v == height))
        })
}

/// The posted-program law of #690 on every row of one matrix: a post that
/// refuses the job with a reason satisfies the law (an engine error, or a
/// program with no motion line at all when the warnings say why), and a
/// post that writes the job opens it with a rapid or a canned cycle over
/// the hole - never a feed out of the tool-change position.
fn assert_law(rows: &[Row]) {
    for (stem, row) in rows {
        match row {
            Err(e) => assert!(!e.trim().is_empty(), "{stem}: the refusal names no reason"),
            Ok((program, warnings)) => match first_motion(program) {
                Some(line) => assert!(
                    opens_with_a_rapid(&line),
                    "{stem}: the first motion of the posted job is a feed, not a rapid or a \
                     canned cycle (#690): {line}"
                ),
                None => assert!(
                    !warnings.is_empty(),
                    "{stem}: the post wrote a program with no motion line and no warning \
                     saying why (#690)"
                ),
            },
        }
    }
}

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_mill_post() {
    let world = mill_world(STOCK_TOP);
    let rows = matrix(&world, MILL_POSTS);
    assert_law(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_lathe_post() {
    let world = lathe_world(STOCK_TOP);
    let rows = matrix(&world, LATHE_POSTS);
    assert_law(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_below_r_opens_with_a_rapid_on_every_post() {
    let mill = mill_world(STOCK_TOP - 5.0);
    let rows = matrix(&mill, MILL_POSTS);
    assert_law(&rows);
    let lathe = lathe_world(STOCK_TOP - 5.0);
    let rows = matrix(&lathe, LATHE_POSTS);
    assert_law(&rows);
}

#[test]
fn the_clearance_over_r_control_keeps_the_generators_own_approach() {
    let world = mill_world(STOCK_TOP + 10.0);
    let rows = matrix(&world, &["centroid-mill", "fanuc", "haas"]);
    assert_law(&rows);
    // Above R the fix must not touch the chain the generator states itself:
    // the posted program carries the tool to the clearance height and down
    // to the R plane - the real approach of this case, heights the at-R
    // programs never post. The chain itself (the first move is the
    // generator's own rapid from the clearance down to the R plane, no
    // seed rapid prepended) is pinned move for move by the motion tests in
    // crates/motion/src/drilling/tests_opening_rapid.rs.
    for (stem, row) in &rows {
        let program = match row {
            Ok((program, _)) => program,
            Err(e) => panic!("{stem}: the control post must run the job, it refused: {e}"),
        };
        assert!(
            moves_z_to(program, STOCK_TOP + 10.0),
            "{stem}: above R the posted program never carries the tool to the clearance \
             height - the generator's own approach is not kept (#9651)"
        );
        assert!(
            moves_z_to(program, STOCK_TOP),
            "{stem}: above R the posted program never carries the tool down to the R plane \
             - the generator's own approach is not kept (#9651)"
        );
    }
}

/// #9651 rework decision, point 3: the job of the issue with the deep-hole
/// group set. Every post the issue names must WRITE it - a refusal can no
/// longer turn this test green - and the job it writes must open with a
/// rapid over the hole, never a feed out of the tool-change position. On
/// `main` the chain has no opening rapid and this test is red for each of
/// the six.
#[test]
fn the_deep_hole_group_job_is_written_with_a_rapid_first_by_every_post_the_issue_names() {
    let stream = issue_stream();
    assert!(
        !stream.contains("CYCLE"),
        "the dump passed a canned-cycle record to the posts; the group chain must travel as plain moves"
    );
    // One pass collects every post's verdict, so a red run on `main` names
    // each of the six instead of stopping at the first.
    let mut bad: Vec<String> = Vec::new();
    for stem in MUST_WRITE {
        match run_issue_post(stem, &stream) {
            Err(e) => bad.push(format!("{stem}: the post the issue names must write the job, it refused: {e}")),
            Ok((program, warnings)) => match first_motion(&program) {
                Some(line) if !opens_with_a_rapid(&line) => bad.push(format!(
                    "{stem}: the first motion of the group job is a feed, not a rapid (#690, #9651): \
                     {line} (warnings: {warnings:?})"
                )),
                Some(_) => {}
                None => bad.push(format!("{stem}: the post wrote no motion line:\n{program}")),
            },
        }
    }
    assert!(bad.is_empty(), "the posts the issue names must write the job with a rapid first:\n{}", bad.join("\n"));
}

/// #9651 rework decision, point 4: a job a user can post through the app's
/// own path - the group set, R 2 mm over the part's top, the clearance
/// 1 mm over it (over the stock top, so nothing is held). The post must
/// run, write its file, and open with the rapid.
#[test]
fn the_postable_grouped_deep_hole_opens_with_a_rapid_through_the_app_path() {
    let world = postable_world();
    let path = std::env::temp_dir().join(format!("camcraft_drill_9651_postable_{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = posting::post_setup(&world, &path).expect("the job a user can post must post");
    assert!(path.exists(), "the posted file is written");
    let _ = std::fs::remove_file(&path);
    let line = first_motion(&posted.program).expect("the posted job carries a motion line");
    assert!(
        opens_with_a_rapid(&line),
        "the first motion of the postable group job is a feed, not a rapid (#690, #9651): {line}"
    );
}