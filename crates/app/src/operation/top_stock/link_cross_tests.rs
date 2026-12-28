//! #8946: which plan `LevelStock::planned_over` takes - the one with the
//! links over the carried stock, or the one with the links of before. The
//! two plans are stubs: paths written by hand under a carried top of Z 20.
//! Provenance: our own fixtures; no vendor material.

use super::*;
use crate::cl::PathBuilder;
use crate::geometry::Point3;

const CARRIED: f64 = 20.0;
/// A flat end mill, and no program ahead.
const FLAT: (Option<f64>, Option<&Dexel>) = (Some(0.0), None);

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

/// Whether the plan of before was taken, under an uncut block to `CARRIED`.
fn takes_before(raised: &[Dive], before: Option<&[Dive]>) -> bool {
    takes_before_under(CARRIED, raised, before)
}

/// [`takes_before`] where the uncut block stood to `block` and the program
/// ahead lowered it to `CARRIED`.
fn takes_before_under(block: f64, raised: &[Dive], before: Option<&[Dive]>) -> bool {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let (path, old) = ls
        .planned_over((CARRIED, block), FLAT, |old| match (old, before) {
            (false, _) => Ok(dives(raised)),
            (true, Some(before)) => Ok(dives(before)),
            (true, None) => Err("refused"),
        })
        .expect("a plan");
    assert_eq!(path.moves.len(), dives(if old { before.expect("made") } else { raised }).moves.len(), "the path is the plan that was taken");
    old
}

#[test]
fn a_plan_with_no_dive_is_taken_without_the_plan_of_before() {
    assert!(!takes_before(&[], None));
    // Down a column in air over the carried top: no dive.
    assert!(!takes_before(&[(0.0, 28.0, 21.0)], None));
}

#[test]
fn a_longer_dive_keeps_the_plan_of_before() {
    // 1 mm from the retract plane, 7 mm from over the stock.
    assert!(takes_before(&[(0.0, 21.0, 13.0)], Some(&[(0.0, 14.0, 13.0)])));
    // The same run under the carried top: the plan over the stock.
    assert!(!takes_before(&[(0.0, 21.0, 13.0)], Some(&[(0.0, 20.0, 13.0)])));
}

/// The dives are compared to a micrometre: a dive that is 0.05 mm longer
/// from over the stock keeps the plan of before.
#[test]
fn a_dive_that_is_a_twentieth_of_a_millimetre_longer_keeps_the_plan_of_before() {
    assert!(takes_before(&[(0.0, 14.05, 13.0)], Some(&[(0.0, 14.0, 13.0)])));
    assert!(!takes_before(&[(0.0, 14.0, 13.0)], Some(&[(0.0, 14.0, 13.0)])));
}

/// The verifier judges a plunge against the uncut block, also where the
/// program ahead lowered the stock under it. So the air between the two
/// counts: a dive that starts higher in that air is a longer dive.
#[test]
fn a_dive_that_starts_higher_under_the_top_of_the_uncut_block_keeps_the_plan_of_before() {
    let (raised, before): (&[Dive], &[Dive]) = (&[(0.0, 21.5, 13.0)], &[(0.0, 20.0, 13.0)]);
    assert!(takes_before_under(22.0, raised, Some(before)), "1.5 mm more under the block top");
    assert!(!takes_before_under(CARRIED, raised, Some(before)), "air over the block is no dive");
}

/// A plan that comes down by a rapid to `z` at X `x`, in stock that no move
/// has cut, after a rapid at Z 14 to X 8.
fn rapid_down(x: f64, z: f64) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(-40.0, 0.0, 30.0));
    b.push(MoveKind::Rapid, Point3::new(-40.0, 0.0, 14.0), None);
    b.push(MoveKind::Rapid, Point3::new(8.0, 0.0, 14.0), None);
    b.push(MoveKind::Rapid, Point3::new(8.0, 0.0, 30.0), None);
    b.push(MoveKind::Rapid, Point3::new(x, 0.0, 30.0), None);
    b.push(MoveKind::Rapid, Point3::new(x, 0.0, z), None);
    b.finish()
}

/// A plan over the stock that comes down by a rapid into a column that is
/// not proved open keeps the plan of before, unless a rapid of that plan
/// comes to the same place that low: no rapid into stock at a new place.
#[test]
fn a_rapid_down_an_uncut_column_at_a_new_place_keeps_the_plan_of_before() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let old = |x: f64, z: f64| ls.planned_over((CARRIED, CARRIED), FLAT, |old| Ok::<_, ()>(if old { rapid_down(-40.0, 14.0) } else { rapid_down(x, z) })).expect("a plan").1;
    assert!(old(5.0, 14.0), "a place where the plan of before has no rapid");
    assert!(old(8.0, 13.5), "lower than the rapid of before at that place");
    assert!(!old(8.0, 14.0), "where a rapid of before ends that low");
    assert!(!old(5.0, CARRIED), "a rapid that ends at the top of the stock");
}

/// A cut along Y 1 at Z 13, then a feed straight down at the origin from
/// `from`: the cut opened the core of that column (the axis is 1 mm from
/// its centre line, tool radius 3) and left the rim on Y under -2.
fn dive_beside_a_cut(from: f64) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(-40.0, 1.0, 30.0));
    b.push(MoveKind::Plunge, Point3::new(-40.0, 1.0, 13.0), Some(100.0));
    b.push(MoveKind::Feed, Point3::new(20.0, 1.0, 13.0), Some(100.0));
    b.push(MoveKind::Rapid, Point3::new(20.0, 1.0, 30.0), None);
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 30.0), None);
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, from), None);
    b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, 13.0), Some(100.0));
    b.finish()
}

/// A way down a column whose core is cut and whose rim stands is a dive:
/// the full disc of the tool decides, for each tool. Longer from over the
/// stock, it keeps the plan of before.
#[test]
fn a_dive_down_a_cut_core_with_a_standing_rim_is_compared_too() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let last = dive_beside_a_cut(21.0);
    let done = last.moves.get(..last.moves.len() - 1).unwrap_or_default();
    assert!(!camcraft_motion::plunge_law::into_solid_at(done, Point2::new(0.0, 0.0), 13.0, CARRIED, 3.0), "the core of the column is cut");
    let taken = |raised: f64, before: f64| ls.planned_over((CARRIED, CARRIED), FLAT, |old| Ok::<_, ()>(dive_beside_a_cut(if old { before } else { raised }))).expect("a plan").1;
    assert!(taken(21.0, 14.0), "7 mm of rim from over the stock, 1 mm from the retract plane");
    assert!(!taken(14.0, 14.0), "the same feed");
}

#[test]
fn one_dive_more_keeps_the_plan_of_before() {
    let one: &[Dive] = &[(0.0, 14.0, 13.0)];
    assert!(takes_before(&[(0.0, 14.0, 13.0), (20.0, 13.5, 13.0)], Some(one)));
    assert!(!takes_before(one, Some(one)), "as many dives, as long: the plan over the stock");
    assert!(takes_before(&[(20.0, 14.0, 13.0)], Some(one)), "as many, as long, by a rapid into the stock at a new place");
}

#[test]
fn a_plan_of_before_that_is_refused_leaves_the_plan_over_the_stock() {
    assert!(!takes_before(&[(0.0, 21.0, 13.0)], None));
}

/// A longer dive that both plans have does not hide a dive that is longer
/// only over the stock: the dives are compared rank by rank.
#[test]
fn a_longer_dive_of_both_plans_does_not_hide_a_dive_that_is_longer_over_the_stock() {
    let first = (0.0, 21.0, 10.0);
    assert!(takes_before(&[first, (20.0, 21.0, 13.0)], Some(&[first, (20.0, 14.0, 13.0)])));
    assert!(!takes_before(&[first, (20.0, 14.0, 13.0)], Some(&[first, (20.0, 14.0, 13.0)])));
}

/// A link of before that was lifted (over a "Do not touch" item, with its
/// gap) is higher than the link over the stock between the same places:
/// the plan of before stands. A link of before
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
    let plans = |raised: (f64, f64), before: (f64, f64)| {
        ls.planned_over((CARRIED, CARRIED), FLAT, |old| Ok::<_, ()>(link(if old { before } else { raised }))).expect("a plan").1
    };
    let taken = |raised: f64, before: f64| plans((-10.0, raised), (-10.0, before));
    assert!(taken(20.7, 21.02), "0.32 mm lower than the lifted link");
    assert!(!taken(21.02, 21.02));
    assert!(!taken(21.0, 14.0), "the link of before ran under the stock");
    // Between other places: only the lowest link of each plan is compared.
    assert!(!plans((-8.0, 20.7), (-10.0, 21.02)), "the lowest link is that of both plans");
    assert!(plans((-8.0, 11.0), (-10.0, 21.02)), "a link under the lowest of before");
}

/// A plunge that is longer from over the stock keeps the plan of before,
/// whatever tool and entry: also the Plunge that was asked for, with a
/// centre-cutting tool. A program that the post held does not post with a
/// longer plunge.
#[test]
fn an_asked_plunge_of_a_centre_cutting_tool_is_compared_too() {
    let (raised, before): (&[Dive], &[Dive]) = (&[(0.0, 21.0, 13.0)], &[(0.0, 14.0, 13.0)]);
    assert!(takes_before(raised, Some(before)), "7 mm of solid from over the stock, 1 mm from the retract plane");
    assert!(!takes_before(before, Some(before)), "the same plunge");
}

#[test]
fn a_refused_plan_over_the_stock_gives_the_plan_of_before_or_its_refusal() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let made = ls.planned_over((CARRIED, CARRIED), FLAT, |old| if old { Ok(dives(&[])) } else { Err("over the stock") });
    assert!(made.is_ok_and(|(_, old)| old), "the plan of before");
    let refused = ls.planned_over((CARRIED, CARRIED), FLAT, |old| Err::<Toolpath, _>(if old { "before" } else { "over the stock" }));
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

/// The same link where the path has cut only the core of the column of
/// its end (a cut along Y 1, 1 mm beside it): the rim of the tool would
/// cut on the way down from over the stock. No link rises.
#[test]
fn a_link_whose_way_down_has_a_cut_core_and_a_standing_rim_does_not_rise() {
    use MoveKind::{Feed, Rapid};
    let p = |x: f64, y: f64| Point3::new(x, y, 15.0);
    let step = |kind: MoveKind, from: Point3, to: Point3| Move::new(kind, from, to, (kind != Rapid).then_some(100.0));
    let path = vec![
        step(Feed, p(-20.0, 1.0), p(12.0, 1.0)),
        step(Feed, p(12.0, 1.0), p(-10.0, 1.0)),
        step(Feed, p(-10.0, 1.0), p(-10.0, 0.0)),
        step(Rapid, p(-10.0, 0.0), p(10.0, 0.0)),
        step(Feed, p(10.0, 0.0), p(20.0, 0.0)),
    ];
    let done = path.get(..3).unwrap_or_default();
    assert!(!camcraft_motion::plunge_law::into_solid_at(done, Point2::new(10.0, 0.0), 15.0, f64::INFINITY, 3.0), "the core of the column is cut");
    assert_eq!(raised(&path, -50.0), path);
}

/// The way down a cut column after a raised link is fed at the feed of the
/// path's plunges (here 40, of a plunge later in the path), not at its
/// cutting feed (100).
#[test]
fn the_way_down_after_a_raised_link_has_the_plunge_feed() {
    use MoveKind::{Feed, Plunge, Rapid};
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let path = vec![
        Move::new(Feed, p(-20.0, 15.0), p(12.0, 15.0), Some(100.0)),
        Move::new(Feed, p(12.0, 15.0), p(-10.0, 15.0), Some(100.0)),
        Move::new(Rapid, p(-10.0, 15.0), p(10.0, 15.0), None),
        Move::new(Feed, p(10.0, 15.0), p(20.0, 15.0), Some(100.0)),
        Move::new(Rapid, p(20.0, 15.0), p(20.0, 21.0), None),
        Move::new(Rapid, p(20.0, 21.0), p(30.0, 21.0), None),
        Move::new(Plunge, p(30.0, 21.0), p(30.0, 15.0), Some(40.0)),
    ];
    let out = raised(&path, -50.0);
    let down: Vec<_> = out.iter().filter(|mv| mv.kind == Plunge && mv.to.x == 10.0).map(|mv| (mv.from.z, mv.to.z, mv.feed)).collect();
    assert_eq!(down, [(21.0, 15.0, Some(40.0))]);
}

/// A cut along Y `y` at Z 13, then, with `down`, a rapid at the origin down
/// to Z 13.5. Tool radius 3: on Y 1 the cut opened the core of that column
/// and left the rim on Y under -2; on Y 0 it opened the full disc.
fn rapid_beside_a_cut(y: f64, down: bool) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(-40.0, y, 30.0));
    b.push(MoveKind::Plunge, Point3::new(-40.0, y, 13.0), Some(100.0));
    b.push(MoveKind::Feed, Point3::new(20.0, y, 13.0), Some(100.0));
    b.push(MoveKind::Rapid, Point3::new(20.0, y, 30.0), None);
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 30.0), None);
    if down {
        b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 13.5), None);
    }
    b.finish()
}

/// A rapid down at a new place needs the full disc of the tool cut too:
/// down a column whose core is cut and whose rim stands, the plan of
/// before stands. The cuts of the two plans are the same.
#[test]
fn a_rapid_down_a_cut_core_with_a_standing_rim_keeps_the_plan_of_before() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let ls = LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(CARRIED), tool_r: 3.0, doubt: None };
    let last = rapid_beside_a_cut(1.0, true);
    let done = last.moves.get(..last.moves.len() - 1).unwrap_or_default();
    assert!(!camcraft_motion::plunge_law::into_solid_at(done, Point2::new(0.0, 0.0), 13.5, f64::INFINITY, 3.0), "the core of the column is cut");
    let old = |y: f64| ls.planned_over((CARRIED, CARRIED), FLAT, |old| Ok::<_, ()>(rapid_beside_a_cut(y, !old))).expect("a plan").1;
    assert!(old(1.0), "the rim stands under the rapid");
    assert!(!old(0.0), "the full disc is cut");
}

/// A link on Y 0 from X 20 to the origin at Z 12, under the carried stock,
/// then a cut from there. Before it the tool stood at the origin at Z
/// `stood`, by a feed straight down. [`raise_links`] with a plane of Z 25.
fn raised_over(stood: f64) -> (Vec<Move>, Vec<Move>) {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, CARRIED)).facets.to_vec();
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 30.0));
    b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, stood), Some(100.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 30.0), None);
    b.push(MoveKind::Rapid, Point3::new(20.0, 0.0, 30.0), None);
    b.push(MoveKind::Plunge, Point3::new(20.0, 0.0, 12.0), Some(100.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 12.0), None);
    b.push(MoveKind::Feed, Point3::new(-5.0, 0.0, 12.0), Some(100.0));
    let plain = b.finish().moves.to_vec();
    let mut moves = plain.clone();
    raise_links(&mut moves, 25.0, &Read { m: CARRIED, stock: &stock, prior: None, tool_r: 3.0 });
    (moves, plain)
}

/// The column the tool comes down from a raised link is proved open at the
/// height the tool goes down to, not at the carried top: a column that
/// the path cut only to Z 15 is no way down to Z 12. No link rises there.
#[test]
fn the_way_down_from_a_raised_link_is_proved_open_at_the_height_it_ends_at() {
    let (moves, plain) = raised_over(15.0);
    assert_eq!(moves, plain, "the column is cut to Z 15 only: the path of before");
    let (moves, plain) = raised_over(12.05);
    assert_eq!(moves, plain, "0.05 mm over the end of the way down");
    let (moves, plain) = raised_over(12.0);
    assert_ne!(moves, plain, "cut to Z 12: the link rises");
    assert!(moves.iter().any(|mv| mv.kind == MoveKind::Rapid && mv.from.z == 25.0 && mv.to.z == 25.0 && mv.to.x == 0.0), "it crosses at Z 25: {moves:?}");
}
