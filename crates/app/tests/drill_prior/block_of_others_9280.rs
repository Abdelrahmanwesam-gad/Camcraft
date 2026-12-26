//! #9280: a hop past the edge of the first block, into a block that only a copy of another folder ahead shows. The holder law knew the
//! blocks of the own copies only, so the drill went at rapid into it and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

/// The holes are at Y-32, 9 mm clear of the first block. At copy 2 they are at Y-52, and copy 3 of the slot stands on a block that
/// reaches from Y-60 to Y-20 and is cut from Y-50 to Y-30 only.
fn past(setup: &'static str, slot: &'static [u32], drill: &'static [u32]) -> Between {
    Between { y: 0.0, beside: -32.0, apart: 20.001, ..Between::on(setup, slot, drill) }
}

#[test]
fn a_hop_into_a_block_that_only_another_folder_shows_is_held() {
    let ons: [&'static [u32]; 3] = [&[1, 2], &[2], &[1, 2, 3]];
    for setup in ["Setup1", "Setup2"] {
        for drill in ons {
            let why = past(setup, &[1, 3], drill).run().1.expect_err(setup);
            assert!(why.contains("shank/holder") && why.contains("uncut stock"), "{setup} {drill:?}: {why}");
        }
    }
}

#[test]
fn a_hop_that_is_clear_of_the_block_of_another_folder_posts() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("only copy 1 of the drill, in air", past(setup, &[1, 3], &[1])),
            ("no copy shows a second block", past(setup, &[1], &[1, 2])),
            ("the holder hops over the block", Between { hop: 31.0, ..past(setup, &[1, 3], &[1, 2]) }),
            ("copy 2 hops in the 20 mm of air between the blocks", Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[1, 2]) }),
            ("only copy 2, in the same air", Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[2]) }),
        ] {
            job.run().1.unwrap_or_else(|e| panic!("{setup}, {what}: {e}"));
        }
    }
}

/// With copies 1 and 2 the slot cuts each copy of the drill in the same way, and with copy 1 alone it does not.
#[test]
fn a_copy_of_another_folder_that_is_switched_on_makes_the_drill_stale() {
    let ons: [&'static [u32]; 2] = [&[1, 2], &[1]];
    for slot in ons {
        let (mut d, posted) = past("Setup1", slot, &[1, 2]).run();
        posted.unwrap_or_else(|e| panic!("{slot:?}: {e}"));
        assert!(d.fresh("Drill1"), "{slot:?}");
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Drill1"), "{slot:?}: a block more stands there");
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "{slot:?}: the old path is held");
    }
}
