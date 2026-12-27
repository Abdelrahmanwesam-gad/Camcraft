//! #8946: more of what the links over the carried stock may not cost,
//! from the third check of this change. A link over a "Do not touch" item
//! is not lower than the link of before; a dive that the plan of before
//! also has is not longer; and a 2D Adaptive takes the plan of before as
//! the other kinds do.
//!
//! Provenance: our own outlines and settings. No vendor material.

use super::*;

/// Two rectangles, one on each side of the clamp's column.
const TWO: &[&[(f64, f64)]] = &[&[(-14.584, -9.812), (-2.0, -9.812), (-2.0, 9.812), (-14.584, 9.812)], &[(2.0, -9.812), (14.584, -9.812), (14.584, 9.812), (2.0, 9.812)]];

/// A 2D Offset beside a clamp with its top at Z 12 and a clearance of
/// 0.5 mm, under stock to Z 12.5. With the links on the retract plane
/// (Z 11) the link between the two areas comes too near the clamp and is
/// lifted to Z 13.02: the clearance and a gap of 0.5 mm. A link over the
/// stock ran at Z 12.7: clear of the clamp by its clearance, but 0.32 mm
/// lower than the link of before. The links are those of before, and the
/// program posts as before.
#[test]
fn a_link_over_a_clamp_is_not_lower_than_the_link_of_before() {
    let case = Case {
        kind: OpType::Offset2D,
        stock: 12.5,
        faced: None,
        tool: "EM-0600-4FL",
        center_cutting: true,
        outlines: TWO,
        heights: [22.0, 11.0, 10.0, 7.0],
        stepdown: 2.0,
        stepover: 1.76,
        height: 0.2,
        links: (Link::Retract, Link::Clearance),
        entry: (Entry3D::Plunge, None),
        clamp: true,
        pocket: (false, 0.0),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert!(held.is_empty(), "{held:?}");
    assert!((lowest_link(&path) - 13.02).abs() < 1e-6, "the lowest link is at Z {}", lowest_link(&path));
}

/// A Circular whose ring links plunge in place of a helix, under 2 mm of
/// stock. With the links on the retract plane each of those plunges starts
/// there, inside the stock. Planned with the links over the stock the same
/// plunges started over the stock and were up to 1 mm longer; the first
/// entry of each level, which is as long in both plans, hid that from a
/// rule that read only the longest dive. The plan is the one of before.
#[test]
fn a_dive_that_is_longer_from_over_the_stock_keeps_the_links_of_before_behind_a_longer_one() {
    let case = Case {
        kind: OpType::Circular,
        stock: 12.0,
        faced: None,
        tool: "EM-0200-2FL",
        center_cutting: true,
        outlines: SQUARE,
        heights: [22.0, 10.2, 10.0, 7.0],
        stepdown: 1.0,
        stepover: 0.94,
        height: 2.0,
        links: (Link::KeepDown, Link::KeepDown),
        entry: (Entry3D::Helix, Some(Entry3D::Arc)),
        clamp: false,
        pocket: (false, 0.0),
        circle: Some(((1.0, -1.0), 13.386, Some(0.5))),
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert_eq!(lowest_link(&path), 10.2, "the links of before are on the retract plane");
    assert!(held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapid in the stock, as before: {held:?}");
}

/// A 2D Adaptive under 3 mm of stock, its retract plane 2 mm under the
/// stock top, a plunge height of zero. Its plunges at the pass starts come
/// down columns that several cuts opened to the full disc of the tool (no
/// single cut opened the core): from over the stock they are no dives, so
/// the links over the stock are taken and the program posts. With the core
/// of the column as the measure these plunges counted as longer dives and
/// the plan of before stood.
#[test]
fn an_adaptive_whose_pass_starts_stand_over_open_columns_takes_the_links_over_the_stock() {
    let case = Case {
        kind: OpType::Adaptive2D,
        stock: 13.0,
        faced: None,
        tool: "EM-0400-2FL",
        center_cutting: true,
        outlines: &[&[(18.022, 2.364), (-5.876, 17.2), (-18.022, -2.364), (-9.646, -7.564), (-1.103, 6.196), (4.57, 2.674), (-3.973, -11.086), (5.876, -17.2)]],
        heights: [22.0, 11.0, 10.0, 4.0],
        stepdown: 3.0,
        stepover: 1.6,
        height: 0.0,
        links: (Link::Clearance, Link::KeepDown),
        entry: (Entry3D::Ramp, Some(Entry3D::Plunge)),
        clamp: false,
        pocket: (false, 0.32),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert_eq!(lowest_link(&path), 13.0, "each link is over the stock");
    assert!(held.is_empty(), "the program posts: {held:?}");
}

/// A 2D Offset under 10 mm of stock with a centre-cutting tool and the
/// Plunge entry asked for, its retract plane 9 mm under the stock top.
/// Before, the tool rapids 9 mm into the stock and the post holds the
/// program. From over the stock its plunges at the pass starts are longer.
/// That an asked Plunge can cut them does not make the plan over the stock
/// the plan: a held program does not post with a longer plunge.
#[test]
fn an_asked_plunge_of_a_centre_cutting_tool_keeps_the_links_of_before_too() {
    let case = Case {
        kind: OpType::Offset2D,
        stock: 20.0,
        faced: None,
        tool: "EM-0400-2FL",
        center_cutting: true,
        outlines: &[&[(-15.486, -10.228), (15.486, -10.228), (15.486, 10.228), (-15.486, 10.228)], &[(-2.652, -2.652), (2.652, -2.652), (2.652, 2.652), (-2.652, 2.652)]],
        heights: [22.0, 11.0, 10.0, 4.0],
        stepdown: 1.0,
        stepover: 1.01,
        height: 0.2,
        links: (Link::Retract, Link::Retract),
        entry: (Entry3D::Plunge, None),
        clamp: false,
        pocket: (false, 0.0),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert_eq!(lowest_link(&path), 11.0, "the links of before are on the retract plane");
    assert!(held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapid in the stock, as before: {held:?}");
}
