//! #9402: a pitch typed in inches is a rounding step under the width of the block. The check read one block and not two, so the second
//! one was air: a drill went at rapid 18 mm under its top, and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

/// 1.574803 in, 1.5748 in, and half a thousandth of an inch under the 40 mm of the block.
const TWO_BLOCKS: [f64; 5] = [40.0, 40.0 - 1e-7, 1.574_803 * 25.4, 1.5748 * 25.4, 40.0 - 0.0127];
const ONE_PLATE: [f64; 2] = [39.98, 39.9];

/// The job of the issue: a drill in no folder with holes at Y-28 and a hop at Z12, and a slot 12 mm wide with 2 copies along Y-.
fn issue(setup: &'static str, later: bool, apart: f64) -> Between {
    Between { y: 0.0, wide: 12.0, beside: -28.0, apart, count: 2, alone: true, later, ..Between::on(setup, &[1, 2], &[]) }
}

fn is_held(why: &str) -> bool {
    why.contains("shank/holder") && why.contains("uncut stock") || why.contains("travels through stock") || why.contains("would cross uncut stock")
}

#[test]
fn a_hop_into_a_block_at_a_rounded_pitch_is_held() {
    for setup in ["Setup1", "Setup2"] {
        for later in [false, true] {
            for apart in TWO_BLOCKS {
                let why = issue(setup, later, apart).run().1.expect_err("18 mm under the top of the second block");
                assert!(is_held(&why), "{setup}, later {later}, {apart}: {why}");
            }
            for apart in ONE_PLATE {
                issue(setup, later, apart).run().1.unwrap_or_else(|e| panic!("{setup}, later {later}, {apart}: {e}"));
            }
        }
    }
}

/// The block of the own copy 2 of the drill: copy 1 hops past the edge of the first block, into it.
#[test]
fn a_hop_into_the_block_of_an_own_copy_at_a_rounded_pitch_is_held() {
    let job = |setup, apart| Between { alone: false, slot: &[1], drill: &[1, 2], ..issue(setup, false, apart) };
    for setup in ["Setup1", "Setup2"] {
        for apart in TWO_BLOCKS {
            let why = job(setup, apart).run().1.expect_err("18 mm under the top of the second block");
            assert!(is_held(&why), "{setup}, {apart}: {why}");
        }
    }
}

/// Copy 2 of the drill is inside the edge of the first block and on the second one, which is two pitches away.
#[test]
fn a_copy_on_two_blocks_at_half_a_rounded_pitch_reads_the_second_one() {
    for setup in ["Setup1", "Setup2"] {
        for apart in TWO_BLOCKS {
            let why = Between { apart: 0.5 * apart, ..Between::on(setup, &[1, 3], &[1, 2]) }.run().1.expect_err("the second block");
            assert!(is_held(&why), "{setup}, {apart}: {why}");
        }
    }
}
