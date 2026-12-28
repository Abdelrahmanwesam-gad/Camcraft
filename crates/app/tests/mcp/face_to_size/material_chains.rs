//! #9636, #9696: a feed that nobody gave follows the material of the stock in
//! each chain of changes: over a material without a row, after an edit of the
//! tool's row, and on another tool. A given feed stays. The programs are posted
//! with Fanuc.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::start_feeds, app::cutting_rows (reseeded_params), app::commands
//! (ChangeTool, SetStockMaterial, SetWorkMaterial, EditOperationLinks).

use serde_json::{json, Value};

use camcraft_app::commands::{AddTool, ChangeTool, EditOperationLinks, FaceToSize, FaceToSizeSpec, History, SetStockMaterial};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::{job, tmp_dir, Client, CUTTER};

/// S4000 F400, mild steel S2000 F150, stainless S1500 F80. No row for brass.
fn mill(c: &mut Client, name: &str, mild: f64) {
    c.ok("add_tool", json!({ "catalog": CUTTER, "name": name }));
    c.ok("edit_tool", rows(name, mild));
}

fn rows(name: &str, mild: f64) -> Value {
    json!({ "name": name, "patch": { "rpm": 4000.0, "feed": 400.0, "cutting_data": [
        { "material": "unknown", "rpm": 4000.0, "feed": 400.0 },
        { "material": "mild_steel", "rpm": 2000.0, "feed": mild },
        { "material": "stainless_304", "rpm": 1500.0, "feed": 80.0 },
    ] } })
}

/// A client with the mill and a block of mild steel.
fn in_mild_steel() -> Client {
    let mut c = Client::new();
    mill(&mut c, CUTTER, 150.0);
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    to(&mut c, "mild_steel");
    c
}

fn to(c: &mut Client, material: &str) {
    c.ok("set_stock_material", json!({ "material": material }));
}

/// A face to size on the block, with the feeds that `given` states.
fn face(c: &mut Client, given: Value) {
    let mut stated = job();
    let o = stated.as_object_mut().expect("the job is an object");
    for key in ["feed", "plunge_feed", "stock"] {
        o.remove(key);
    }
    o.insert("top_z".into(), json!(20.0));
    o.insert("final_z".into(), json!(19.0));
    o.extend(given.as_object().expect("feeds").clone());
    c.ok("face_to_size", stated);
}

/// The S and F words of the program, each one time.
fn posted(c: &mut Client, tag: &str) -> Vec<String> {
    c.ok("generate", json!({}));
    let dir = tmp_dir(tag);
    let out = dir.join("chain.nc");
    c.ok("post", json!({ "output": out.display().to_string(), "post": "Fanuc" }));
    let nc = std::fs::read_to_string(&out).expect("posted file");
    let _ = std::fs::remove_dir_all(&dir);
    let mut words: Vec<String> = Vec::new();
    for w in nc.split_whitespace() {
        let word = w.strip_prefix(['S', 'F']).is_some_and(|n| n.trim_end_matches('.').parse::<f64>().is_ok());
        if word && !words.iter().any(|x| x == w) {
            words.push(w.to_owned());
        }
    }
    words
}

#[test]
fn a_feed_that_nobody_gave_follows_over_a_material_without_a_row() {
    let mut c = in_mild_steel();
    face(&mut c, json!({}));
    assert_eq!(posted(&mut c, "mild"), ["S2000", "F37.", "F150."]);
    to(&mut c, "brass");
    assert_eq!(posted(&mut c, "brass"), ["S4000", "F37.", "F150."]);
    to(&mut c, "stainless_304");
    assert_eq!(posted(&mut c, "stainless"), ["S1500", "F20.", "F80."]);
}

#[test]
fn the_same_after_an_edit_of_the_row_and_on_another_tool() {
    for mild in [170.0, 130.0] {
        let mut c = in_mild_steel();
        face(&mut c, json!({}));
        c.ok("edit_tool", rows(CUTTER, mild));
        assert_eq!(posted(&mut c, "edited"), ["S2000".to_owned(), format!("F{}.", (mild / 4.0).floor()), format!("F{mild}.")], "the edit takes it along");
        c.ok("undo", json!({})); // the paths
        c.ok("undo", json!({}));
        assert_eq!(posted(&mut c, "undone"), ["S2000", "F37.", "F150."], "in one undo step");
        c.ok("undo", json!({}));
        c.ok("edit_tool", rows(CUTTER, mild));
        to(&mut c, "brass");
        to(&mut c, "stainless_304");
        assert_eq!(posted(&mut c, "chain"), ["S1500", "F20.", "F80."], "{mild}");
    }
    // An edit while the block is brass: 150 is then no number of the tool.
    let mut c = in_mild_steel();
    face(&mut c, json!({}));
    to(&mut c, "brass");
    c.ok("edit_tool", rows(CUTTER, 170.0));
    to(&mut c, "stainless_304");
    assert_eq!(posted(&mut c, "late"), ["S1500", "F20.", "F80."]);
    // Another tool, whose rows do not have the 150 of the first one.
    let mut c = in_mild_steel();
    mill(&mut c, "OTHER", 90.0);
    face(&mut c, json!({ "name": "F" }));
    to(&mut c, "brass");
    c.ok("set_tool", json!({ "operation": "F", "tool": "OTHER" }));
    to(&mut c, "stainless_304");
    assert_eq!(posted(&mut c, "other"), ["S1500", "F20.", "F80."]);
}

#[test]
fn a_given_feed_stays_in_the_same_chain() {
    let mut c = in_mild_steel();
    face(&mut c, json!({ "feed": 210.0, "plunge_feed": 55.0 }));
    for material in ["brass", "stainless_304", "mild_steel"] {
        c.ok("edit_tool", rows(CUTTER, 170.0 + material.len() as f64));
        to(&mut c, material);
        assert_eq!(posted(&mut c, "given")[1..], ["F55.", "F210."], "{material}");
    }
    // The plunge feed alone: a quarter of the row, below the given feed.
    let mut c = in_mild_steel();
    face(&mut c, json!({ "feed": 210.0 }));
    to(&mut c, "stainless_304");
    assert_eq!(posted(&mut c, "half"), ["S1500", "F20.", "F210."]);
}

/// #9696: the same chain for a new operation of `add_operation`.
#[test]
fn each_new_operation_follows_over_a_material_without_a_row() {
    let depth = json!({ "bottom_z": { "reference": "top_of_stock", "offset": -3.0 }, "top_z": { "reference": "top_of_stock", "offset": 0.0 } });
    for (kind, params) in [
        ("Face", json!({ "cut_z": { "reference": "top_of_stock", "offset": -1.0 } })),
        ("2D Pocket", depth.clone()),
        ("2D Contour", depth),
    ] {
        let mut c = in_mild_steel();
        c.ok("add_operation", json!({ "kind": kind, "tool": CUTTER, "source": "stock", "name": "OP", "params": params }));
        to(&mut c, "brass");
        to(&mut c, "stainless_304");
        let words = posted(&mut c, "kind");
        println!("{kind}: {words:?}");
        let feeds: Vec<f64> = words.iter().filter_map(|w| w.strip_prefix('F')?.trim_end_matches('.').parse().ok()).collect();
        assert_eq!(words[0], "S1500", "{kind}");
        assert!(feeds.contains(&80.0) && feeds.iter().all(|f| *f == 80.0 || *f == 20.0), "{kind}: {words:?}");
    }
}

/// A small generator of numbers, the same in each run.
struct Dice(u64);

impl Dice {
    fn of(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

const MATERIALS: [WorkMaterial; 5] =
    [WorkMaterial::MildSteel, WorkMaterial::Brass, WorkMaterial::Stainless304, WorkMaterial::Aluminium6061, WorkMaterial::GreyCastIron];

/// A tool with a row for some of the materials. Its feeds are even numbers, and a given one is odd.
fn random_tool(dice: &mut Dice) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == CUTTER).map(|(_, t)| t).expect("catalog");
    let mut feed = || 2.0 * (10 + dice.of(700)) as f64;
    let general = feed();
    let mut cutting = vec![CuttingRow::plain(None, 4000.0, general)];
    for m in MATERIALS {
        let f = feed();
        if f as usize % 3 > 0 {
            cutting.push(CuttingRow::plain(Some(m), 2000.0, f));
        }
    }
    Tool { rpm: 4000.0, feed: general, cutting, ..base }
}

fn tool(world: &World, name: &str) -> Tool {
    model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e)).expect("tool")
}

fn feeds(world: &World) -> (f64, f64) {
    let op = model::find_by_name(world, "F").and_then(|e| model::operation_of(world, &e)).expect("the Face");
    let OpParams::Face { feed, plunge_feed, .. } = op.params else { panic!("a Face") };
    (feed, plunge_feed)
}

/// The row of `t` that names `m`.
fn row(t: &Tool, m: Option<WorkMaterial>) -> Option<f64> {
    t.cutting.iter().find(|r| m.is_some() && r.material == m).map(|r| r.feed)
}

#[test]
fn no_chain_feeds_faster_than_before_or_than_the_tool_states() {
    let mut dice = Dice(9696);
    let mut above_main = 0;
    for chain in 0..300 {
        let world = new_world();
        let mut h = History::default();
        for name in ["A", "B"] {
            h.execute(&world, AddTool::new(&world, name, random_tool(&mut dice)).expect("tool"));
        }
        let given = (dice.of(3) == 0).then(|| (2 * (20 + dice.of(300)) + 1) as f64);
        let spec = FaceToSizeSpec::new(Some("F".into()), "A".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, given, None);
        h.execute(&world, FaceToSize::new(&world, &spec).expect("face to size"));
        // The rule of before: 1200 at first; the row of the material when the feed is 1200, or the row before.
        let (mut main, mut material, mut on) = (given.unwrap_or(1200.0), None, "A");
        // The last number that a tool gave for the material in force.
        let mut last = tool(&world, "A").feed;
        let mut said = format!("chain {chain}, given {given:?}");
        let mut states = vec![feeds(&world)];
        for _ in 0..6 {
            match dice.of(6) {
                0..=3 => {
                    let to = MATERIALS[dice.of(5)];
                    let Ok(cmd) = SetStockMaterial::new(&world, Some(to)) else { continue };
                    let t = tool(&world, on);
                    h.execute(&world, cmd);
                    if let Some(r) = row(&t, Some(to)) {
                        if main == 1200.0 || main == row(&t, material).unwrap_or(t.feed) {
                            main = r;
                        }
                        last = r;
                    }
                    material = Some(to);
                    said += &format!("; {to:?} {:?}", row(&t, material));
                }
                4 => {
                    h.execute(&world, ChangeTool::new(&world, on, random_tool(&mut dice)).expect("edit"));
                    last = last.max(row(&tool(&world, on), material).unwrap_or(tool(&world, on).feed));
                    said += &format!("; edit {:?} of {}", row(&tool(&world, on), material), tool(&world, on).feed);
                }
                _ => {
                    on = if on == "A" { "B" } else { "A" };
                    h.execute(&world, EditOperationLinks::new(&world, "F", Some(on), None).expect("tool"));
                    if let Some(r) = row(&tool(&world, on), material) {
                        (main, last) = (r, r);
                    }
                    said += &format!("; {on} {:?}", row(&tool(&world, on), material));
                }
            }
            let (feed, plunge) = feeds(&world);
            states.push((feed, plunge));
            assert!(plunge <= feed && plunge <= 300.0, "{said}: plunge {plunge} of {feed}");
            if given.is_some() && said.matches("; A").count() + said.matches("; B").count() == 0 {
                assert_eq!(Some(feed), given, "{said}: a given feed stays");
            }
            if given.is_none() {
                assert!(feed <= main.max(last), "{said}: {feed} above {main} and {last}");
                above_main += usize::from(feed > main);
                if let (Some(r), true) = (row(&tool(&world, on), material), !said.contains("edit")) {
                    assert!(feed <= r, "{said}: {feed} above the row {r}");
                }
            }
        }
        for want in states.iter().rev().skip(1) {
            assert!(h.undo(&world));
            assert_eq!(feeds(&world), *want, "{said}: undo");
        }
    }
    println!("above the feed of before, at the row of the tool: {above_main}");
}
