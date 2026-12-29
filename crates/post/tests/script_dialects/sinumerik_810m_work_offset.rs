//! #9793: a change of `WorkOffset` or `OriginX`/`OriginY`/`OriginZ` resets
//! tracked modal XY/Z state (`xyUnknown`, `curX`, `curY`, `curZ`) in
//! `sinumerik-810m.cps`, even on a tool-less CL stream without `"home"`,
//! while repeating the same offset and origin keeps modal position.
//!
//! Gate map (#9793): covers assets/posts/sinumerik-810m.cps,
//! camcraft_post::post::engine.

use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("missing {rel}: {e}"))
}

fn cps() -> String {
    read("assets/posts/sinumerik-810m.cps")
}

fn emco_vmc200_mirror() -> Value {
    let parsed = parse_mch(&read("assets/machines/emco-vmc-200.mch")).expect("EMCO VMC-200 parses");
    machine::mirror(&parsed)
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn cyc(kind: CycleKind, xy: (f64, f64), r_z: f64, bottom_z: f64, first_move: usize, feed: f64) -> Record {
    Record::Cycle(CycleRec { kind, x: xy.0, y: xy.1, r_z, bottom_z, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move, feed: Some(feed) })
}

#[test]
fn toolless_work_offset_switch_into_cycle_resets_xy_and_z_state() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 5.0, None),
        mv(MoveKind::Feed, 10.0, 20.0, -2.0, Some(300.0)),
        Record::Section { begin: false },
        // Second section with NO Tool record, switching WorkOffset to G55, starting directly with a cycle at (10, 20).
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(2)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Section { begin: true },
        cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 2, 150.0),
        Record::Section { begin: false },
    ];
    let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
    let i_z = op2.iter().position(|l| *l == "G0 Z12").unwrap_or_else(|| {
        panic!("Op2 must emit G0 Z12 clearance traverse after offset switch:\n{}", out.program)
    });
    let i_xy = op2.iter().position(|l| *l == "G0 X10 Y20").unwrap_or_else(|| {
        panic!("Op2 must emit G0 X10 Y20 before L81 after offset switch:\n{}", out.program)
    });
    let i_call = op2.iter().position(|l| *l == "L81 P1").expect("L81 P1");
    assert!(i_z < i_xy && i_xy < i_call, "expected Z12 then X10 Y20 before L81:\n{op2:?}");
}

#[test]
fn toolless_origin_shift_into_cycle_resets_xy_and_z_state() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 5.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(25.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Section { begin: true },
        cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 1, 150.0),
        Record::Section { begin: false },
    ];
    let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
    let i_z = op2.iter().position(|l| *l == "G0 Z12").unwrap_or_else(|| {
        panic!("Op2 must emit G0 Z12 after OriginX shift:\n{}", out.program)
    });
    let i_xy = op2.iter().position(|l| *l == "G0 X-15 Y20").unwrap_or_else(|| {
        panic!("Op2 must emit G0 X-15 Y20 before L81 after OriginX shift:\n{}", out.program)
    });
    let i_call = op2.iter().position(|l| *l == "L81 P1").expect("L81 P1");
    assert!(i_z < i_xy && i_xy < i_call, "expected Z12 then X-15 Y20 before L81:\n{op2:?}");
}

#[test]
fn repeating_same_work_offset_and_origin_keeps_modal_position() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 5.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Section { begin: true },
        cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 1, 150.0),
        Record::Section { begin: false },
    ];
    let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
    let before_cycle: Vec<&str> = op2.iter().copied().take_while(|l| *l != "L81 P1").collect();
    assert!(
        !before_cycle.iter().any(|l| l.starts_with("G0 ")),
        "repeating same offset and origin at (10, 20, 5) must emit no redundant G0 before L81:\n{}",
        out.program
    );
}
