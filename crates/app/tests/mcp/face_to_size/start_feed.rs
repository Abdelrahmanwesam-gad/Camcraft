//! #9884: the start feed of a new milling operation. The four cases of the issue (no material, a row for
//! the material, no row for it, a tool with no usable feed) by the MCP door and by the door of the window,
//! and what the operation says where its tool states no feed.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds (finding), app::chip_pair, app::mcp (add_operation).

use camcraft_app::commands::{AddTool, ChangeTool, EditOperationLinks, EditOperationParams, GenerateOperation, LoadMachine};
use camcraft_app::machine::Machine;
use camcraft_app::mcp::{LiveGate, LiveOptions, answer_live_with};
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::{KindInfo, seed_params};
use camcraft_app::schema::ToolDef;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, cutting, model, posting, project};
use flecs_ecs::core::EntityViewGet;
use serde_json::json;

use super::new_operations::{Doc, STEEL, index, tool};

/// A name, the material of the stock, the feed of the tool, and the feeds that run.
type Case = (&'static str, Option<WorkMaterial>, f64, (f64, f64));

const CASES: [Case; 6] = [
    ("no material", None, 600.0, (600.0, 150.0)),
    ("a row for the material", STEEL, 600.0, (410.0, 102.0)),
    ("no row for the material", Some(WorkMaterial::Brass), 600.0, (600.0, 150.0)),
    ("a tool without a feed", None, 0.0, (1200.0, 300.0)),
    ("a tool with a feed that is no number", None, f64::NAN, (1200.0, 300.0)),
    ("a tool with a high feed", None, 2500.0, (1200.0, 300.0)),
];

/// A tool that the kind `label` takes, with the feed `feed` and a row of F410 for mild steel.
fn for_kind(label: &str, feed: f64) -> Tool {
    let own = tool(4000.0, feed, &[(4000.0, 410.0)]);
    let shape = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect(name);
    let of = match label {
        "Slot Undercut" => catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == camcraft_app::tools::ToolKind::TSlot).expect("a T-slot cutter"),
        "2D Chamfer" | "V-Carve" | "Engrave" | "Deburr" | "Multi-Axis Deburr" => shape("CM-0600-90"),
        _ => return own,
    };
    Tool { rpm: own.rpm, feed: own.feed, cutting: own.cutting, tool_material: own.tool_material, ..of }
}

/// A row can give more than the start value, and it leaves that number stored. A tool without a row for the
/// material gives 1200 at most then, and the operation says the truth where a tool states no feed. A given
/// feed, and an operation without the mark (a file of before), are not touched.
#[test]
fn only_a_row_of_the_material_gives_more_than_the_start_value() {
    let brass = |feed: f64| Tool { cutting: vec![CuttingRow::plain(Some(WorkMaterial::Brass), 4000.0, 2500.0)], ..tool(4000.0, feed, &[]) };
    let high = |label: &str| {
        let mut d = Doc::new(brass(600.0), Some(WorkMaterial::Brass));
        d.add(index(label)).expect("an operation");
        assert_eq!((pair(&d.op().0.params), pair(&d.op().1.params)), (Some((2500.0, 300.0)), Some((2500.0, 300.0))), "{label}: the row");
        d
    };
    let mount = |d: &mut Doc, feed: f64| {
        d.h.execute(&d.w, AddTool::new(&d.w, "N", tool(4000.0, feed.max(1.0), &[])).expect("tool"));
        d.h.execute(&d.w, EditOperationLinks::new(&d.w, "Op", Some("N"), None).expect("another tool"));
        model::find_by_name(&d.w, "N").expect("N").entity_view(&d.w).get::<&mut ToolDef>(|t| t.tool.feed = feed);
    };
    let note = |d: &Doc| chip_pair::warning_texts(&d.w, None).into_iter().find(|t| t.contains("states no feed"));
    for (label, feed, want, says) in [
        ("2D Pocket", 2500.0, (1200.0, 300.0), None),
        ("2D Pocket", 600.0, (600.0, 150.0), None),
        ("2D Pocket", 0.0, (1200.0, 300.0), Some("so the start values run: F1200, and F300 to plunge")),
        // A Face stays as #9636 has it.
        ("Face", 2500.0, (2500.0, 300.0), None),
        ("Face", 0.0, (2500.0, 300.0), Some("so the stored feed runs: F2500, and F300 to plunge")),
    ] {
        let mut d = high(label);
        mount(&mut d, feed);
        assert_eq!((pair(&d.op().0.params), pair(&d.op().1.params)), (Some((2500.0, 300.0)), Some(want)), "{label} F{feed}");
        assert_eq!(note(&d).is_some(), says.is_some(), "{label} F{feed}");
        assert!(says.is_none_or(|s| note(&d).is_some_and(|n| n.contains(s))), "{label} F{feed}: {:?}", note(&d));
    }
    // A given feed, with each tool.
    for feed in [2500.0, 600.0, 0.0] {
        let mut d = high("2D Pocket");
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 3000.0, "plunge_feed": 500.0 })).expect("given"));
        mount(&mut d, feed);
        assert_eq!((pair(&d.op().1.params), d.op().2), (Some((3000.0, 500.0)), OpenFeeds::default()), "given, F{feed}");
    }
    // An operation of a file of before has no mark.
    let mut d = high("2D Pocket");
    let e = model::find_by_name(&d.w, "Op").expect("Op");
    open_feeds::set(&d.w, &e, OpenFeeds::default());
    mount(&mut d, 2500.0);
    let w = new_world();
    project::open(&w, &project::save_text(&d.w).expect("save")).expect("open");
    let e = model::find_by_name(&w, "Op").expect("Op");
    assert_eq!(model::operation_of(&w, &e).and_then(|op| pair(&op.params)), Some((2500.0, 300.0)), "a file of before");
}

/// `add_operation` of an agent gives the same numbers as the window.
#[test]
fn add_operation_gives_the_numbers_of_the_window() {
    let mut made = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate().filter(|(i, _)| open_feeds::takes(&seed_params(*i))) {
        for (case, material, feed, want) in CASES {
            let mut d = Doc::new(for_kind(info.label, feed), material);
            if d.add(i).is_none() {
                continue;
            }
            let window = d.op();
            assert!(d.h.undo(&d.w));
            let args = json!({ "kind": info.label, "tool": "T", "source": "stock", "name": "Op" });
            let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "add_operation", "arguments": args.clone() } });
            let options = LiveOptions { gate: LiveGate::allow_once("add_operation", args), ..Default::default() };
            let answer = answer_live_with(&d.w, &mut d.h, None, &request.to_string(), &options).reply.unwrap_or_default();
            assert!(!answer.contains("\"isError\":true"), "{}: {case}: {answer}", info.label);
            let agent = d.op();
            assert_eq!((pair(&agent.1.params), agent.2, pair(&agent.0.params)), (Some(want), window.2, pair(&window.0.params)), "{}: {case}", info.label);
            made.push(info.label);
        }
    }
    assert!(made.len() >= 14 * CASES.len(), "{made:?}");
}

/// The operation says that its tool states no feed, and which start values run. It
/// is a note: it holds no post. A tool with a feed, and a given feed, have no note.
#[test]
fn the_operation_says_that_its_tool_states_no_feed() {
    let note = |d: &Doc| chip_pair::warning_texts(&d.w, None).into_iter().filter(|t| t.contains("states no feed")).collect::<Vec<_>>();
    let start = "so the start values run: F1200, and F300 to plunge - state the feed of the tool";
    for (kind, feed, want) in [
        ("2D Pocket", 0.0, Some(format!("Op: tool T states no feed, {start}"))),
        ("2D Pocket", f64::INFINITY, Some(format!("Op: tool T states no feed, {start}"))),
        ("2D Pocket", 2.0, None),
        ("Face", 0.0, Some(format!("Op: tool T states no feed, {start}"))),
        ("Face", 1.9, None),
    ] {
        let mut d = Doc::new(tool(4000.0, feed, &[]), None);
        d.add(index(kind)).expect(kind);
        assert_eq!(note(&d), want.clone().into_iter().collect::<Vec<_>>(), "{kind} F{feed}");
        assert!(chip_pair::problems(&d.w).is_empty(), "{kind} F{feed}: a note holds no post");
        if want.is_some() {
            // The tool states one: the operation follows, and the note goes.
            d.h.execute(&d.w, ChangeTool::new(&d.w, "T", tool(4000.0, 400.0, &[])).expect("tool"));
            assert_eq!((pair(&d.op().1.params), note(&d).len()), (Some((400.0, 100.0)), 0), "{kind}");
            assert!(d.h.undo(&d.w));
            let given = json!({ "feed": 555.0 });
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &given).expect("given"));
            // A quarter of the given feed; a Face stays as #9636 has it.
            let plunges = if kind == "Face" { "so it plunges at F300" } else { "so it plunges at F138" };
            assert!(note(&d)[0].contains(plunges), "{:?}", note(&d));
            let given = json!({ "plunge_feed": 55.0 });
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &given).expect("given"));
            assert_eq!((note(&d).len(), d.op().2), (0, OpenFeeds::default()), "{kind}");
        }
    }
}

/// The note and a chip load over the table stand together, and the higher factor decides: a warning up to
/// two times the limit of the table, and no post above it.
#[test]
fn the_note_stands_beside_a_chip_load_and_frees_no_post() {
    for (rpm, held) in [(2000.0, false), (1000.0, true)] {
        let mut d = Doc::new(tool(rpm, 0.0, &[]), STEEL);
        d.add(index("2D Pocket")).expect("pocket");
        let (warns, holds) = (chip_pair::warning_texts(&d.w, None), chip_pair::problems(&d.w));
        let (said, other) = if held { (holds, warns) } else { (warns, holds) };
        assert!(other.is_empty(), "S{rpm}: {other:?}");
        assert!(said.len() == 1 && said[0].contains("feed 1200 at") && said[0].contains("states no feed"), "S{rpm}: {said:?}");
    }
}

/// The power estimate reads one feed of the operation. A ramp feed that the user gave cuts at more than the
/// feed of the tool, so the estimate reads that one, and never more than the stored feed.
#[test]
fn a_check_of_one_feed_reads_the_highest_that_cuts() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), None);
    d.add(index("2D Pocket")).expect("pocket");
    let e = model::find_by_name(&d.w, "Op").expect("Op");
    let mut reads = |ramp: Option<f64>| {
        if let Some(feed) = ramp {
            let edit = json!({ "links": { "approach": { "ramp_feed": feed } } });
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &edit).expect("ramp"));
        }
        let (_, runs, open) = d.op();
        assert_eq!((pair(&runs.params), open), (Some((400.0, 100.0)), OpenFeeds::BOTH));
        pair(&open_feeds::for_one_feed(&d.w, &e, &runs)).expect("feeds").0
    };
    assert_eq!([None, Some(200.0), Some(900.0), Some(5000.0)].map(&mut reads), [400.0, 400.0, 900.0, 1200.0]);
    // A given cutting feed is the one that is read, as before.
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 500.0 })).expect("given"));
    assert_eq!(pair(&open_feeds::for_one_feed(&d.w, &e, &d.op().1)).expect("feeds").0, 500.0);
}

/// A machine that is too weak for the stored feed, and strong enough for the feed of the tool: the post is
/// refused while a given ramp feed still cuts at the stored one, as with given feeds.
#[test]
fn a_given_ramp_feed_keeps_the_power_refusal() {
    let weak = |kw: f64| Machine { model: "Weak".into(), spindle_power: Some(kw), ..Default::default() };
    let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    for (edit, refused) in [
        (json!({}), false),
        (json!({ "links": { "approach": { "ramp_feed": 1200.0 } } }), true),
        (json!({ "feed": 1200.0 }), true),
    ] {
        let mut d = Doc::new(tool(4000.0, 400.0, &[]), STEEL);
        d.add(index("2D Pocket")).expect("pocket");
        let heights = json!({ "top_z": depth(0.0), "bottom_z": depth(-2.0) });
        for patch in [heights, edit.clone()] {
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &patch).expect("edit"));
        }
        let kw = |feed: f64| {
            let mut p = d.op().1.params;
            open_feeds::put(&mut p, (feed, 100.0));
            cutting::power_of_rpm(&p, &d.tool(), WorkMaterial::MildSteel, 4000.0).expect("an estimate").kw
        };
        let limit = 0.5 * (kw(400.0) + kw(1200.0));
        d.h.execute(&d.w, LoadMachine::new(&d.w, "weak.mch".into(), Some(weak(limit))).expect("machine"));
        d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
        let problems = posting::verification_report(&d.w).problems.join(" / ");
        assert_eq!(problems.contains("Op: spindle power estimated"), refused, "{edit}: {problems}");
    }
}

/// A tool that states a feed over zero runs it, and never less than F2. No small step of the feed makes the
/// operation run the start value, and the operation says where the limit acts.
#[test]
fn a_slow_tool_never_runs_the_start_value() {
    let says = "Op: tool T states F1, and the lowest feed that runs is F2, so it runs: F2, and F1 to plunge - state a higher feed of the tool";
    for (feed, want, note) in [(0.01, (2.0, 1.0), true), (1.0, (2.0, 1.0), true), (1.999, (2.0, 1.0), true), (2.0, (2.0, 1.0), false), (2.001, (2.001, 1.0), false), (5.0, (5.0, 1.0), false)] {
        let mut d = Doc::new(tool(4000.0, feed, &[]), None);
        d.add(index("2D Pocket")).expect("pocket");
        assert_eq!(pair(&d.op().1.params), Some(want), "F{feed}");
        let notes = chip_pair::warning_texts(&d.w, None);
        assert_eq!(notes.len(), usize::from(note), "F{feed}: {notes:?}");
        assert!(feed != 1.0 || notes[0] == says, "{notes:?}");
    }
    // A row for the material keeps its own number, before and after the operation is made.
    for before in [true, false] {
        let slow = |feed: f64| tool(4000.0, 600.0, &[(2000.0, feed)]);
        let mut d = Doc::new(if before { slow(0.5) } else { tool(4000.0, 600.0, &[]) }, STEEL);
        d.add(index("2D Pocket")).expect("pocket");
        d.h.execute(&d.w, ChangeTool::new(&d.w, "T", slow(0.5)).expect("the row"));
        assert_eq!(pair(&d.op().1.params), Some((0.5, 0.5)), "the row first: {before}");
    }
}

/// A row of a slow tool gives its own cutting feed, and the plunge feed is never over the feed that runs:
/// a quarter of it, or the feed itself where the row is too low to hold the operation.
#[test]
fn a_slow_row_never_plunges_at_the_start_value() {
    for (row, want, says) in [(5.0, (5.0, 1.0), false), (2.0, (2.0, 1.0), false), (1.0, (1.0, 1.0), true)] {
        // With each general feed of the tool: the row speaks.
        for general in [600.0, 1.0] {
            let mut d = Doc::new(tool(4000.0, general, &[(2000.0, row)]), STEEL);
            d.add(index("2D Pocket")).expect("pocket");
            assert_eq!(pair(&d.op().1.params), Some(want), "row F{row}, tool F{general}");
            let e = model::find_by_name(&d.w, "Op").expect("Op");
            let phrase = chip_pair::of_entity(&d.w, &e).map(|f| f.phrase).unwrap_or_default();
            let words = format!("the row of tool T for Mild steel states F{row:.0}, under F2, so it runs: F{:.0}, and F{:.0} to plunge", want.0, want.1);
            assert_eq!(phrase, if says { words } else { String::new() }, "row F{row}, tool F{general}");
        }
    }
    // A given cutting feed, and no feed of the tool: the plunge feed is not over it.
    let mut d = Doc::new(tool(4000.0, 0.0, &[]), None);
    d.add(index("2D Pocket")).expect("pocket");
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 50.0 })).expect("given"));
    assert_eq!(pair(&d.op().1.params), Some((50.0, 12.0)));
    let e = model::find_by_name(&d.w, "Op").expect("Op");
    let phrase = chip_pair::of_entity(&d.w, &e).expect("the note").phrase;
    assert!(phrase == "tool T states no feed, so it plunges at F12", "{phrase}");
}

/// Three programs that a machine could not run at the start values run at the feed of a slow tool: two over
/// the feed of an axis, one over the power of the spindle and the chip load of the table. The checks did not
/// move: the same operation with a given F1200 is refused with the same words.
#[test]
fn a_slow_tool_posts_where_the_start_value_is_refused() {
    let axis = |name: &str| camcraft_app::machine::AxisLimits { name: name.into(), feed: Some(500.0), ..Default::default() };
    let slow = || Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: Some(2500.0), axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
    let weak = || Machine { model: "P".into(), kind: Some("mill".into()), spindle_max: Some(20_000.0), spindle_power: Some(0.05), ..Default::default() };
    let brass = Some(WorkMaterial::Brass);
    let row = |feed: f64| vec![CuttingRow::plain(brass, 1000.0, feed)];
    let over = "Y tops out at 500";
    // The kind, the flutes, the general speed and feed, the rows, the material, the machine, the speed and
    // the feeds that run, and the words at F1200.
    for (kind, flutes, (rpm, feed), rows, material, machine, runs, words) in [
        ("2D Offset", 4, (8000.0, 5.0), vec![], None, slow(), (2500.0, 5.0, 1.0), vec![over]),
        ("2D Offset", 2, (8000.0, 5.0), vec![], None, slow(), (2500.0, 5.0, 1.0), vec![over]),
        ("2D Pocket", 4, (4000.0, 800.0), row(4.0), brass, weak(), (1000.0, 4.0, 1.0), vec!["spindle power estimated", "above the machine's 0.05 kW", "over the 0.1000 that the table allows for Brass (x3.00)"]),
    ] {
        let mut d = Doc::new(tool(4000.0, 800.0, &[]), material);
        d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(machine)).expect("machine"));
        // The operation is there before the tool gets its slow feed, so its stored feed is the start value.
        d.add(index(kind)).expect(kind);
        d.h.execute(&d.w, ChangeTool::new(&d.w, "T", Tool { rpm, feed, flutes: Some(flutes), cutting: rows, ..d.tool() }).expect("tool"));
        assert_eq!(pair(&d.op().0.params), Some((1200.0, 300.0)), "{kind}");
        let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "top_z": depth(0.0), "bottom_z": depth(-1.0) })).expect("heights"));
        let at = format!("{kind}, {flutes} flutes, F{feed}");
        let now = |d: &Doc| {
            let op = d.op().1;
            let (feed, plunge) = pair(&op.params).expect("feeds");
            (posting::posted_rpm_in(&d.w, &op, &d.tool()), feed, plunge)
        };
        let said = |d: &mut Doc| {
            d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
            posting::post_setup_unwritten(&d.w).map(|p| p.program).map_err(|e| e.to_string())
        };
        assert_eq!(now(&d), runs, "{at}");
        let program = said(&mut d).expect("it posts");
        assert!(program.contains(&format!("F{:.0}.", runs.1)) && !program.contains("F1200"), "{at}: {program}");
        assert_eq!(chip_pair::warning_texts(&d.w, None), Vec::<String>::new(), "{at}: no note is left");
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 1200.0 })).expect("given"));
        let refused = said(&mut d).expect_err("F1200 is refused");
        assert!(words.iter().all(|w| refused.contains(w)), "{at}: {refused}");
    }
}
