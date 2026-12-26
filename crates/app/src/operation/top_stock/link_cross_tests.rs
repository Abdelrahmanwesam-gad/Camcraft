//! #8946: which plan `LevelStock::planned_over` takes - the one with the
//! links over the carried stock, or the one with the links of before. The
//! two plans are stubs: paths written by hand under a carried top of Z 20.
//! Provenance: our own fixtures; no vendor material.

use super::*;
use crate::cl::PathBuilder;
use crate::geometry::Point3;

const CARRIED: f64 = 20.0;

/// A dive on Y 0: X, the Z it starts at, the Z it ends at.
type Dive = (f64, f64, f64);
/// A move on Y 0: its kind, and `(x, z)` of its start and of its end.
type Step = (MoveKind, (f64, f64), (f64, f64));

/// A path that feeds straight down at each `(x, from, to)`, with a rapid
/// at Z 30 between them: no column is cut before its own dive.
fn dives(at: &[Dive]) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(-40.0, 0.0, 30.0));
    for &(x, from, to) in at {
        b.push(MoveKind::Rapid, Point3::new(x, 0.0, 30.0), None);
        b.push(MoveKind::Rapid, Point3::new(x, 0.0, from), None);
        b.push(MoveKind::Plunge, Point3::new(x, 0.0, to), Some(100.0));
    }
    b.finish()
}

/// Whether the plan of before was taken, for a tool and an entry asked.
fn takes_before(center_cutting: bool, entry: (Entry3D, Option<Entry3D>), raised: &[Dive], before: Option<&[Dive]>) -> bool {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let mut links = Links { transition: entry.1, ..Links::PLANAR };
    links.approach.center_cutting = center_cutting;
    let (path, old) = ls
        .planned_over(CARRIED, (entry.0, links), |old| match (old, before) {
            (false, _) => Ok(dives(raised)),
            (true, Some(before)) => Ok(dives(before)),
            (true, None) => Err("refused"),
        })
        .expect("a plan");
    assert_eq!(path.moves.len(), dives(if old { before.expect("made") } else { raised }).moves.len(), "the path is the plan that was taken");
    old
}

const RAMP: (Entry3D, Option<Entry3D>) = (Entry3D::Ramp, None);

#[test]
fn a_plan_with_no_dive_is_taken_without_the_plan_of_before() {
    assert!(!takes_before(false, RAMP, &[], None));
    // Down a column in air over the carried top: no dive.
    assert!(!takes_before(false, RAMP, &[(0.0, 28.0, 21.0)], None));
}

#[test]
fn a_longer_dive_keeps_the_plan_of_before() {
    // 1 mm from the retract plane, 7 mm from over the stock.
    assert!(takes_before(true, RAMP, &[(0.0, 21.0, 13.0)], Some(&[(0.0, 14.0, 13.0)])));
    assert!(takes_before(false, RAMP, &[(0.0, 21.0, 13.0)], Some(&[(0.0, 14.0, 13.0)])));
    // The same run under the carried top: the plan over the stock.
    assert!(!takes_before(true, RAMP, &[(0.0, 21.0, 13.0)], Some(&[(0.0, 20.0, 13.0)])));
}

#[test]
fn one_dive_more_keeps_the_plan_of_before() {
    let one: &[Dive] = &[(0.0, 14.0, 13.0)];
    assert!(takes_before(true, RAMP, &[(0.0, 14.0, 13.0), (20.0, 13.5, 13.0)], Some(one)));
    assert!(!takes_before(true, RAMP, &[(20.0, 14.0, 13.0)], Some(one)), "as many dives, as long: the plan over the stock");
}

#[test]
fn a_plan_of_before_that_is_refused_leaves_the_plan_over_the_stock() {
    assert!(!takes_before(true, RAMP, &[(0.0, 21.0, 13.0)], None));
}

/// A longer dive that both plans have does not hide a dive that is longer
/// only over the stock: the dives are compared rank by rank.
#[test]
fn a_longer_dive_of_both_plans_does_not_hide_a_dive_that_is_longer_over_the_stock() {
    let first = (0.0, 21.0, 10.0);
    assert!(takes_before(true, RAMP, &[first, (20.0, 21.0, 13.0)], Some(&[first, (20.0, 14.0, 13.0)])));
    assert!(!takes_before(true, RAMP, &[first, (20.0, 14.0, 13.0)], Some(&[first, (20.0, 14.0, 13.0)])));
}

/// A link of before that was lifted (over a "Do not touch" item, with its
/// gap) is higher than the link over the stock between the same places:
/// the plan of before stands, also for an asked plunge. A link of before
/// that is lower leaves the plan over the stock.
#[test]
fn a_link_that_is_lower_than_the_link_of_before_keeps_the_plan_of_before() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    // A link at `z` from X `x0` to 10, then one at Z 12 that each plan has.
    let link = |(x0, z): (f64, f64)| {
        let mut b = PathBuilder::new(Point3::new(x0, 0.0, 30.0));
        b.push(MoveKind::Rapid, Point3::new(x0, 0.0, z), None);
        b.push(MoveKind::Rapid, Point3::new(10.0, 0.0, z), None);
        b.push(MoveKind::Rapid, Point3::new(10.0, 0.0, 12.0), None);
        b.push(MoveKind::Rapid, Point3::new(20.0, 0.0, 12.0), None);
        b.finish()
    };
    let plans = |entry: Entry3D, raised: (f64, f64), before: (f64, f64)| {
        let mut links = Links::PLANAR;
        links.approach.center_cutting = true;
        ls.planned_over(CARRIED, (entry, links), |old| Ok::<_, ()>(link(if old { before } else { raised }))).expect("a plan").1
    };
    let taken = |entry: Entry3D, raised: f64, before: f64| plans(entry, (-10.0, raised), (-10.0, before));
    assert!(taken(Entry3D::Ramp, 20.7, 21.02), "0.32 mm lower than the lifted link");
    assert!(taken(Entry3D::Plunge, 20.7, 21.02), "an asked plunge too");
    assert!(!taken(Entry3D::Ramp, 21.02, 21.02));
    assert!(!taken(Entry3D::Ramp, 21.0, 14.0), "the link of before ran under the stock");
    // Between other places: only the lowest link of each plan is compared.
    assert!(!plans(Entry3D::Ramp, (-8.0, 20.7), (-10.0, 21.02)), "the lowest link is that of both plans");
    assert!(plans(Entry3D::Ramp, (-8.0, 11.0), (-10.0, 21.02)), "a link under the lowest of before");
}

/// Only a centre-cutting tool with Plunge asked for, at the first entry
/// and at the pass starts, is not compared.
#[test]
fn only_an_asked_plunge_of_a_centre_cutting_tool_is_not_compared() {
    let (raised, before): (&[Dive], &[Dive]) = (&[(0.0, 21.0, 13.0)], &[(0.0, 14.0, 13.0)]);
    assert!(!takes_before(true, (Entry3D::Plunge, None), raised, Some(before)));
    assert!(!takes_before(true, (Entry3D::Plunge, Some(Entry3D::Plunge)), raised, Some(before)));
    assert!(takes_before(false, (Entry3D::Plunge, None), raised, Some(before)), "a tool that is not centre-cutting");
    assert!(takes_before(true, (Entry3D::Plunge, Some(Entry3D::Ramp)), raised, Some(before)), "another entry at the pass starts");
    assert!(takes_before(true, (Entry3D::Helix, Some(Entry3D::Plunge)), raised, Some(before)), "another first entry");
}

#[test]
fn a_refused_plan_over_the_stock_gives_the_plan_of_before_or_its_refusal() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let made = ls.planned_over(CARRIED, (Entry3D::Ramp, Links::PLANAR), |old| if old { Ok(dives(&[])) } else { Err("over the stock") });
    assert!(made.is_ok_and(|(_, old)| old), "the plan of before");
    let refused = ls.planned_over(CARRIED, (Entry3D::Ramp, Links::PLANAR), |old| Err::<Toolpath, _>(if old { "before" } else { "over the stock" }));
    assert_eq!(refused.err(), Some("before"), "the refusal of the plan of before");
}

/// `at` as moves from `(x, z)` to `(x, z)` on Y 0.
fn chain(at: &[Step]) -> Vec<Move> {
    let p = |(x, z): (f64, f64)| Point3::new(x, 0.0, z);
    at.iter().map(|&(kind, from, to)| Move::new(kind, p(from), p(to), (kind != MoveKind::Rapid).then_some(100.0))).collect()
}

/// `moves` after [`raise_links`] to Z 21 under a block from X `x0` to 50
/// with its top on `CARRIED`.
fn raised(moves: &[Move], x0: f64) -> Vec<Move> {
    let stock = crate::geometry::cube(Point3::new(x0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let mut out = moves.to_vec();
    raise_links(&mut out, 21.0, &Read { m: CARRIED, stock: &stock, prior: None, tool_r: 3.0 });
    out
}

/// A link at Z 15 under the stock, and a cut that goes on from its end.
/// Where the path has not cut the column of that end, the way down from
/// over the stock would be a feed into solid: no link rises.
#[test]
fn a_link_whose_way_down_is_solid_does_not_rise() {
    use MoveKind::{Feed, Rapid};
    let path = chain(&[(Feed, (-20.0, 15.0), (-10.0, 15.0)), (Rapid, (-10.0, 15.0), (10.0, 15.0)), (Feed, (10.0, 15.0), (20.0, 15.0))]);
    assert_eq!(raised(&path, -50.0), path);
}

/// Where the path has cut that column, the link rises and the tool comes
/// down the column at the feed.
#[test]
fn a_link_whose_way_down_is_cut_rises_and_is_fed_down() {
    use MoveKind::{Feed, Plunge, Rapid};
    let path = chain(&[(Feed, (-20.0, 15.0), (12.0, 15.0)), (Feed, (12.0, 15.0), (-10.0, 15.0)), (Rapid, (-10.0, 15.0), (10.0, 15.0)), (Feed, (10.0, 15.0), (20.0, 15.0))]);
    let want = chain(&[
        (Feed, (-20.0, 15.0), (12.0, 15.0)),
        (Feed, (12.0, 15.0), (-10.0, 15.0)),
        (Rapid, (-10.0, 15.0), (-10.0, 21.0)),
        (Rapid, (-10.0, 21.0), (10.0, 21.0)),
        (Plunge, (10.0, 21.0), (10.0, 15.0)),
        (Feed, (10.0, 15.0), (20.0, 15.0)),
    ]);
    assert_eq!(raised(&path, -50.0), want);
}

/// Where no material stood at the end of the link (the block ends at X 0),
/// the link rises and the tool comes down by a rapid: an uncut column in
/// air is no dive.
#[test]
fn a_link_that_ends_in_air_rises_and_comes_down_by_a_rapid() {
    use MoveKind::{Feed, Rapid};
    let path = chain(&[(Feed, (20.0, 15.0), (10.0, 15.0)), (Rapid, (10.0, 15.0), (-10.0, 15.0)), (Feed, (-10.0, 15.0), (-20.0, 15.0))]);
    let want = chain(&[
        (Feed, (20.0, 15.0), (10.0, 15.0)),
        (Rapid, (10.0, 15.0), (10.0, 21.0)),
        (Rapid, (10.0, 21.0), (-10.0, 21.0)),
        (Rapid, (-10.0, 21.0), (-10.0, 15.0)),
        (Feed, (-10.0, 15.0), (-20.0, 15.0)),
    ]);
    assert_eq!(raised(&path, 0.0), want);
}
