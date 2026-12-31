//! #9497: the feed of a slow tool as the post writes it. A post rounds: F5 mm/min is F0.2 in inches, which is
//! 5.08, and an entry at a part of the feed can become F0. Such a program is refused, by the gate of the post.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::posting (written_feed), post::dialect (feed_places).

use camcraft_app::commands::{ChangeTool, EditOperationParams, GenerateOperation, History, LoadMachine, SelectPost, SetStockMaterial, SetUnits};
use camcraft_app::machine::{self, AxisLimits, Machine};
use camcraft_app::post::dialect::script_voice;
use camcraft_app::posting::{self, BUILTINS};
use camcraft_app::schema::PostRef;
use camcraft_app::tools::Tool;
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use serde_json::{Value, json};

use super::new_operations::{Doc, STEEL, index, tool};

/// A pocket whose feeds nobody gave, on a tool of `feed`, on a machine with `limit` on each axis, for `post`.
fn job(feed: f64, unit: Unit, limit: f64, post: &str, edit: Value) -> Doc {
    let mut d = Doc::new(tool(4000.0, feed, &[]), None);
    let axis = |name: &str| AxisLimits { name: name.into(), feed: Some(limit), ..Default::default() };
    let machine = Machine { model: "M".into(), kind: Some("mill".into()), safe_retract_z: Some(0.0), axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
    let machine = if post == "Heidenhain Klartext" { Machine { axes: machine.axes, ..of_klartext() } } else { machine };
    d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(machine)).expect("machine"));
    // Fanuc is the post of a new document.
    if post != "Fanuc" {
        d.h.execute(&d.w, SelectPost::new(&d.w, PostRef::Named(post.into())).expect("post"));
    }
    if unit == Unit::Inches {
        d.h.execute(&d.w, SetUnits::new(&d.w, unit).expect("inches"));
    }
    d.add(index("2D Pocket")).expect("pocket");
    let z = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    change(&mut d, &json!({ "top_z": z(0.0), "bottom_z": z(-2.0) }));
    change(&mut d, &edit);
    d
}

/// The machine of the one control that this post writes for.
fn of_klartext() -> Machine {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, LoadMachine::builtin(&w, "Fehlmann Picomax 55 (iTNC 530)").expect("machine"));
    machine::of(&w).1.expect("a machine")
}

fn change(d: &mut Doc, edit: &Value) {
    if edit.as_object().is_some_and(|o| !o.is_empty()) {
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", edit).expect("edit"));
    }
}

fn program(d: &mut Doc) -> Result<String, String> {
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
    posting::post_setup_unwritten(&d.w).map(|p| p.program).map_err(|e| e.to_string())
}

/// The numbers of the F words of `program`.
fn feeds(program: &str) -> Vec<f64> {
    let code = program.lines().map(|l| l.split(['(', ';']).next().unwrap_or_default());
    code.flat_map(|l| l.split('F').skip(1)).filter_map(|w| {
        let end = w.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(w.len());
        w[..end].parse().ok()
    }).collect()
}

const ENTRY: fn(f64) -> Value = |share| json!({ "links": { "approach": { "max_engagement": share } } });

/// The two programs of the review, and the job in mm that is right.
#[test]
fn a_feed_that_the_post_writes_over_a_limit_or_as_zero_is_refused() {
    let why = program(&mut job(5.0, Unit::Inches, 5.0, "Fanuc", json!({}))).expect_err("F0.2 is 5.08");
    assert!(why.contains("Op: the post writes 5.000 mm/min as F0.20, which is 5.080 mm/min and over what the machine allows"), "{why}");
    let why = program(&mut job(5.0, Unit::Inches, 500.0, "Fanuc", ENTRY(0.01))).expect_err("F0.");
    assert!(why.contains("which the post writes as F0.00"), "{why}");
    // A feed that somebody typed is not asked here (#9660).
    program(&mut job(5.0, Unit::Inches, 5.0, "Fanuc", json!({ "feed": 5.0, "plunge_feed": 1.0 }))).expect("as before");
    let mut mm = job(5.0, Unit::Millimeters, 5.0, "Fanuc", json!({}));
    let text = program(&mut mm).expect("F5 in mm");
    assert!(feeds(&text).contains(&5.0) && feeds(&text).iter().all(|f| *f > 0.0 && *f <= 5.0), "{:?}", feeds(&text));
    change(&mut mm, &json!({ "feed": 1200.0 }));
    assert!(program(&mut mm).expect_err("F1200").contains("tops out at 5"));
}

/// Heidenhain writes whole mm/min: an entry at a tenth of F2 is F0 in mm too.
#[test]
fn a_slow_entry_on_heidenhain_in_mm_is_refused() {
    let why = program(&mut job(2.0, Unit::Millimeters, 500.0, "Heidenhain", ENTRY(0.1))).expect_err("F0");
    assert!(why.contains("mm/min, which the post writes as F0 - state F") && !why.contains("post in mm"), "{why}");
    let text = program(&mut job(2.0, Unit::Millimeters, 500.0, "Heidenhain", json!({}))).expect("F2 and F1");
    assert!(feeds(&text).iter().all(|f| [1.0, 2.0].contains(f)), "{:?}", feeds(&text));
}

/// A ramp at two hundredths of F5, and one at a tenth of a row of F1 that came after the pocket: F0 in inches.
#[test]
fn a_ramp_at_a_small_part_of_a_slow_feed_is_refused() {
    let ramp = |share: f64| json!({ "entry": "ramp", "links": { "approach": { "max_engagement": share } } });
    let of_the_tool = job(5.0, Unit::Inches, 20_000.0, "Fanuc", ramp(0.02));
    let mut of_the_row = job(600.0, Unit::Inches, 20_000.0, "Fanuc", ramp(0.1));
    of_the_row.h.execute(&of_the_row.w, SetStockMaterial::new(&of_the_row.w, STEEL).expect("steel"));
    assert!(program(&mut of_the_row).is_ok(), "the input state: F600 posts");
    let row = tool(4000.0, 600.0, &[(4000.0, 1.0)]);
    of_the_row.h.execute(&of_the_row.w, ChangeTool::new(&of_the_row.w, "T", row).expect("the row"));
    for (what, mut d) in [("the tool", of_the_tool), ("the row", of_the_row)] {
        let why = program(&mut d).expect_err(what);
        assert!(why.contains("the slowest move feeds 0.1") && why.contains("which the post writes as F0.00"), "{what}: {why}");
    }
}

/// Each way that the line names gives a program: the operation, the tool, and mm.
#[test]
fn each_way_out_of_the_line_posts() {
    for (limit, edit) in [(5.0, json!({})), (500.0, ENTRY(0.01))] {
        let mut d = job(5.0, Unit::Inches, limit, "Fanuc", edit.clone());
        let why = program(&mut d).expect_err("refused");
        let word = why.split("- state F").nth(1).and_then(|w| w.split(' ').next()).and_then(|w| w.parse::<f64>().ok()).unwrap_or_else(|| panic!("{why}"));
        assert!(why.contains("in the operation, or in the tool T for each operation on it, or post in mm"), "{why}");
        let ok = |d: &mut Doc, way: &str| {
            let text = program(d).unwrap_or_else(|e| panic!("{way}: {e}"));
            let k = if text.contains("G20") { 25.4 } else { 1.0 };
            assert!(feeds(&text).iter().all(|f| *f > 0.0 && f * k <= limit + 1e-9), "{way}: {:?}", feeds(&text));
        };
        d.h.execute(&d.w, SetUnits::new(&d.w, Unit::Millimeters).expect("mm"));
        ok(&mut d, "mm");
        assert!(d.h.undo(&d.w) && d.h.undo(&d.w));
        change(&mut d, &json!({ "feed": word * 25.4 }));
        ok(&mut d, "the operation");
        let mut d = job(5.0, Unit::Inches, limit, "Fanuc", edit.clone());
        d.h.execute(&d.w, ChangeTool::new(&d.w, "T", Tool { feed: word * 25.4, ..d.tool() }).expect("tool"));
        ok(&mut d, "the tool");
        // Where a row for the material gives the feed, the line names the row.
        let mut d = job(600.0, Unit::Inches, limit, "Fanuc", edit);
        d.h.execute(&d.w, SetStockMaterial::new(&d.w, STEEL).expect("steel"));
        for (feed, posts) in [(5.0, false), (word * 25.4, true)] {
            d.h.execute(&d.w, ChangeTool::new(&d.w, "T", tool(4000.0, 600.0, &[(4000.0, feed)])).expect("the row"));
            if posts { ok(&mut d, "the row"); } else { assert!(program(&mut d).expect_err("the row").contains("or in the Mild steel row of the tool T")); }
        }
    }
}

/// One slow job through each built-in mill post, in mm and in inches: no F word is zero or over the limit, and
/// the cut has the decimals that the gate counts for that post.
#[test]
fn no_mill_post_writes_a_slow_feed_as_zero_or_over_the_limit() {
    let mut mills = 0;
    for (name, _) in BUILTINS {
        let voice = script_voice(posting::builtin_post_text(name).expect("text")).expect("loads");
        for unit in [Unit::Millimeters, Unit::Inches] {
            let (k, at) = if unit == Unit::Inches { (25.4, 1) } else { (1.0, 0) };
            let what = format!("{name}, {unit:?}");
            // A limit that most posts write over, one that none does, and an entry at a small part of the feed.
            for (limit, edit) in [(5.6, json!({})), (4.5678, json!({})), (500.0, ENTRY(0.01))] {
                match program(&mut job(4.5678, unit, limit, name, edit)) {
                    Ok(text) => {
                        let all = feeds(&text);
                        assert!(!all.is_empty() && all.iter().all(|f| *f > 0.0 && f * k <= limit + 1e-9), "{what}, limit {limit}: {all:?}");
                        let one = 10_f64.powi(i32::from(voice.feed_places[at].expect("a mill post says its decimals")));
                        assert!(all.contains(&((4.5678 / k * one).round() / one)), "{what}: {one} in one, {all:?}");
                        mills += usize::from(limit == 5.6);
                    }
                    Err(why) if limit != 5.6 && why.contains("Op: the ") && why.contains("post writes") => {}
                    // Not a post for a mill, or not one for inches.
                    Err(why) => assert!(["lathe post turns the work", "does not serve M, a milling machine", "writes mm programs only", "Agie Wire EDM jobs"].iter().any(|w| why.contains(w)), "{what}, limit {limit}: {why}"),
                }
            }
        }
    }
    // 19 posts for a mill, and 14 of them write inches too.
    assert!(mills >= 33, "{mills}");
}
