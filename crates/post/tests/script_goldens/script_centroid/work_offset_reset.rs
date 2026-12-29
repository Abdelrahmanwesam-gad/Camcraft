//! #9793: a change of `WorkOffset` or `OriginX`/`OriginY`/`OriginZ` resets
//! tracked modal XY/Z state and `cycleInitZ` in `centroid-mill.cps`, and the
//! first rapid after the change emits XY then Z (safe order from unknown Z),
//! while repeating the same offset and origin emits no redundant rapid line.
//!
//! Gate map (#9793): covers assets/posts/centroid-mill.cps,
//! camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("read centroid-mill.cps")
}

fn vmc_mch() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("read 3axis-vmc.mch"),
    )
    .expect("parse 3axis-vmc.mch")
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

fn run_mill(recs: &[Record], opts: &Value) -> engine::PostOutput {
    engine::run_with(&mill_cps(), &vmc_mch(), &cnc::serialize(recs), opts).expect("centroid-mill runs")
}

fn op2_lines(program: &str) -> Vec<&str> {
    program.lines().skip_while(|l| *l != "; Op2").collect()
}

#[test]
fn work_offset_switch_with_same_tool_resets_modal_position_and_writes_xy_then_z() {
    for after in [None, Some("stop"), Some("home")] {
        let mut recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("SpindleSpeed", json!(3000.0)),
        ];
        if let Some(a) = after {
            recs.push(p("AfterOperation", json!(a)));
        }
        recs.extend([
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(2)),
            p("SpindleSpeed", json!(3000.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
            Record::Section { begin: false },
        ]);
        let out = run_mill(&recs, &Value::Null);
        assert!(out.warnings.is_empty(), "after={after:?}: {:?}", out.warnings);
        let op2 = op2_lines(&out.program);
        assert!(op2.contains(&"G90 G55"), "after={after:?} expected G55:\n{}", out.program);
        let i_xy = op2.iter().position(|l| *l == "G00 X10. Y10.").unwrap_or_else(|| {
            panic!("after={after:?} Op2 must emit G00 X10. Y10. after offset switch:\n{}", out.program)
        });
        let i_z = op2.iter().position(|l| *l == "G00 Z26.").unwrap_or_else(|| {
            panic!("after={after:?} Op2 must emit G00 Z26. after offset switch:\n{}", out.program)
        });
        let i_feed = op2.iter().position(|l| l.starts_with("G01 ")).expect("Op2 feed");
        assert!(i_xy < i_z && i_z < i_feed, "after={after:?} expected XY then Z before G01:\n{op2:?}");
    }
}

#[test]
fn origin_shift_with_same_offset_and_tool_resets_modal_position() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(50.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2 = op2_lines(&out.program);
    let i_xy = op2.iter().position(|l| *l == "G00 X-40. Y10.").unwrap_or_else(|| {
        panic!("Op2 must emit G00 X-40. Y10. after OriginX shift:\n{}", out.program)
    });
    let i_z = op2.iter().position(|l| *l == "G00 Z26.").unwrap_or_else(|| {
        panic!("Op2 must emit G00 Z26. after OriginX shift:\n{}", out.program)
    });
    let i_feed = op2.iter().position(|l| l.starts_with("G01 ")).expect("Op2 feed");
    assert!(i_xy < i_z && i_z < i_feed, "expected XY then Z before G01:\n{op2:?}");
}

#[test]
fn work_offset_switch_with_cycle_first_resets_g98_cycle_init_z() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(2)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        cyc(CycleKind::Drill, (10.0, 10.0), 2.0, -10.0, 3, 200.0),
        // After G98 cycle with no prior Z in G55, cycleInitZ falls back to R=2.0 (not G54's Z=26.0),
        // so rapid to (40, 50, 5) is UP in Z -> Z5. must move before X40. Y50.
        mv(MoveKind::Rapid, 40.0, 50.0, 5.0, None),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &json!({ "cycleRetract": "G98" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2 = op2_lines(&out.program);
    let after_g80: Vec<&str> = op2.iter().copied().skip_while(|l| *l != "G80").collect();
    let i_z = after_g80.iter().position(|l| *l == "G00 Z5.").expect("G00 Z5. after G80");
    let i_xy = after_g80.iter().position(|l| *l == "G00 X40. Y50.").expect("G00 X40. Y50. after G80");
    assert!(i_z < i_xy, "G55 G98 cycle must not inherit G54 Z=26; Z5. must precede XY:\n{after_g80:?}");
}

#[test]
fn repeating_same_work_offset_and_origin_emits_no_redundant_rapid() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2 = op2_lines(&out.program);
    let before_feed: Vec<&str> = op2.iter().copied().take_while(|l| !l.starts_with("G01 ")).collect();
    assert!(
        !before_feed.iter().any(|l| l.starts_with("G00 ")),
        "repeating same offset and origin at same point must emit no new G00 line:\n{}",
        out.program
    );
}
