//! #9406 and #9415: a small post on a stock from a model, and a low rapid in the next
//! setup. Setup1 leaves a strip of the post in one grid cell (#9406), or the post has a
//! sloped top (#9415). The read of #9373 asked some points of the cell only: each of
//! them was air, the hop at Z29 went 1 mm deep through the metal, and the job posted.
//!
//! Provenance: the jobs of the two issues, our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9406): covers app::rest (across, round_rim, unseen), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::geo2d::Point2;

use super::carried_rib_9373::{HELD, Job, LAND, On, POSTS, pin_to};

/// The cutter of Setup1, and so the width of its slots.
const CUTTER: f64 = 12.0;

/// The post of #9406: 0.6 x 0.6 mm to Z30.
fn post(x: f64) -> On {
    [x, x + 0.6, -30.3, -29.7, 30.0]
}

/// A slot down to the block that ends at `x` on its high side.
fn up_to(x: f64) -> (f64, f64, f64) {
    (x - CUTTER / 2.0, CUTTER, LAND)
}

/// A slot down to the block that starts at `x`.
fn from(x: f64) -> (f64, f64, f64) {
    (x + CUTTER / 2.0, CUTTER, LAND)
}

fn job(on: &[On], cuts: &[(f64, f64, f64)]) -> Job {
    Job { cuts: cuts.to_vec(), ..Job::new(CUTTER, on) }
}

/// The seven jobs of #9406 that posted, a hop over each strip, and no strip.
#[test]
fn a_strip_that_a_slot_leaves_of_a_post_is_held() {
    for (x, strip) in [(0.225, 0.05), (0.225, 0.1), (-0.15, 0.05), (-0.15, 0.1), (0.05, 0.05), (0.4, 0.05), (0.4, 0.1)] {
        let left = job(&[post(x)], &[up_to(x + 0.6 - strip)]);
        assert_eq!(left.across(29.0), HELD, "{strip} mm of the post at {x}");
        assert_eq!(left.across(30.05), POSTS, "over {strip} mm of the post at {x}");
    }
    assert_eq!(job(&[post(0.225)], &[up_to(0.825)]).across(29.0), POSTS, "the slot ends at the side of the post");
}

/// A pin whose top is one triangle: no second facet asks its cell.
#[test]
fn a_strip_of_a_pin_with_one_facet_is_held() {
    for step in 0..6 {
        let x = 0.13 * f64::from(step);
        // The pin is 0.6 mm wide, and its corner on the high side is sharp.
        let left = Job { pin: Some((x, -29.9)), ..job(&[], &[up_to(x + 0.2)]) };
        assert_eq!(left.across(29.0), HELD, "0.1 mm of the pin at {x}");
        let gone = Job { pin: Some((x, -29.9)), ..job(&[], &[up_to(x + 0.3)]) };
        assert_eq!(gone.across(29.0), POSTS, "no metal of the pin at {x}");
    }
}

/// A slot on each side: the wall that is left has no corner of the boss in it.
#[test]
fn a_thin_wall_between_two_slots_is_held() {
    // Not in the middle: a facet is halved there, and that would ask the wall by chance.
    let boss = |x: f64| [x - 4.3, x + 5.0, -30.25, -29.75, 30.0];
    for step in 0..4 {
        let x = 0.19 * f64::from(step);
        for wall in [0.05, 0.1, 0.2] {
            let left = job(&[boss(x)], &[up_to(x), from(x + wall)]);
            assert_eq!(left.across(29.0), HELD, "a wall of {wall} mm at {x}");
        }
        assert_eq!(job(&[boss(x)], &[up_to(x), from(x + 0.2)]).across(30.05), POSTS, "over the wall at {x}");
        assert_eq!(job(&[boss(x)], &[up_to(x), from(x)]).across(29.0), POSTS, "two slots that meet at {x}");
        assert_eq!(job(&[boss(x)], &[up_to(x + 0.3), from(x - 0.3)]).across(29.0), POSTS, "two slots that overlap at {x}");
    }
}

/// #9415: the column of a sloped facet has the height at the centre of the cell, and the
/// post stands higher beside it. A boss of the same height is cut away.
#[test]
fn a_post_with_a_sloped_top_is_held() {
    let boss: On = [15.0, 25.0, 0.0, 5.0, 30.0];
    for (i, j) in [(1, 3), (5, 3), (0, 0), (2, 1), (3, 4), (4, 2)] {
        let at = (f64::from(i) / 6.0, -30.0 + f64::from(j - 3) / 6.0);
        // Each corner in turn is the low one.
        for low in 0..3 {
            let mut tops = [30.0; 3];
            tops[low] = 28.2;
            let sloped = Job { shell: pin_to(at, tops), ..Job::new(CUTTER, &[boss]) };
            assert_eq!(sloped.across(29.0), HELD, "a post at {at:?}, corner {low} low");
        }
        let sloped = Job { shell: pin_to(at, [30.0, 30.0, 28.2]), ..Job::new(CUTTER, &[boss]) };
        assert_eq!(sloped.across(30.05), POSTS, "over a post at {at:?}");
    }
}

/// In a pattern folder, and after a turn that is no quarter turn.
#[test]
fn a_strip_is_held_in_a_folder_and_after_a_turn() {
    let folder = |cut: f64| Job { copies: 2, ..job(&[post(0.225)], &[up_to(cut)]) };
    assert_eq!(folder(0.725).across(29.0), HELD, "the strip in a folder");
    assert_eq!(folder(0.9).across(29.0), POSTS, "no strip in a folder");
    let (s, c) = f64::to_radians(30.0).sin_cos();
    let at = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
    let post: On = [0.225, 0.825, -20.3, -19.7, 30.0];
    let turned = |cut: f64, z: f64| Job { turn: [0.0, 0.0, 30.0], ..job(&[post], &[up_to(cut)]) }.hop(z, at(-25.0, -20.0), at(25.0, -20.0));
    assert_eq!(turned(0.725, 29.0), HELD, "the strip, turned");
    assert_eq!(turned(0.725, 30.05), POSTS, "over the strip, turned");
    assert_eq!(turned(0.9, 29.0), POSTS, "no strip, turned");
}
