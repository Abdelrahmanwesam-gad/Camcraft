//! #9793: a section that `centroid-mill.cps` refuses gives one refusal and
//! writes no move, and a setup change with no readable name still stops.
//!
//! Provenance: our synthetic CL streams.
//!
//! Gate map (#9793): covers assets/posts/centroid-mill.cps,
//! camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, MoveKind};
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn read(rel: &str) -> String {
    std::fs::read_to_string(recorded::repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, z: f64) -> Record {
    let feed = (kind == MoveKind::Feed).then_some(300.0);
    Record::Move(MoveRec { kind, x, y: 10.0, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

/// Op1 in G54 with T1, then the given Op2 (its parameters, tool and moves).
fn run(op1: Vec<Record>, op2: Vec<Record>, moves: Vec<Record>, opts: &Value) -> engine::PostOutput {
    let mut recs = vec![p("OperationName", json!("Op1")), p("WorkOffset", json!(1)), p("SpindleSpeed", json!(3000.0))];
    recs.extend(op1);
    recs.extend([
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 26.0),
        mv(MoveKind::Feed, 10.0, 5.0),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("SpindleSpeed", json!(3000.0)),
    ]);
    recs.extend(op2);
    recs.push(Record::Section { begin: true });
    recs.extend(moves);
    recs.push(Record::Section { begin: false });
    let mut mch: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("3axis-vmc");
    mch.as_object_mut().expect("machine").remove("safeRetractZ");
    engine::run_with(&read("assets/posts/centroid-mill.cps"), &mch, &cnc::serialize(&recs), opts).expect("runs")
}

fn op2_moves(program: &str) -> Vec<&str> {
    program
        .lines()
        .skip_while(|l| *l != "; Op2")
        .filter(|l| !l.starts_with(';') && !l.contains("G28"))
        .filter(|l| l.split_whitespace().any(|w| w.starts_with(['X', 'Y', 'Z'])))
        .collect()
}

#[test]
fn a_refused_first_feed_gives_one_refusal_for_the_section() {
    let feeds = (0..6).map(|i| mv(MoveKind::Feed, 20.0 + f64::from(i), 5.0)).collect();
    let out = run(vec![], vec![p("WorkOffset", json!(2))], feeds, &Value::Null);
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("Op2") && out.warnings[0].contains("unknown in current offset"), "{:?}", out.warnings);
    assert!(op2_moves(&out.program).is_empty(), "{}", out.program);
}

#[test]
fn a_refused_retract_writes_no_move_of_the_section() {
    // `safeRetract` = G53 on a machine that states no safe Z: at a new offset and at a tool change.
    for op2 in [vec![p("WorkOffset", json!(2))], vec![Record::Tool { number: 2, name: "T2".into() }]] {
        let moves = vec![mv(MoveKind::Rapid, 40.0, 60.0), mv(MoveKind::Feed, 40.0, 5.0)];
        let out = run(vec![], op2, moves, &json!({ "safeRetract": "G53" }));
        assert!(out.warnings.iter().any(|w| w.contains("Op2") && w.contains("safe_retract")), "{:?}", out.warnings);
        assert!(op2_moves(&out.program).is_empty(), "{}", out.program);
    }
}

#[test]
fn a_setup_change_names_the_next_setup_or_says_that_it_has_no_name() {
    for (name, said) in [("Side B", "Side B"), ("(;)", "UNNAMED SETUP")] {
        let moves = vec![mv(MoveKind::Rapid, 10.0, 26.0), mv(MoveKind::Feed, 10.0, 5.0)];
        let out = run(vec![p("SetupChange", json!(name))], vec![], moves, &Value::Null);
        assert!(out.warnings.is_empty(), "{name:?}: {:?}", out.warnings);
        let want = format!("G91 G28 Z0.\nG90\n; SETUP CHANGE - NEXT: {said}\nM00\n");
        assert!(out.program.contains(&want), "{name:?}:\n{}", out.program);
        assert_eq!(op2_moves(&out.program)[..2], ["G00 X10. Y10.", "G00 Z26."], "{name:?}:\n{}", out.program);
    }
}
