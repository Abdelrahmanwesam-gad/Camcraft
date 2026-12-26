//! #8946: the choice of [`main_level_link`] between the link over the
//! carried stock and the link of the retract plane, with a stub for the
//! descent: each plan it is asked for posts one marked cut and says how
//! far it stood down.
//! Provenance: our own fixtures; no vendor material.

use super::*;

const RETRACT: f64 = 10.0;
const RAISED: f64 = 14.0;
const LEG: Point2 = Point2 { x: 0.0, y: 0.0 };
/// Where the descent starts, beside the leg.
const START: Point2 = Point2 { x: 5.0, y: 0.0 };

/// How far each plan stands down: from the raised plane, from the retract
/// plane, and from the retract plane after the tool came down the column.
struct Stub {
    raised: StandDown,
    main: StandDown,
    fed: StandDown,
    /// The plan that comes down the column rapids sideways under the lift.
    fed_rapids: bool,
}

/// The moves that the link posted after the tool stood at `LEG`. With
/// `cut`, the path has cut the column of `START` down to the retract plane.
fn link(stub: &Stub, cut: bool) -> Vec<(MoveKind, [f64; 3])> {
    let m = Motion::new(20.0, Some(RETRACT), 600.0, 200.0).with_arc_radius(6.0);
    let mut b = PathBuilder::approached(Point3::new(-9.0, 0.0, 20.0));
    if cut {
        b.push(MoveKind::Plunge, Point3::new(-9.0, 0.0, 9.0), Some(200.0));
        b.push(MoveKind::Feed, Point3::new(9.0, 0.0, 9.0), Some(600.0));
        b.push(MoveKind::Rapid, Point3::new(9.0, 0.0, RAISED), None);
    }
    b.push(MoveKind::Rapid, Point3::new(LEG.x, LEG.y, RAISED), None);
    let n0 = b.moves_len();
    let post = |b: &mut PathBuilder, plane: f64| {
        let at = b.at();
        let down_the_column = plane == RETRACT && at.x == START.x;
        if down_the_column && stub.fed_rapids {
            b.push(MoveKind::Rapid, Point3::new(START.x + 1.0, START.y, plane), None);
        }
        b.push(MoveKind::Feed, Point3::new(START.x, START.y, plane - 2.0), Some(600.0));
        let stood = if plane == RAISED {
            stub.raised
        } else if down_the_column {
            stub.fed
        } else {
            stub.main
        };
        (Cuts::new(), stood, START)
    };
    main_level_link(&mut b, LEG, RAISED, Some(RETRACT), &m, post);
    b.moves().get(n0..).unwrap_or_default().iter().map(|mv| (mv.kind, [mv.to.x, mv.to.y, mv.to.z])).collect()
}

/// The link of before: down to the retract plane where the tool stood,
/// and the descent from there.
fn of_before() -> Vec<(MoveKind, [f64; 3])> {
    vec![(MoveKind::Rapid, [LEG.x, LEG.y, RETRACT]), (MoveKind::Feed, [START.x, START.y, RETRACT - 2.0])]
}

/// The link over the stock: the descent from the raised plane.
fn over_the_stock() -> Vec<(MoveKind, [f64; 3])> {
    vec![(MoveKind::Feed, [START.x, START.y, RAISED - 2.0])]
}

#[test]
fn a_raised_descent_that_stands_down_more_gives_way_to_the_link_of_before() {
    for raised in [StandDown::Fallback, StandDown::Dive, StandDown::Refused] {
        let stub = Stub { raised, main: StandDown::None, fed: StandDown::None, fed_rapids: false };
        assert_eq!(link(&stub, false), of_before(), "{raised:?} over an uncut column");
    }
}

#[test]
fn a_raised_descent_that_stands_down_less_stays_over_a_cut_column_too() {
    let stub = Stub { raised: StandDown::None, main: StandDown::Dive, fed: StandDown::Dive, fed_rapids: false };
    assert_eq!(link(&stub, true), over_the_stock());
    assert_eq!(link(&stub, false), over_the_stock());
}

#[test]
fn the_way_down_a_cut_column_is_taken_only_where_its_descent_stands_down_as_before() {
    let stub = Stub { raised: StandDown::Dive, main: StandDown::None, fed: StandDown::None, fed_rapids: false };
    let down = link(&stub, true);
    assert_eq!(down.first(), Some(&(MoveKind::Rapid, [START.x, START.y, RAISED])), "the tool crosses over the stock");
    assert_eq!(down.last(), Some(&(MoveKind::Feed, [START.x, START.y, RETRACT - 2.0])), "the descent of the retract plane");
    let stub = Stub { fed: StandDown::Fallback, ..stub };
    assert_eq!(link(&stub, true), of_before(), "the descent down the column stood down more");
}

#[test]
fn the_way_down_a_cut_column_is_not_taken_where_a_rapid_runs_under_the_lift() {
    let stub = Stub { raised: StandDown::Dive, main: StandDown::None, fed: StandDown::None, fed_rapids: true };
    assert_eq!(link(&stub, true), of_before());
}

#[test]
fn equal_descents_keep_the_link_over_the_stock_over_an_uncut_column() {
    let stub = Stub { raised: StandDown::None, main: StandDown::None, fed: StandDown::None, fed_rapids: false };
    assert_eq!(link(&stub, false), over_the_stock());
}
