//! #9864: the posts that write for a rotary table turn the positions with
//! the part. A rotary that the machine states in the head leaves the part
//! standing, so each of these posts refuses such a tilt by one rule and one
//! text (`headTilt`), and writes no A word but A0. The same streams post on a
//! table, and an upright section posts on the head as before.
//! Provenance: original streams over our own machines and posts.
//!
//! Gate map (#9864): covers camcraft_post::post::head_tilt,
//! camcraft_post::post::machine_rotary, assets/posts/haas.cps,
//! assets/posts/tormach.cps, assets/posts/linuxcnc.cps, assets/posts/grbl.cps,
//! assets/posts/fluidnc.cps, assets/posts/grblhal.cps, assets/posts/mach4.cps.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, engine, machine};
use serde_json::json;

const MICROARC: &str = include_str!("../../../../assets/machines/tormach-770mx-microarc4.mch");
const TILT_HEAD: &str = include_str!("../../../../assets/machines/tilthead.mch");

/// The posts that write for a rotary table. The first three index the A of the
/// microARC, and wrote the program of a table for a head (#9864).
const POSTS: [(&str, &str); 7] = [
    ("Haas", include_str!("../../../../assets/posts/haas.cps")),
    ("Tormach PathPilot", include_str!("../../../../assets/posts/tormach.cps")),
    ("LinuxCNC", include_str!("../../../../assets/posts/linuxcnc.cps")),
    ("Grbl 1.1", include_str!("../../../../assets/posts/grbl.cps")),
    ("FluidNC", include_str!("../../../../assets/posts/fluidnc.cps")),
    ("grblHAL", include_str!("../../../../assets/posts/grblhal.cps")),
    ("Mach4", include_str!("../../../../assets/posts/mach4.cps")),
];

/// One section, operation "Face", whose moves stand at these A and B angles.
fn stream(poses: [Option<[f64; 2]>; 3]) -> String {
    let param = |name: &str, value| cnc::Record::Param { name: name.into(), value };
    let mut records = vec![
        param("OperationName", json!("Face")),
        param("SpindleSpeed", json!(6000)),
        param("WorkOffset", json!("G54")),
        param("ClearancePlane", json!(40.0)),
        cnc::Record::Tool { number: 3, name: "EM".into() },
        cnc::Record::Section { begin: true },
    ];
    let at = [([0.0, 0.0, 30.0], None), ([0.0, 0.0, 10.0], Some(300.0)), ([20.0, 0.0, 10.0], Some(600.0))];
    for (([x, y, z], feed), pose) in at.into_iter().zip(poses) {
        records.push(cnc::Record::Move(cnc::MoveRec {
            kind: if feed.is_some() { MoveKind::Feed } else { MoveKind::Rapid },
            x,
            y,
            z,
            feed,
            center: None,
            ccw: false,
            plane: Default::default(),
            abc: pose.map(|[a, b]| [a, b, 0.0]),
        }));
    }
    records.push(cnc::Record::Section { begin: false });
    cnc::serialize(&records)
}

fn about_x(angles: [f64; 3]) -> String {
    stream(angles.map(|a| Some([a, 0.0])))
}

/// The machine with each named rotary stated on the table (`Some(true)`), in
/// the head (`Some(false)`) or not at all.
fn post(script: &str, mch: &str, sides: &[(&str, Option<bool>)], stream: &str) -> engine::PostOutput {
    let mut m = parse_mch(mch).expect("a shipped machine parses");
    for (name, turns_part) in sides {
        m.axes.iter_mut().find(|a| a.name == *name).expect("the machine has the rotary").turns_part = *turns_part;
    }
    engine::run_with(script, &machine::mirror(&m), stream, &json!({ "Units": "mm" })).expect("post runs")
}

/// The A words of the program, comments left out.
fn a_words(program: &str) -> Vec<f64> {
    let blocks = program.lines().filter(|l| !l.starts_with('('));
    blocks.flat_map(str::split_whitespace).filter_map(|w| w.strip_prefix('A')?.parse().ok()).collect()
}

/// One refusal, by the rule of the head, and no A word but A0.
fn refused(name: &str, axis: &str, out: &engine::PostOutput) {
    let said = out.warnings.join("\n");
    let rule = format!(
        "has its {axis} axis in the head, so the part does not turn; the {name} post writes the positions of a part that a table turns; select a post for a tilting head (Fanuc or Doosan DNM)"
    );
    for part in [rule.as_str(), "operation Face"] {
        assert!(said.contains(part), "{name}: no '{part}' in {said:?}\n{}", out.program);
    }
    assert_eq!(out.warnings.len(), 1, "{name}: one refusal for a program: {said}");
    let posted = a_words(&out.program);
    assert!(posted.iter().all(|a| a.abs() < 1e-9), "{name}: posted {posted:?}\n{}", out.program);
}

/// An index at the first move, one the other way, the face underneath, and
/// an A that turns inside the operation.
const TILTED: [[f64; 3]; 4] = [[90.0; 3], [-30.0; 3], [180.0; 3], [0.0, 0.0, 45.0]];

#[test]
fn a_tilted_move_on_an_a_in_the_head_is_refused_by_name() {
    for (name, script) in &POSTS[..3] {
        for angles in TILTED {
            refused(name, "A", &post(script, MICROARC, &[("A", Some(false))], &about_x(angles)));
        }
    }
    // Grbl 1.1 and FluidNC say "it does not turn the part" on their own machine
    // (grbl_indexed_a::refusals, fluidnc_a::refusals).
    let (name, script) = POSTS[5];
    let own = include_str!("../../../../assets/machines/grblhal-4axis.mch");
    refused(name, "A", &post(script, own, &[("A", Some(false))], &about_x([90.0; 3])));
}

/// The shipped machine of the issue, A and B in the head, as its file reads.
#[test]
fn each_post_for_a_table_refuses_the_tilt_head_5_axis_by_one_rule() {
    for (name, script) in POSTS {
        let out = post(script, TILT_HEAD, &[], &about_x([90.0; 3]));
        assert!(out.warnings.join("").contains("TILT-HEAD 5-AXIS"), "{name}: {:?}", out.warnings);
        refused(name, "A", &out);
        refused(name, "A", &post(script, TILT_HEAD, &[], &stream([Some([0.0, 30.0]); 3])));
    }
}

/// A table A beside a B in the head: the A turns the part, so its tilt posts,
/// and only a tilt that needs the B is refused.
#[test]
fn a_b_in_the_head_refuses_the_tilt_that_needs_it() {
    let sides = [("A", Some(true)), ("B", Some(false))];
    for (name, script) in &POSTS[..2] {
        refused(name, "B", &post(script, TILT_HEAD, &sides, &stream([Some([0.0, 30.0]); 3])));
        let out = post(script, TILT_HEAD, &sides, &about_x([90.0; 3]));
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        assert!(a_words(&out.program).contains(&90.0), "{name}: no A90\n{}", out.program);
    }
}

/// The controls: a table posts each of them, and so does a machine that does
/// not say (a job saved before #804, whose load names it).
#[test]
fn the_same_moves_post_where_the_table_turns_the_part() {
    for (name, script) in &POSTS[..3] {
        for turns_part in [Some(true), None] {
            for angles in TILTED {
                let out = post(script, MICROARC, &[("A", turns_part)], &about_x(angles));
                assert!(out.warnings.is_empty(), "{name}, {turns_part:?}, {angles:?}: {:?}", out.warnings);
                let want = angles[2];
                assert!(a_words(&out.program).contains(&want), "{name}, {turns_part:?}: no A{want}\n{}", out.program);
            }
        }
    }
}

#[test]
fn an_upright_section_posts_on_an_a_in_the_head() {
    for (name, script) in &POSTS[..3] {
        let on = |side| post(script, MICROARC, &[("A", Some(side))], &about_x([0.0; 3]));
        let out = on(false);
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        assert_eq!(out.program, on(true).program, "{name}: upright is the table's program");
    }
}

/// A 3-axis operation on the shipped machine is the program of a machine that
/// does not say where its rotaries stand.
#[test]
fn a_3_axis_operation_on_the_tilt_head_5_axis_is_unchanged() {
    for (name, script) in POSTS {
        let out = post(script, TILT_HEAD, &[], &stream([None; 3]));
        let unstated = post(script, TILT_HEAD, &[("A", None), ("B", None)], &stream([None; 3]));
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        assert!(out.program.contains("G1"), "{name}: no cut\n{}", out.program);
        assert_eq!(out.program, unstated.program, "{name}");
    }
}
