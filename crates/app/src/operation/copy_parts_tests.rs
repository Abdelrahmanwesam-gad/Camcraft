//! The limit between one plate and two parts (#9871). Provenance: our own tests, from the table of the issue.

use super::*;

fn part(x0: f64, x1: f64) -> Bounds {
    Bounds([x0, -20.0, 0.0], [x1, 20.0, 20.0])
}

#[test]
fn two_parts_that_share_only_the_rounding_are_two() {
    let own = [part(-20.0, 20.0)];
    for (pitch, one) in [(1.5748 * 25.4, false), (40.0 - 0.0127, false), (40.0 - 0.0128, true), (39.9, true), (40.0, false)] {
        let longer = stretch_of_one(&PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: pitch });
        for by in [pitch, -pitch] {
            assert_eq!(on_one_plate(&own, own[0], [by, 0.0, 0.0], longer), one, "{by}");
        }
    }
}

/// The longer shift brings a part to a different one that it does not touch: the two stay apart, for the check then reads more.
#[test]
fn the_longer_shift_makes_no_plate_of_two_parts_that_are_apart() {
    let own = [part(-20.0, 20.0), part(70.005, 90.0)];
    let longer = stretch_of_one(&PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 50.0 });
    assert!(20.0 + 50.0 * longer > 70.01, "it reaches the second part");
    assert!(!on_one_plate(&own, own[0], [50.0, 0.0, 0.0], longer));
}
