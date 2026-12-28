//! #8946: [`cuts_more`] on plans written by hand, under a block to Z 20
//! and a flat tool of radius 3. Provenance: our own fixtures; no vendor
//! material.

use super::*;

const TOP: f64 = 20.0;

/// A pass along X from -10 to 10 on `y`, from the height `.1` to `.2`.
type Pass = (f64, f64, f64);

fn cut(from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(from.0, from.1, from.2), Point3::new(to.0, to.1, to.2), Some(100.0))
}

/// The passes, each reached by a rapid from over the block.
fn passes(of: &[Pass]) -> Vec<Move> {
    let mut at = Point3::new(-10.0, 0.0, 30.0);
    let mut moves = Vec::new();
    for &(y, z0, z1) in of {
        for to in [Point3::new(at.x, at.y, 30.0), Point3::new(-10.0, y, 30.0), Point3::new(-10.0, y, z0)] {
            moves.push(Move::new(MoveKind::Rapid, at, to, None));
            at = to;
        }
        moves.push(cut((-10.0, y, z0), (10.0, y, z1)));
        at = Point3::new(10.0, y, z1);
    }
    moves
}

fn block() -> Vec<Triangle> {
    crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, TOP)).facets.to_vec()
}

fn more_with(raised: &[Move], before: &[Move], prior: Option<&Dexel>, nose: Option<f64>) -> bool {
    cuts_more(raised, before, &Start { stock: &block(), prior, tool_r: 3.0, nose })
}

fn more(raised: &[Pass], before: &[Pass]) -> bool {
    more_with(&passes(raised), &passes(before), None, Some(0.0))
}

#[test]
fn the_same_cuts_are_not_more() {
    let plan: &[Pass] = &[(0.0, 15.0, 15.0), (4.0, 15.0, 13.0)];
    assert!(!more(plan, plan));
    // Other rapids between the same cuts: nothing is cut otherwise.
    let mut lifted = passes(plan);
    lifted.insert(0, Move::new(MoveKind::Rapid, Point3::new(-10.0, 0.0, 30.0), Point3::new(-10.0, 0.0, 40.0), None));
    assert!(!more_with(&lifted, &passes(plan), None, Some(0.0)));
}

/// The same depth in fewer passes: each pass cuts deeper.
#[test]
fn a_larger_drop_for_each_pass_is_more() {
    let (by_one, by_one_and_a_half): (&[Pass], &[Pass]) = (&[(0.0, 19.0, 19.0), (0.0, 18.0, 18.0), (0.0, 17.0, 17.0)], &[(0.0, 18.5, 18.5), (0.0, 17.0, 17.0)]);
    assert!(more(by_one_and_a_half, by_one), "1.5 mm in one pass where the plan of before cuts 1 mm");
    assert!(!more(by_one, by_one_and_a_half), "smaller cuts down to the same floor");
}

/// A helix as half turns of radius 5 about the origin, `drop` lower with
/// each, from Z 20 down to Z 18, and one level turn there.
fn helix(drop: f64) -> Vec<Move> {
    let mut moves = Vec::new();
    let (mut x, mut z) = (5.0, TOP);
    for level in [false, true, true] {
        while level || z > 18.0 + 1e-9 {
            let to = if level { z } else { z - drop };
            let mut half = cut((x, 0.0, z), (-x, 0.0, to));
            half.arc = Some(crate::cl::ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: crate::cl::ArcPlane::Xy });
            moves.push(half);
            (x, z) = (-x, to);
            if level {
                break;
            }
        }
    }
    moves
}

#[test]
fn a_helix_that_drops_more_in_a_turn_is_more() {
    assert!(more_with(&helix(1.0), &helix(0.5), None, Some(0.0)));
    assert!(!more_with(&helix(0.5), &helix(1.0), None, Some(0.0)));
    assert!(!more_with(&helix(0.5), &helix(0.5), None, Some(0.0)));
}

#[test]
fn a_ramp_from_higher_cuts_no_more_and_a_ramp_from_lower_does() {
    let (high, low): (&[Pass], &[Pass]) = (&[(0.0, 20.0, 13.0)], &[(0.0, 14.0, 13.0)]);
    assert!(!more(high, low), "the higher ramp is over the lower one at each place");
    assert!(more(low, high));
}

#[test]
fn a_cut_where_the_plan_of_before_cuts_nothing_is_more() {
    let before: &[Pass] = &[(0.0, 15.0, 15.0)];
    assert!(more(&[(0.0, 15.0, 15.0), (20.0, 19.0, 19.0)], before), "1 mm of stock on Y 20 that the plan of before leaves");
    assert!(!more(&[(0.0, 15.0, 15.0), (20.0, 20.5, 20.5)], before), "a pass in the air over the block");
    assert!(!more(&[(0.0, 15.0, 15.0), (60.0, 19.0, 19.0)], before), "a pass beside the block");
}

#[test]
fn a_place_that_is_left_lower_is_more() {
    let before: &[Pass] = &[(0.0, 15.0, 15.0)];
    assert!(more(&[(0.0, 17.5, 17.5), (0.0, 15.0, 15.0), (0.0, 12.5, 12.5)], before), "smaller cuts, but 2.5 mm lower at the end");
    assert!(!more(&[(0.0, 17.5, 17.5), (0.0, 15.0, 15.0)], before));
}

/// A feed straight down is no sideways cut: the dives of the two plans are
/// compared by their own rule. One plunge of 7 mm, or the same in two, to
/// the same floor, is not more.
#[test]
fn a_feed_straight_down_is_no_sideways_cut() {
    let down = |stops: &[f64]| {
        let mut moves = vec![Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 30.0), Point3::new(0.0, 0.0, TOP), None)];
        let mut z = TOP;
        for &to in stops {
            moves.push(cut((0.0, 0.0, z), (0.0, 0.0, to)));
            z = to;
        }
        moves
    };
    assert!(!more_with(&down(&[13.0]), &down(&[16.5, 13.0]), None, Some(0.0)));
    assert!(more_with(&down(&[12.0]), &down(&[16.5, 13.0]), None, Some(0.0)), "1 mm lower at the end");
}

/// The cuts are compared to a micrometre, each of the two measures alone.
#[test]
fn a_hundredth_of_a_millimetre_more_is_more() {
    let before: &[Pass] = &[(0.0, 19.0, 19.0), (0.0, 18.0, 18.0)];
    assert!(more(&[(0.0, 18.99, 18.99), (0.0, 18.0, 18.0)], before), "a cut of 1.01 mm, the same floor");
    assert!(more(&[(0.0, 19.0, 19.0), (0.0, 18.5, 18.5), (0.0, 17.99, 17.99)], before), "no deeper cut, the floor 0.01 mm lower");
    assert!(!more(&[(0.0, 19.0, 19.0), (0.0, 18.5, 18.5), (0.0, 18.0, 18.0)], before));
}

/// The cuts that both plans have, in another order: no move is odd, yet a
/// place under both passes is cut otherwise.
#[test]
fn the_shared_cuts_in_another_order_are_read_too() {
    let (high_first, low_first): (&[Pass], &[Pass]) = (&[(0.0, 18.0, 18.0), (2.0, 15.0, 15.0)], &[(2.0, 15.0, 15.0), (0.0, 18.0, 18.0)]);
    assert!(more(low_first, high_first), "5 mm in one pass where the plan of before cuts 2 mm and 3 mm");
    assert!(!more(high_first, low_first));
}

/// The program ahead cut a trough along Y 20 down to Z 10, 8 mm wide.
fn trough() -> Dexel {
    let mut grid = Dexel::block(-50.0, -50.0, 50.0, 50.0, TOP, 0.5).expect("grid");
    grid.cut_chord(Point3::new(-30.0, 20.0, 10.0), Point3::new(30.0, 20.0, 10.0), 4.0);
    grid
}

#[test]
fn a_pass_through_what_the_program_ahead_cut_is_not_more() {
    let (raised, before) = (passes(&[(0.0, 15.0, 15.0), (20.0, 12.0, 12.0)]), passes(&[(0.0, 15.0, 15.0)]));
    assert!(more_with(&raised, &before, None, Some(0.0)), "in the full block the pass on Y 20 cuts");
    assert!(!more_with(&raised, &before, Some(&trough()), Some(0.0)), "in the trough it cuts nothing");
    let (beside, grid) = (passes(&[(0.0, 15.0, 15.0), (-20.0, 12.0, 12.0)]), trough());
    assert!(more_with(&beside, &before, Some(&grid), Some(0.0)), "beside the trough the block stands");
}

/// At the rim of what the program ahead cut, a place is read with the
/// highest and with the lowest column around it. The program ahead took
/// Y under 0 down to Z 12; both plans pass on Y 3.2 and reach Y 0.2. In
/// the full block the plan over the stock cuts less (5 mm twice, 9 mm
/// before). With the rim place at Z 12 it cuts 2 mm where the plan of
/// before cuts 1 mm twice: worse in one reading is worse.
#[test]
fn a_place_at_the_rim_of_an_earlier_cut_is_read_high_and_low() {
    let mut grid = Dexel::block(-50.0, -50.0, 50.0, 50.0, TOP, 0.5).expect("grid");
    grid.cut_chord(Point3::new(-30.0, -10.0, 12.0), Point3::new(30.0, -10.0, 12.0), 10.0);
    let (raised, before) = (passes(&[(3.2, 15.0, 15.0), (3.2, 10.0, 10.0)]), passes(&[(3.2, 11.0, 11.0), (3.2, 10.0, 10.0)]));
    assert!(!more_with(&raised, &before, None, Some(0.0)), "in the full block");
    assert!(more_with(&raised, &before, Some(&grid), Some(0.0)), "with the rim place read low");
    // And the high reading stands beside the low one: away from the rim
    // the block is full, and a deeper cut there is more.
    assert!(more_with(&before, &raised, Some(&grid), Some(0.0)), "9 mm in one pass in the full block");
}

/// The other side of the two readings: the program ahead took all but a
/// strip of one column on Y 0 to 0.5 down to Z 12. On the strip, read high
/// (Z 20), the plan over the stock cuts 9 mm in one pass where the plan of
/// before cuts 5 mm twice; read low, and beside the strip, it cuts less.
#[test]
fn a_strip_that_an_earlier_cut_left_is_read_high_too() {
    let mut grid = Dexel::block(-50.0, -50.0, 50.0, 50.0, TOP, 0.5).expect("grid");
    grid.cut_chord(Point3::new(-30.0, -10.0, 12.0), Point3::new(30.0, -10.0, 12.0), 10.0);
    grid.cut_chord(Point3::new(-30.0, 10.5, 12.0), Point3::new(30.0, 10.5, 12.0), 10.0);
    let (raised, before) = (passes(&[(3.2, 11.0, 11.0), (3.2, 10.0, 10.0)]), passes(&[(3.2, 15.0, 15.0), (3.2, 10.0, 10.0)]));
    assert!(more_with(&raised, &before, Some(&grid), Some(0.0)), "on the strip, read high");
    grid.cut_chord(Point3::new(-30.0, 0.25, 12.0), Point3::new(30.0, 0.25, 12.0), 0.5);
    assert!(!more_with(&raised, &before, Some(&grid), Some(0.0)), "with the strip cut too");
}

/// The lattice is 0.1 mm: a pass 0.15 mm to the side cuts a strip of
/// places that the pass of before leaves.
#[test]
fn a_pass_a_little_to_the_side_cuts_new_places() {
    assert!(more(&[(0.15, 15.0, 15.0)], &[(0.0, 15.0, 15.0)]));
    assert!(more(&[(-0.15, 15.0, 15.0)], &[(0.0, 15.0, 15.0)]));
}

#[test]
fn a_tool_end_that_is_not_read_keeps_only_the_same_cuts() {
    let (high, low) = (passes(&[(0.0, 20.0, 13.0)]), passes(&[(0.0, 14.0, 13.0)]));
    assert!(!more_with(&high, &low, None, Some(0.0)));
    assert!(more_with(&high, &low, None, None), "another cut by an end that is not read");
    assert!(!more_with(&high, &high, None, None), "the same cuts");
}

/// A bull-nose of radius 3 with a corner of 1: flat to 2 mm from the axis,
/// then the corner's arc, 1 mm up at the rim.
#[test]
fn the_corner_of_a_bull_nose_stands_higher_over_a_place() {
    let (a, b) = (Point3::new(-10.0, 0.0, 15.0), Point3::new(10.0, 0.0, 15.0));
    let over = |y: f64, nose: f64| end_over(a, b, Point2::new(0.0, y), 3.0, nose);
    assert_eq!(over(0.0, 1.0), 15.0);
    assert_eq!(over(2.0, 1.0), 15.0);
    assert!((over(2.5, 1.0) - (16.0 - 0.75f64.sqrt())).abs() < 1e-12, "{}", over(2.5, 1.0));
    assert!((over(3.0, 1.0) - 16.0).abs() < 1e-12);
    assert_eq!(over(3.0, 0.0), 15.0, "a flat end");
    assert!(over(3.01, 1.0).is_infinite() && over(3.01, 0.0).is_infinite(), "beside the tool");
    // On a slope the lowest point of the end over the place is found.
    let down = |nose: f64| end_over(Point3::new(-10.0, 0.0, 16.0), Point3::new(10.0, 0.0, 14.0), Point2::new(0.0, 0.0), 3.0, nose);
    assert!((down(0.0) - 14.7).abs() < 1e-12, "the flat end's rim is past the place: {}", down(0.0));
    assert!(down(1.0) > 14.7 && down(1.0) < 15.0, "the corner is higher than the flat rim: {}", down(1.0));
}

/// Two passes that overlap from Y 2.5 to 3, on Y 0 at Z 17 and on Y 5.5 at
/// Z 17.2, in the two orders. A flat end cuts the overlap by 2.8 mm and
/// 0.2 mm, or by 3 mm at once: the higher pass first is not more. A
/// bull-nose with a corner of 1.5 stands higher over a place near its rim:
/// at Y 2.9 the higher pass first cuts 2.32 mm where the other order cuts
/// 2.04 mm and 0.28 mm. The corner is read.
#[test]
fn a_bull_nose_is_read_with_its_corner() {
    let (raised, before) = (passes(&[(5.5, 17.2, 17.2), (0.0, 17.0, 17.0)]), passes(&[(0.0, 17.0, 17.0), (5.5, 17.2, 17.2)]));
    assert!(!more_with(&raised, &before, None, Some(0.0)), "a flat end");
    assert!(more_with(&raised, &before, None, Some(1.5)), "a bull-nose");
}

#[test]
fn the_end_of_each_tool_kind() {
    let mut tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    assert_eq!(nose(&tool), Some(0.0));
    (tool.kind, tool.corner_r) = (ToolKind::BullNose, 1.5);
    assert_eq!(nose(&tool), Some(1.5));
    tool.corner_r = 9.0;
    assert_eq!(nose(&tool), Some(3.0), "no corner larger than the tool");
    tool.kind = ToolKind::BallNose;
    assert_eq!(nose(&tool), None);
}

/// A plan of level passes along X on Y 0, from over the block, each at
/// its height; the first is reached by a rapid.
fn level_passes(at: &[f64]) -> crate::cl::Toolpath {
    let mut b = crate::cl::PathBuilder::new(Point3::new(-10.0, 0.0, 30.0));
    for z in at {
        b.push(MoveKind::Rapid, Point3::new(10.0, 0.0, 30.0), None);
        b.push(MoveKind::Rapid, Point3::new(-10.0, 0.0, 30.0), None);
        b.push(MoveKind::Rapid, Point3::new(-10.0, 0.0, *z), None);
        b.push(MoveKind::Feed, Point3::new(10.0, 0.0, *z), Some(100.0));
    }
    b.finish()
}

/// [`LevelStock::planned_over`]: a plan over the stock that cuts deeper
/// sideways at a place keeps the plan of before: the same depth in two passes of 1.5 mm where the plan
/// of before takes three of 1 mm. No dive, no link and no rapid differs in
/// what the other rules read. The program ahead is read: where it took
/// that stock, neither plan cuts it and the plan over the stock stands.
#[test]
fn a_plan_that_cuts_deeper_sideways_keeps_the_plan_of_before() {
    let stock = block();
    let ls = super::super::level_stock::LevelStock { upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true, top: Some(TOP), tool_r: 3.0, doubt: None };
    let old = |raised: &[f64], before: &[f64], end: (Option<f64>, Option<&Dexel>)| ls.planned_over((TOP, TOP), end, |old| Ok::<_, ()>(level_passes(if old { before } else { raised }))).expect("a plan").1;
    let (by_one, by_one_and_a_half): (&[f64], &[f64]) = (&[19.0, 18.0, 17.0], &[18.5, 17.0]);
    assert!(old(by_one_and_a_half, by_one, (Some(0.0), None)), "1.5 mm in a pass where the plan of before cuts 1 mm");
    assert!(!old(by_one, by_one_and_a_half, (Some(0.0), None)), "smaller cuts to the same depth");
    assert!(!old(by_one, by_one, (Some(0.0), None)));
    let mut ahead = Dexel::block(-50.0, -50.0, 50.0, 50.0, TOP, 0.5).expect("grid");
    ahead.cut_chord(Point3::new(-30.0, 0.0, 17.0), Point3::new(30.0, 0.0, 17.0), 6.0);
    assert!(!old(by_one_and_a_half, by_one, (Some(0.0), Some(&ahead))), "the program ahead cut that stock");
    assert!(!old(by_one, by_one, (None, None)) && !old(by_one_and_a_half, by_one_and_a_half, (None, None)), "the same cuts, whatever the tool end");
    assert!(old(by_one, by_one_and_a_half, (None, None)), "other cuts by a tool end that is not read");
}
