//! #9963: at a change of the work offset the tool stands over the old part and
//! the clearance height is a height of the new datum. Each post that lifts to
//! a machine height goes across to the new part at that height, and only then
//! down. The programs are walked in machine coordinates, with the second datum
//! lower than, level with and higher than the first one.
//!
//! Provenance: our synthetic CL streams; the frames are RS-274 / ISO 6983
//! (G53 and G28 are machine positions, G54 and G55 are work offsets).
//!
//! Gate map (#9963): covers assets/posts/*.cps (each mill post with a machine
//! lift), camcraft_post::post::engine.

use super::work_offset_modal_reset::{has_val, line_tokens, machine_for, mv, opts_for, read, section_params};
use camcraft_post::cl::{CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

/// Posts that lift to a machine height with no stated safe Z also.
const LIFT_ALWAYS: &[&str] = &["fanuc", "doosan-dnm", "mazak", "mach4", "haas", "centroid-mill"];
/// Posts that lift to a machine height only where the machine states one.
/// Without it they are #10000.
const LIFT_STATED: &[&str] =
    &["linuxcnc", "tormach", "mach3", "grbl", "grblhal", "fluidnc", "tinyg", "sinumerik-810m"];

/// The machine height of each lift in the walk; the datums are far below it.
const LIFT: f64 = 500.0;
const PART2: (f64, f64) = (40.0, 10.0);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Same,
    New,
    NoRecord,
}

#[derive(Clone, Copy, Debug)]
enum First {
    RapidHigh,
    RapidLow,
    Feed,
    Cycle,
}

fn set(recs: &mut [Record], key: &str, to: f64) {
    for r in recs {
        if let Record::Param { name, value } = r
            && name == key
        {
            *value = json!(to);
        }
    }
}

fn stream(wcs2: u32, tool: Tool, first: First) -> String {
    let mut recs = section_params("Op1", "S1", 1, true, 20.0);
    recs.extend([
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, -2.0, Some(300.0)),
        Record::Section { begin: false },
    ]);
    let mut op2 = section_params("Op2", "S1", wcs2, false, 20.0);
    set(&mut op2, "StartX", PART2.0);
    set(&mut op2, "StartY", PART2.1);
    recs.extend(op2);
    match tool {
        Tool::Same => recs.push(Record::Tool { number: 1, name: "T1".into() }),
        Tool::New => recs.push(Record::Tool { number: 2, name: "T2".into() }),
        Tool::NoRecord => {}
    }
    recs.push(Record::Section { begin: true });
    let (x, y) = PART2;
    match first {
        First::RapidHigh => recs.push(mv(MoveKind::Rapid, x, y, 46.0, None)),
        First::RapidLow => recs.push(mv(MoveKind::Rapid, x, y, 5.0, None)),
        First::Feed => recs.push(mv(MoveKind::Feed, x, y, 5.0, Some(300.0))),
        First::Cycle => recs.extend([Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x, y, r_z: 1.0, bottom_z: -10.0, entry_z: 0.0,
            peck: 0.0, dwell: 0.0, first_move: 2, feed: Some(150.0),
        }),
        // The moves that a control with no canned cycle posts.
        mv(MoveKind::Rapid, x, y, 1.0, None),
        mv(MoveKind::Feed, x, y, -10.0, Some(150.0)),
        mv(MoveKind::Rapid, x, y, 1.0, None)]),
    }
    if !matches!(first, First::Cycle) {
        recs.push(mv(MoveKind::Feed, x, y, -5.0, Some(300.0)));
    }
    recs.push(Record::Section { begin: false });
    cnc::serialize(&recs)
}

fn machine_with(stem: &str, stated: bool) -> Value {
    let mut m = machine_for(stem);
    if !stated && let Some(o) = m.as_object_mut() {
        o.remove("safeRetractZ");
    }
    m
}

/// Each post with a machine lift, with the machines on which it has one.
fn lifting_posts() -> Vec<(&'static str, bool)> {
    let always = LIFT_ALWAYS.iter().flat_map(|s| [(*s, true), (*s, false)]);
    always.chain(LIFT_STATED.iter().map(|s| (*s, true))).collect()
}

/// Walks the program in machine Z. From the `G55` word until X and Y stand at
/// the second part, no block may leave the lift height. Gives the lowest
/// machine Z over the first part after the change, or the fault.
fn lowest_over_the_first_part(program: &str, datum2: f64) -> Result<f64, String> {
    let (mut z, mut datum, mut lowest) = (f64::NAN, 0.0, f64::INFINITY);
    let (mut x, mut y) = (f64::NAN, f64::NAN);
    let mut changed = false;
    for line in program.lines() {
        let t = line_tokens(line);
        if has_val(&t, 'G', 54.0) {
            datum = 0.0;
        }
        if has_val(&t, 'G', 55.0) {
            datum = datum2;
            changed = true;
        }
        let word = |a: char| t.iter().find(|(c, _)| *c == a).map(|(_, v)| *v);
        let (wx, wy, wz) = (word('X'), word('Y'), word('Z'));
        if has_val(&t, 'G', 53.0) || has_val(&t, 'G', 28.0) {
            if wz.is_some() {
                z = LIFT;
            }
            continue;
        }
        if has_val(&t, 'G', 10.0) || has_val(&t, 'G', 92.0) || (wx.is_none() && wy.is_none() && wz.is_none()) {
            continue;
        }
        if changed && wz.is_some() && (wx.is_some() || wy.is_some()) {
            return Err(format!("`{line}` moves X/Y and Z in one block"));
        }
        z = wz.map_or(z, |v| v + datum);
        x = wx.unwrap_or(x);
        y = wy.unwrap_or(y);
        if changed {
            if z.is_nan() {
                return Err(format!("`{line}` moves at an unknown height"));
            }
            lowest = lowest.min(z);
            if (x, y) == PART2 {
                return Ok(lowest);
            }
        }
    }
    Err("X/Y never reach the second part in G55".into())
}

#[test]
fn at_a_new_work_offset_each_post_goes_across_at_the_lift_height_and_then_down() {
    let mut faults = Vec::new();
    for (stem, stated) in lifting_posts() {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let machine = machine_with(stem, stated);
        for tool in [Tool::Same, Tool::New, Tool::NoRecord] {
            for first in [First::RapidHigh, First::RapidLow, First::Feed, First::Cycle] {
                let out = engine::run_with(&cps, &machine, &stream(2, tool, first), &opts_for(stem))
                    .unwrap_or_else(|e| panic!("{stem}: {e}"));
                let tag = format!("{stem} stated={stated} {tool:?} {first:?}");
                if !out.warnings.is_empty() {
                    faults.push(format!("{tag}: warnings {:?}", out.warnings));
                    continue;
                }
                for datum2 in [-20.0, 0.0, 20.0] {
                    match lowest_over_the_first_part(&out.program, datum2) {
                        Ok(low) if low == LIFT => {}
                        Ok(low) => faults.push(format!("{tag} datum {datum2}: down to {low} over the first part")),
                        Err(e) => faults.push(format!("{tag} datum {datum2}: {e}")),
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// The case of the shop: the clearance of the second part is 20 mm lower over
/// the first part than the first part's own. The old order (clearance first)
/// must show in the walk, else the test above proves nothing.
#[test]
fn the_walk_sees_a_clearance_that_goes_down_over_the_first_part() {
    let old = "G54\nG53 G0 Z0\nG0 X10 Y10\nG0 Z26\nG53 G0 Z0\nG55\nG0 Z26\nG0 X40 Y10\n";
    assert_eq!(lowest_over_the_first_part(old, -20.0), Ok(6.0));
    let new = "G54\nG53 G0 Z0\nG0 X10 Y10\nG0 Z26\nG53 G0 Z0\nG55\nG0 X40 Y10\nG0 Z26\n";
    assert_eq!(lowest_over_the_first_part(new, -20.0), Ok(LIFT));
    let one = "G54\nG53 G0 Z0\nG55\nG0 X40 Y10 Z26\n";
    assert!(lowest_over_the_first_part(one, -20.0).is_err());
}

/// In one offset the order of #1614 stays: Z to the clearance, then X/Y.
#[test]
fn inside_one_offset_the_clearance_still_comes_before_the_traverse() {
    // The Centroid goes across at its G28 height after each tool change.
    for (stem, stated) in lifting_posts().into_iter().filter(|(s, _)| *s != "centroid-mill") {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run_with(&cps, &machine_with(stem, stated), &stream(1, Tool::New, First::RapidLow), &opts_for(stem))
            .unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
        let moves: Vec<_> = out
            .program
            .lines()
            .skip_while(|l| !l.to_ascii_uppercase().contains("OP2"))
            .map(line_tokens)
            .filter(|t| !has_val(t, 'G', 53.0) && !has_val(t, 'G', 28.0))
            .collect();
        let at = |axis, v| moves.iter().position(|t| has_val(t, axis, v));
        let (Some(z), Some(x)) = (at('Z', 26.0), at('X', PART2.0)) else {
            panic!("{stem} stated={stated}: no clearance or no traverse:\n{}", out.program);
        };
        // The Haas with a stated safe Z goes across at that height (#5201).
        if !(stem == "haas" && stated) {
            assert!(z <= x, "{stem} stated={stated}: Z26 before X40:\n{}", out.program);
        }
    }
}
