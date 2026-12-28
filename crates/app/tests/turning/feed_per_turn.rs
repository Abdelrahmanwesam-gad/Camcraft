//! #9631: a new turning operation feeds what its insert states for one
//! turn. A new Facing took the fixed start values (1200 and 300 mm/min),
//! and the lathe posts divided them by the speed of the insert: F0.6 where
//! it states 0.15. Each turning kind is made here as a new operation on a
//! shipped example (its geometry and heights, no feed named), and the F
//! words are read in the text of Tormach Lathe and of Fanuc Lathe.
//!
//! Gate map (M4.4): covers app::turn_feed (the start feeds, the note),
//! app::operation::seed (seed_for_tool), app::commands
//! (CreateOperation::with_params_patch, EditOperationLinks,
//! SetWorkMaterial, PasteOperation), app::chip_pair (the note at the gate).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, DeleteOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, PasteOperation, SetUnits,
    SetWorkMaterial,
};
use camcraft_app::cutting_turn;
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::model;
use camcraft_app::operation::{seed_for_tool, seed_params, OpParams};
use camcraft_app::post::{cnc, engine};
use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, TurningData, WorkMaterial};
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use camcraft_app::{posting, project, setup};

const FANUC: &str = include_str!("../../../../assets/posts/fanuc-lathe.cps");
const TORMACH: &str = include_str!("../../../../assets/posts/tormach-lathe.cps");

/// Each turning kind: its shipped example and the operation there.
const KINDS: [(&str, &str); 12] = [
    ("cone-thread", "facing"),
    ("cone-thread", "profile_rough"),
    ("cone-thread", "profile_finish"),
    ("groove-part-off", "groove_rough"),
    ("groove-part-off", "groove_finish"),
    ("groove-part-off", "part"),
    ("contour-finishes", "chamfering"),
    ("contour-finishes", "multi_pass_turning"),
    ("taper-finish", "taper_turning"),
    ("bushing", "form_turning"),
    ("bushing", "boring_turning"),
    ("cone-thread", "threading"),
];

fn machine(spindle_max: f64) -> Machine {
    Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(spindle_max),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    }
}

/// The kind word and the fields of `op`'s parameters, as the file writes them.
fn fields(op: &Operation) -> (String, Value) {
    let all = project::params_to_json(&op.params);
    let (kind, v) = all.as_object().and_then(|m| m.iter().next()).expect("a tagged kind");
    (kind.clone(), v.clone())
}

fn op_named(world: &World, name: &str) -> Operation {
    model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).expect("operation")
}

/// The example up to its operation of `kind`, and that operation (taken out).
fn example(case: &str, kind: &str) -> (World, History, Operation) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../examples/catalog/turning/{case}/{case}.camproj"));
    let world = new_world();
    project::open(&world, &std::fs::read_to_string(path).expect("example")).expect("opens");
    let ops: Vec<String> = setup::operation_order(&world).into_iter().map(|(n, _)| n).collect();
    let at = ops.iter().position(|n| fields(&op_named(&world, n)).0 == kind).unwrap_or_else(|| panic!("{case} has a {kind}"));
    let op = op_named(&world, &ops[at]);
    let mut h = History::default();
    for name in ops[at..].iter().rev() {
        h.execute(&world, DeleteOperation::new(&world, name).expect("delete"));
    }
    (world, h, op)
}

/// The tool of `op`, as `change` states it, in the document as INS.
fn with_insert(world: &World, h: &mut History, op: &Operation, change: impl FnOnce(&mut Tool)) -> Tool {
    let mut tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)).expect("its tool");
    tool.cutting.clear();
    change(&mut tool);
    h.execute(world, AddTool::new(world, "INS", tool.clone()).expect("insert"));
    tool
}

/// A new operation NEW of the kind of `op` with INS: the start values, and
/// `op`'s own fields over them but for the feeds. The road of MCP
/// `add_operation` and of the ribbon.
fn new_like(world: &World, h: &mut History, op: &Operation, tool: &Tool, more: &Value) {
    let mut params = seed_params(op.params.kind().ordinal());
    seed_for_tool(world, &mut params, tool);
    create(world, h, op, params, more).expect("create");
    h.execute(world, GenerateOperation::new(world, "NEW").expect("generate"));
}

/// NEW from the start values `params`, with `op`'s own fields but for the feeds.
fn create(world: &World, h: &mut History, op: &Operation, params: OpParams, more: &Value) -> Result<(), CommandError> {
    let mut patch = fields(op).1;
    let map = patch.as_object_mut().expect("fields");
    map.remove("feed");
    map.remove("plunge_feed");
    map.extend(more.as_object().expect("more fields").clone());
    h.execute(world, CreateOperation::with_params_patch(world, "NEW", "INS", op.src.clone(), params, Some(&patch))?);
    Ok(())
}

/// The section of NEW, the last one, in the text of a lathe post.
fn section(world: &World, cps: &str, machine: &Machine) -> String {
    let records = posting::stream_records(world).expect("each operation has a path");
    let machine = posting::machine_value_for(&("lathe.mch".into(), Some(machine.clone())));
    let out = engine::run_with(cps, &machine, &cnc::serialize(&records), &posting::program_options(world)).expect("posts");
    let at = out.program.rfind("G96 ").or_else(|| out.program.rfind("G97 S")).unwrap_or_else(|| panic!("{:?} {}", out.warnings, out.program));
    out.program[at..].to_owned()
}

/// The F words of `text`, in order, each value one time.
fn f_words(text: &str) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for v in text.split_whitespace().filter_map(|w| w.strip_prefix('F')?.parse().ok()) {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

fn stated(rpm: f64, per_turn: f64) -> impl FnOnce(&mut Tool) {
    move |t| {
        t.rpm = rpm;
        t.feed = per_turn * rpm;
        t.turning = Some(TurningData { vc: 150.0, feed_per_rev: per_turn, max_rpm: Some(3000.0) });
    }
}

#[test]
fn each_new_turning_kind_posts_the_feed_per_turn_of_its_insert() {
    let mut wrong = Vec::new();
    for (case, kind) in KINDS {
        for (what, cps) in [("Tormach Lathe", TORMACH), ("Fanuc Lathe", FANUC)] {
            let (world, mut h, op) = example(case, kind);
            let tool = with_insert(&world, &mut h, &op, stated(2000.0, 0.15));
            new_like(&world, &mut h, &op, &tool, &json!({}));
            let text = section(&world, cps, &machine(12000.0));
            let f = f_words(&text);
            println!("{kind} | {what} | {f:?}");
            let most = f.iter().copied().fold(0.0, f64::max);
            // The lead of a thread is its feed.
            let ok = if kind == "threading" { true } else { f.contains(&0.15) && most <= 0.15 && f.iter().all(|v| [0.15, 0.075].contains(v)) };
            if !ok {
                wrong.push(format!("{kind}, {what}: F {f:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "the insert states F0.15:\n{}", wrong.join("\n"));
}
