//! #9814: a path in `Mode::Engrave` rides its centre on a line of the stock and cuts it as a slot does, so its neck, its shank and
//! its holder answer to the laws (c), (c4) and (c5). `Mode::Mark` is the same ride on a part or on a drawn line: the mark law of
//! the operation judges the stack there, and these laws are silent.
//!
//! Provenance: our own fixtures, from the shop rule that the shank stays clear of standing stock; no vendor material.
//!
//! Gate map (#9814): covers camcraft_sim::verify (kerf_reach, wide_reach, reach, engine, types).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::verify::{Mode, Warning};

use super::kerf_reach::{TOP, judge_with, mill, mv, shank_hits};

/// Down in air beside the block, then a level feed through its middle at each of `levels`: move 1 of each four.
fn feeds(levels: &[f64]) -> Vec<Move> {
    levels
        .iter()
        .flat_map(|&z| {
            [
                mv(MoveKind::Rapid, (-60.0, 0.0, 50.0), (-60.0, 0.0, z)),
                mv(MoveKind::Feed, (-60.0, 0.0, z), (60.0, 0.0, z)),
                mv(MoveKind::Rapid, (60.0, 0.0, z), (60.0, 0.0, 50.0)),
                mv(MoveKind::Rapid, (60.0, 0.0, 50.0), (-60.0, 0.0, 50.0)),
            ]
        })
        .collect()
}

const NONE: Vec<usize> = Vec::new();

/// 25 mm deep on 15 mm of flute: a neck, a plain shank and a shank wider than the cutter each run in 10 mm of stock.
#[test]
fn a_feed_deeper_than_the_flutes_is_one_hit_on_stock() {
    for shank in [2.0, 3.5, 5.0, 8.0] {
        let hits = |mode, prior| shank_hits(&judge_with(&feeds(&[15.0]), &mill(15.0, shank), mode, false, prior));
        assert_eq!(hits(Mode::Engrave, None), vec![1], "shank radius {shank}");
        assert_eq!(hits(Mode::Engrave, None), hits(Mode::Area, None), "shank radius {shank}: as a slot");
        assert_eq!(hits(Mode::Mark, None), NONE, "shank radius {shank}: the mark law speaks there");
        // The program ahead cut the block down to just under the reach of the flutes, and then 1 mm less.
        let block = [-40.0, -30.0, 40.0, 30.0];
        for (top, want) in [(29.9, NONE), (31.0, vec![1])] {
            assert_eq!(hits(Mode::Engrave, Some((top, block))), want, "shank radius {shank}: cut to Z{top}");
            assert_eq!(hits(Mode::Area, Some((top, block))), want, "shank radius {shank}: as a slot, cut to Z{top}");
        }
    }
}

/// The levels before cut the column over the flutes. A shank wider than the cutter meets the walls beside it.
#[test]
fn levels_as_deep_as_the_flutes_are_clear() {
    let hits = |shank: f64, last: f64| shank_hits(&judge_with(&feeds(&[TOP - 15.0, last]), &mill(15.0, shank), Mode::Engrave, false, None));
    assert_eq!(hits(3.5, TOP - 30.0), NONE);
    assert_eq!(hits(5.0, TOP - 30.0), NONE);
    assert_eq!(hits(3.5, TOP - 30.5), vec![5], "0.5 mm deeper");
    assert_eq!(hits(8.0, TOP - 30.0), vec![5], "the walls of the kerf");
}

/// The centre still rides on the edge: no law reads that as a gouge.
#[test]
fn a_ride_on_the_edge_of_the_block_is_no_gouge() {
    let edge = [mv(MoveKind::Feed, (-60.0, 30.0, 30.0), (60.0, 30.0, 30.0))];
    for mode in [Mode::Engrave, Mode::Mark] {
        let w = judge_with(&edge, &mill(15.0, 5.0), mode, false, None);
        assert!(!w.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::ShankHit { .. })), "{mode:?}: {w:?}");
    }
}
