//! #9377: an operation in no folder cuts the first block only, in an earlier setup. The block that another folder shows still stands uncut,
//! so the first traverse goes over its whole height.
//! Provenance: our own synthetic fixtures, specced from the table in the review of the PR of the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside), app::rest (declared_past).

use super::*;

/// "Trim" in Setup1, in no folder: it takes the first block down to `bottom`, over its whole length, `width` wide with the middle at `y`.
fn trim(d: &mut Doc, y: f64, width: f64, bottom: f64) {
    d.activate("Setup1");
    let mut slot = super::super::super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, bottom_z, .. } = &mut slot {
        (*a, *b, *w) = (Point2::new(-60.0, y), Point2::new(60.0, y), width);
        *bottom_z = Height::fixed(bottom);
    }
    d.add("Trim", "Mill", SrcRef::Stock, slot);
}

/// The live read and Generate give the same top for `op`, to 0.001 mm.
fn both_read(what: &str, d: &Doc, op: &str, top: Option<f64>) {
    let round = |z: Option<f64>| z.map(|z| (z * 1e3).round() / 1e3);
    assert_eq!(round(live(d, op)), round(top), "{what}: the live read");
    assert_eq!(round(verdict(d, op).0), round(top), "{what}: Generate");
}

/// The job of the issue. With `cut`, the side at Y- is taken off the first block.
fn turned(cut: bool, copy_3: bool, over: f64, in_folder: bool) -> (Doc, f64) {
    let mut d = row_with(copy_3);
    if cut {
        trim(&mut d, -17.5, 15.0, 0.0);
    }
    drilled(d, -90.0, over, in_folder)
}

/// The top of the first block is the one before the cut, in each row.
#[test]
fn a_cut_of_the_first_block_makes_the_second_one_no_lower() {
    for (cut, over, in_folder) in [(false, 35.0, false), (true, 35.0, false), (true, 10.0, false), (true, 35.0, true)] {
        let what = format!("a cut: {cut}, the clearance {over} over the top, in a folder: {in_folder}");
        let (d, top) = turned(cut, true, over, in_folder);
        both_read(&what, &d, "Drill1", Some(top + 40.002));
        held(&what, &d, "Drill1", top + 40.002);
    }
}

#[test]
fn a_clearance_over_the_uncut_second_block_posts_after_a_cut_of_the_first() {
    for (copy_3, over) in [(true, 45.0), (false, 35.0)] {
        posts(&format!("copy 3: {copy_3}, {over} over the top"), &turned(true, copy_3, over, false).0, "Drill1");
    }
}

/// Setup2 is as Setup1. Copy 3 stands 36 mm higher and 48 mm along Y-. The cut takes 10 mm off the top of the first block, so the second
/// one was read with its top at 56.
#[test]
fn a_cut_from_above_makes_the_second_block_no_lower() {
    for (over, want) in [(30.0, Some(66.0)), (40.0, None)] {
        let mut d = slot_on(Doc::new(30.0, None), &PatternKind::Linear { dir: [0.0, -0.8, 0.6], count: 3, spacing: 30.0 });
        slot_copy(&mut d, 2, false);
        trim(&mut d, 0.0, 40.0, 20.0);
        let (d, top) = drilled(d, 0.0, over, false);
        assert!((top - 30.0).abs() < 1e-9, "{top}");
        both_read(&format!("{over} over the top"), &d, "Drill1", want);
    }
}

/// The tool of the disc is along Y-, and the cut takes 10 mm off that side: the second block was read with its front at 50.002.
#[test]
fn a_cut_makes_the_second_block_no_lower_along_a_tilted_tool() {
    for (clearance, want) in [(55.0, Some(60.002)), (65.0, None)] {
        let mut d = row_with(true);
        trim(&mut d, -17.5, 15.0, 0.0);
        d.activate("Setup2");
        tilted_disc(&mut d, clearance);
        both_read(&format!("clearance {clearance}"), &d, "Disc", want);
    }
}

/// The table can stand at each angle. The far edge of copy 3 comes up to the length of (60.002, 30), and the cut took 10 mm off that side
/// of the first block: the second one was read up to the length of (50.002, 30).
#[test]
fn a_cut_makes_the_second_block_no_smaller_on_a_tilting_table() {
    for (clearance, want) in [(62.0, Some(60.002_f64.hypot(30.0))), (80.0, None)] {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        let machine = camcraft_app::machine::parse_mch(TILTING_TABLE).expect("machine");
        d.history.execute(w, LoadMachine::new(w, "test-9377.mch".into(), Some(machine)).expect("machine"));
        for setup in ["Setup2", "Setup1"] {
            d.activate(setup);
            let w = &d.world;
            d.history.execute(w, SetWcsOrigin::new(w, Location { pos: Point3::ZERO, rot: IDENTITY_Q }).expect("G54 on the line"));
        }
        let mut d = slot_on(d, &PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 3, spacing: 20.001 });
        slot_copy(&mut d, 2, false);
        trim(&mut d, 17.5, 15.0, 0.0);
        d.activate("Setup2");
        tilted_disc(&mut d, clearance);
        both_read(&format!("clearance {clearance}"), &d, "Disc", want);
    }
}
