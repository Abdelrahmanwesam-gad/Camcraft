//! #9793: every shipped mill post walked through `WorkOffset=1` (`G54`) and
//! `WorkOffset=2` (`G55`) with one tool at the same programmed `(X, Y, Z)`
//! must position X and Y explicitly in Op 2 before any cutting feed (or refuse
//! a second offset by name, as `heidenhain-klartext.cps` does), so a new mill
//! post cannot reintroduce stale modal coordinates across work offsets.
//!
//! Provenance: our synthetic CL stream over the shipped mill posts.
//!
//! Gate map (#9793): covers assets/posts/*.cps (every shipped mill post),
//! camcraft_post::post::engine.

use camcraft_post::cl::{ArcPlane, MoveKind};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Posts that are not milling posts (turning, plasma, EDM, waterjet, laser).
const NON_MILL_POSTS: &[&str] = &[
    "agie-native",
    "brother-hs-wire",
    "centroid-lathe",
    "doosan-puma-lathe",
    "fanuc-lathe",
    "g-edm",
    "grbl-laser",
    "haas-lathe",
    "sinker-iso",
    "sinumerik-lathe",
    "sodick-ln2w",
    "sodick-wire",
    "tormach-lathe",
    "tormach-plasma",
    "waterjet-iso",
    "wire-iso",
];

/// Mill posts that refuse a second work offset in one program by design.
const REFUSE_SECOND_OFFSET: &[&str] = &["heidenhain-klartext"];

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn all_mill_posts() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(repo("assets/posts"))
        .expect("assets/posts")
        .filter_map(|e| e.ok()?.path().file_stem()?.to_str().map(str::to_owned))
        .filter(|stem| !stem.eq_ignore_ascii_case("agents") && !NON_MILL_POSTS.contains(&stem.as_str()))
        .collect();
    v.sort();
    v.dedup();
    v
}

fn machine_for(stem: &str) -> Value {
    if stem.starts_with("heidenhain") {
        let parsed = parse_mch(&read("assets/machines/fehlmann-picomax55.mch")).expect("Picomax 55");
        return machine::mirror(&parsed);
    }
    if stem == "sinumerik-810m" {
        let parsed = parse_mch(&read("assets/machines/emco-vmc-200.mch")).expect("EMCO VMC-200");
        return machine::mirror(&parsed);
    }
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("3axis-vmc");
    if let Some(o) = m.as_object_mut() {
        o.entry("safeRetractZ").or_insert(json!(0.0));
    }
    m
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn section_params(op: &str, setup: &str, wcs: u32) -> Vec<Record> {
    vec![
        p("SetupName", json!(setup)),
        p("OperationName", json!(op)),
        p("WorkOffset", json!(wcs)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("StockXYLeft", json!(-50.0)),
        p("StockXYRight", json!(50.0)),
        p("StockXYFront", json!(-50.0)),
        p("StockXYBack", json!(50.0)),
        p("StockZBottom", json!(-20.0)),
        p("StockZTop", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        p("ClearancePlane", json!(26.0)),
        p("RetractPlane", json!(26.0)),
        p("StartX", json!(10.0)),
        p("StartY", json!(10.0)),
        p("StartZ", json!(26.0)),
        p("ToolKind", json!("flat end mill")),
        p("ToolDiameter", json!(6.0)),
        p("ToolCornerRadius", json!(0.0)),
        Record::Tool { number: 1, name: "T1".into() },
    ]
}

fn two_offset_stream() -> String {
    let mut recs = section_params("Op1", "S1", 1);
    recs.extend([
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        Record::Section { begin: false },
    ]);
    recs.extend(section_params("Op2", "S2", 2));
    recs.extend([
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ]);
    cnc::serialize(&recs)
}

fn has_xy_10_rapid(line: &str) -> bool {
    let code = line.split(['(', ';']).next().unwrap_or("");
    let is_rapid = code.contains("G00")
        || code.contains("FMAX")
        || code
            .split_whitespace()
            .any(|w| w == "G0" || w.ends_with("G0"));
    let has_x = code.contains("X10") || code.contains("X+10");
    let has_y = code.contains("Y10") || code.contains("Y+10");
    is_rapid && has_x && has_y
}

fn is_cut_line(line: &str) -> bool {
    let code = line.split(['(', ';']).next().unwrap_or("");
    code.contains("F300") && (code.contains("Z5") || code.contains("Z+5"))
}

fn opts_for(stem: &str) -> Value {
    if stem == "richauto" {
        json!({ "ReadG54": true })
    } else {
        Value::Null
    }
}

#[test]
fn every_shipped_mill_post_positions_xy_after_g54_to_g55_with_one_tool() {
    let posts = all_mill_posts();
    assert!(posts.len() >= 19, "expected all shipped mill posts, got {posts:?}");
    let stream = two_offset_stream();
    for stem in posts {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = match engine::run_with(&cps, &machine_for(&stem), &stream, &opts_for(&stem)) {
            Ok(out) => out,
            Err(err) if REFUSE_SECOND_OFFSET.contains(&stem.as_str()) => {
                assert!(err.to_string().contains("setup") || err.to_string().contains("one"), "{stem}: {err}");
                continue;
            }
            Err(err) => panic!("{stem}: engine failed: {err}"),
        };
        if REFUSE_SECOND_OFFSET.contains(&stem.as_str()) {
            assert!(!out.warnings.is_empty(), "{stem}: expected refusal on second offset:\n{}", out.program);
            continue;
        }
        assert!(out.warnings.is_empty(), "{stem}: unexpected warnings: {:?}", out.warnings);
        let lines: Vec<&str> = out.program.lines().collect();
        let op2_idx = lines
            .iter()
            .position(|l| l.to_ascii_uppercase().contains("OP2"))
            .unwrap_or_else(|| panic!("{stem}: Op2 marker missing:\n{}", out.program));
        let op2 = &lines[op2_idx..];
        let cut_idx = op2
            .iter()
            .position(|l| is_cut_line(l))
            .unwrap_or_else(|| panic!("{stem}: Op2 cut move missing:\n{}", out.program));
        assert!(
            op2[..cut_idx].iter().any(|l| has_xy_10_rapid(l)),
            "{stem}: Op2 after G54->G55 with same tool must explicitly rapid to X10 Y10 before cutting:\n{}",
            out.program
        );
    }
}
