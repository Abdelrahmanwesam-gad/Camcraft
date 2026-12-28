//! #9377: an operation in no folder cuts the first block only, in an earlier setup. The block that another folder shows still stands uncut,
//! so the first traverse goes over its whole height.
//! Provenance: our own synthetic fixtures, specced from the table in the review of the PR of the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside), app::rest (declared_past).

use super::*;

/// The job of the issue. With `trim`, a slot of 15 mm through the whole height takes the side at Y- off the first block, in Setup1.
fn trimmed(trim: bool, copy_3: bool, over: f64, in_folder: bool) -> (Doc, f64) {
    let mut d = row_with(copy_3);
    if trim {
        let mut slot = super::super::super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
            (*a, *b, *width) = (Point2::new(-60.0, -17.5), Point2::new(60.0, -17.5), 15.0);
            *bottom_z = Height::fixed(0.0);
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
    }
    drilled(d, -90.0, over, in_folder)
}

/// The top of the first block is the one before the cut, in each row.
#[test]
fn a_cut_of_the_first_block_makes_the_second_one_no_lower() {
    for (trim, over, in_folder) in [(false, 35.0, false), (true, 35.0, false), (true, 10.0, false), (true, 35.0, true)] {
        let what = format!("a cut: {trim}, the clearance {over} over the top, in a folder: {in_folder}");
        let (d, top) = trimmed(trim, true, over, in_folder);
        let read = live(&d, "Drill1");
        assert_eq!(read.map(|z| ((z - top) * 1e3).round() / 1e3), Some(40.002), "{what}: the live read");
        held(&what, &d, "Drill1", top + 40.002);
    }
}

#[test]
fn a_clearance_over_the_uncut_second_block_posts_after_a_cut_of_the_first() {
    for (copy_3, over) in [(true, 45.0), (false, 35.0)] {
        posts(&format!("copy 3: {copy_3}, {over} over the top"), &trimmed(true, copy_3, over, false).0, "Drill1");
    }
}
