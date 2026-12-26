//! #9280: a hop past the edge of the first block, into a block that only a copy of another folder ahead shows. The holder law knew the
//! blocks of the own copies only, so the drill went at rapid into it and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

/// The holes are at Y-32, 9 mm clear of the first block, and at Y-52 at copy 2. Copy 3 of the slot stands on a block that reaches from
/// Y-60 to Y-20 and is cut from Y-50 to Y-30 only. The holder is 14 mm wide: it meets that block at each of the two places.
fn past(setup: &'static str, slot: &'static [u32], drill: &'static [u32]) -> Between {
    Between { y: 0.0, beside: -32.0, apart: 20.001, ..Between::on(setup, slot, drill) }
}

/// The same with the drill in no folder, and its holes at `y`.
fn alone(setup: &'static str, slot: &'static [u32], y: f64) -> Between {
    Between { beside: y, alone: true, ..past(setup, slot, &[]) }
}

#[test]
fn a_hop_into_a_block_that_only_another_folder_shows_is_held() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("copies 1 and 2", past(setup, &[1, 3], &[1, 2])),
            ("only copy 2", past(setup, &[1, 3], &[2])),
            ("all copies", past(setup, &[1, 3], &[1, 2, 3])),
            ("only copy 1", past(setup, &[1, 3], &[1])),
            ("in no folder", alone(setup, &[1, 3], -32.0)),
            ("in no folder, at the place of copy 2", alone(setup, &[1, 3], -52.0)),
            ("in no folder, and copy 1 of the slot is off", alone(setup, &[3], -52.0)),
        ] {
            let why = job.run().1.expect_err(what);
            assert!(why.contains("shank/holder") && why.contains("uncut stock"), "{setup}, {what}: {why}");
        }
    }
}

#[test]
fn a_hop_that_is_clear_of_the_block_of_another_folder_posts() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("no copy shows a second block", past(setup, &[1], &[1, 2])),
            ("the holder hops over the block", Between { hop: 31.0, ..past(setup, &[1, 3], &[1, 2]) }),
            ("copy 2 hops in the 20 mm of air between the blocks", Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[1, 2]) }),
            ("only copy 2, in the same air", Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[2]) }),
            ("in no folder, in the same air", Between { apart: 30.0, ..alone(setup, &[1, 3], -30.0) }),
            ("in no folder, and each copy is on the first block", alone(setup, &[1, 2], -32.0)),
            ("in no folder, in the slot of copy 3", alone(setup, &[1, 3], -40.002)),
        ] {
            job.run().1.unwrap_or_else(|e| panic!("{setup}, {what}: {e}"));
        }
    }
}

/// What Generate finds for "Drill1" itself: a refusal, or a holder in the stock.
fn drill_is_held(job: Between) -> (Doc, bool) {
    let (d, posted) = job.run();
    let refused = posted.is_err_and(|why| why.contains("would cross uncut stock"));
    let e = model::find_by_name(&d.world, "Drill1").expect("op");
    let struck = model::toolpath_of(&d.world, &e).is_some_and(|t| t.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. })));
    (d, refused || struck)
}

/// A T-slot cutter gets no credit for what it cut. Its copy 3 shows the second block all the same, to the two laws: past the edge of
/// the first block, and inside of it.
#[test]
fn a_tool_that_gets_no_credit_shows_its_block_too() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("copies 1 and 2", past(setup, &[1], &[1, 2])),
            ("in no folder", alone(setup, &[1], -52.0)),
            ("a copy on the two blocks", Between::on(setup, &[1], &[1, 2])),
        ] {
            assert!(!drill_is_held(job).1, "{setup}, {what}: one block, clear");
            assert!(drill_is_held(Between { undercut: true, ..job }).1, "{setup}, {what}");
        }
    }
    // The last one has no holder that the holder law reads, so the law of #9270 has it alone.
    let on = Between::on("Setup1", &[1], &[1, 2]);
    for job in [past("Setup1", &[1], &[1, 2]), on, Between { holder: 6.0, ..on }] {
        let mut d = Between { undercut: true, ..job }.run().0;
        switch_of(&mut d, "Under", 3, false);
        d.generate("Drill1");
        assert!(d.fresh("Drill1"));
        switch_of(&mut d, "Under", 3, true);
        assert!(!d.fresh("Drill1"), "a block more stands there");
    }
}

/// With copies 1 and 2 the slot cuts each copy of the drill in the same way, and with copy 1 alone it does not.
#[test]
fn a_copy_of_another_folder_that_is_switched_on_makes_the_drill_stale() {
    for (what, job) in [
        ("the same copies", past("Setup1", &[1, 2], &[1, 2])),
        ("copy 1", past("Setup1", &[1], &[1, 2])),
        ("in no folder", alone("Setup1", &[1, 2], -32.0)),
    ] {
        let (mut d, posted) = job.run();
        posted.unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(d.fresh("Drill1"), "{what}");
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Drill1"), "{what}: a block more stands there");
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "{what}: the old path is held");
    }
}
