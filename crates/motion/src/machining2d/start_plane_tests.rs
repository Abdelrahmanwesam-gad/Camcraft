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
    link_beside(stub, cut.then_some(0.0))
}

/// [`link`] where the path has cut along the line Y `cut` under the
/// retract plane: on Y 0 through the axis of `START` (its full disc is
/// cut), on Y 1 beside it (tool radius 3: the core is cut, the rim stands).
fn link_beside(stub: &Stub, cut: Option<f64>) -> Vec<(MoveKind, [f64; 3])> {
    link_at(stub, cut.map(|y| (y, 9.0)))
}

/// [`link_beside`] where the path has cut along the line Y `cut.0` at the
/// height `cut.1`.
fn link_at(stub: &Stub, cut: Option<(f64, f64)>) -> Vec<(MoveKind, [f64; 3])> {
    let m = Motion::new(20.0, Some(RETRACT), 600.0, 200.0).with_arc_radius(6.0);
    let mut b = PathBuilder::approached(Point3::new(-9.0, 0.0, 20.0));
    if let Some((y, z)) = cut {
        b.push(MoveKind::Rapid, Point3::new(-9.0, y, 20.0), None);
        b.push(MoveKind::Plunge, Point3::new(-9.0, y, z), Some(200.0));
        b.push(MoveKind::Feed, Point3::new(9.0, y, z), Some(600.0));
        b.push(MoveKind::Rapid, Point3::new(9.0, y, RAISED), None);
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

/// The way down from over the stock needs the full disc of the tool cut,
/// for each tool: over a column whose core is cut and whose rim stands, the
/// tool is not fed down from the raised plane. A raised descent that stands
/// down more gives way to the link of before, move for move.
#[test]
fn a_column_with_a_cut_core_and_a_standing_rim_is_no_way_down() {
    let stub = Stub { raised: StandDown::Dive, main: StandDown::None, fed: StandDown::None, fed_rapids: false };
    assert!(!crate::plunge_law::into_solid_at(&[crate::cl::Move::new(MoveKind::Feed, Point3::new(-9.0, 1.0, 9.0), Point3::new(9.0, 1.0, 9.0), Some(600.0))], START, RETRACT, f64::INFINITY, 3.0), "the core is cut");
    assert_eq!(link_beside(&stub, Some(1.0)), of_before());
    let down = link_beside(&stub, Some(0.0));
    assert_eq!(down.get(..2), Some(&[(MoveKind::Rapid, [START.x, START.y, RAISED]), (MoveKind::Rapid, [START.x, START.y, RETRACT])][..]), "under the full disc of a cut the tool comes down by a rapid");
}

/// A raised descent that comes down by a rapid under the top of the carried
/// stock: over a column the path has not cut for the full disc of the tool
/// it gives way to the link of before, also where it stands down less; over
/// stock whose top is under the end of that rapid it stays.
#[test]
fn a_raised_descent_with_a_rapid_down_an_uncut_column_gives_way_to_the_link_of_before() {
    let run = |top: f64, raised: StandDown, main: StandDown| {
        let mut m = Motion::new(20.0, Some(RETRACT), 600.0, 200.0);
        m.links.approach.material_top = Some(top);
        let mut b = PathBuilder::approached(Point3::new(LEG.x, LEG.y, RAISED));
        let post = |b: &mut PathBuilder, plane: f64| {
            if plane == RAISED {
                b.push(MoveKind::Rapid, Point3::new(START.x, START.y, RAISED), None);
                b.push(MoveKind::Rapid, Point3::new(START.x, START.y, RETRACT + 1.0), None);
            }
            b.push(MoveKind::Feed, Point3::new(START.x, START.y, plane - 2.0), Some(600.0));
            (Cuts::new(), if plane == RAISED { raised } else { main }, START)
        };
        main_level_link(&mut b, LEG, RAISED, Some(RETRACT), &m, post);
        b.moves().iter().map(|mv| (mv.kind, [mv.to.x, mv.to.y, mv.to.z])).collect::<Vec<_>>()
    };
    assert_eq!(run(RAISED - 1.0, StandDown::None, StandDown::None), of_before());
    assert_eq!(run(RAISED - 1.0, StandDown::None, StandDown::Dive), of_before(), "main's link, also where it stands down more");
    assert_eq!(run(RETRACT + 1.0, StandDown::None, StandDown::None).len(), 3, "a rapid that ends at the top of the stock is no rapid into it");
}

/// The column of the way down is proved open at the retract plane, where
/// the rapid down it ends, not at the plane the tool crosses on: a column
/// that the path cut only to Z 12 (the retract plane is Z 10, the raised
/// plane Z 14) is no way down. The link is the one of before.
#[test]
fn the_way_down_a_level_link_is_proved_open_at_the_retract_plane() {
    let stub = Stub { raised: StandDown::Dive, main: StandDown::None, fed: StandDown::None, fed_rapids: false };
    assert_eq!(link_at(&stub, Some((0.0, 12.0))), of_before(), "cut to Z 12 only");
    assert_eq!(link_at(&stub, Some((0.0, RETRACT + 0.05))), of_before(), "0.05 mm over the retract plane");
    let down = link_at(&stub, Some((0.0, RETRACT)));
    assert_eq!(down.get(..2), Some(&[(MoveKind::Rapid, [START.x, START.y, RAISED]), (MoveKind::Rapid, [START.x, START.y, RETRACT])][..]), "cut to the retract plane");
}

/// [`push_restart`] at a pass start `s` = (20, 15) of a level under a floor
/// at Z 11, the retract plane Z 12, carried stock to Z 20 (the link crosses
/// at Z 20), a plunge entry with a plunge height of 0.5 mm. The path has
/// cut along Y 15 through `s` at the height `cut`. The moves of the link,
/// after the tool stood at (5, 5).
fn restart(cut: f64) -> Vec<(MoveKind, [f64; 3])> {
    use super::super::levels::Cert;
    use crate::geo2d::{Loop, Region};
    use crate::links::{Approach, Link, Links};
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0), Point2::new(40.0, 30.0), Point2::new(0.0, 30.0)];
    let Ok(region) = Loop::new(pts).and_then(|l| Region::new(vec![l])) else {
        panic!("region");
    };
    let (cen, s, leg) = (Cert::Region(&region), Point2::new(20.0, 15.0), Point2::new(5.0, 5.0));
    let passes = vec![vec![s, Point2::new(35.0, 15.0)]];
    let l = Lvl { cen: &cen, passes: &passes, pass: &passes[0], walk: None, mat_top: 11.0, lift_mat_top: 11.0 };
    let approach = Approach { center_cutting: true, plunge_height: 0.5, material_top: Some(20.0), ..Approach::DEFAULT };
    let m = Motion::new(35.0, Some(12.0), 600.0, 200.0).with_links(Links { approach, pass: Link::Retract, ..Links::PLANAR }, 2.0).with_arc_radius(6.0).over_carried();
    assert_eq!((m.hop_z, m.low_hop), (20.5, 12.0), "the link crosses over the stock");
    let mut b = PathBuilder::approached(Point3::new(10.0, 15.0, 35.0));
    b.push(MoveKind::Plunge, Point3::new(10.0, 15.0, cut), Some(200.0));
    b.push(MoveKind::Feed, Point3::new(30.0, 15.0, cut), Some(600.0));
    b.push(MoveKind::Rapid, Point3::new(30.0, 15.0, m.hop_z), None);
    b.push(MoveKind::Rapid, Point3::new(leg.x, leg.y, m.hop_z), None);
    let n0 = b.moves_len();
    push_restart(&mut b, &l, leg, 9.0, m.hop_z, &m, |_, _, _| Descent::Plunge(s));
    b.moves().get(n0..).unwrap_or_default().iter().map(|mv| (mv.kind, [mv.to.x, mv.to.y, mv.to.z])).collect()
}

/// The column of a pass start is proved open at the height the tool is fed
/// down to (the plunge height over the floor above, Z 11.5), not at the
/// plane it crosses on: where the path cut that column only to Z 15, or to
/// Z 11.8, the tool is not fed down it from over the stock. And the raised
/// arm comes down that column by a rapid, under the top of the stock: the
/// link is the one of before, down the column the tool came up and over at
/// the retract plane.
#[test]
fn the_column_of_a_pass_start_is_proved_open_at_the_height_the_tool_is_fed_to() {
    for cut in [15.0, 11.8] {
        let link = restart(cut);
        assert_eq!(link.get(..2), Some(&[(MoveKind::Rapid, [5.0, 5.0, 12.0]), (MoveKind::Rapid, [20.0, 15.0, 12.0])][..]), "cut to Z {cut}: the link of before: {link:?}");
    }
    let link = restart(11.5);
    assert_eq!(link.get(..2), Some(&[(MoveKind::Rapid, [20.0, 15.0, 20.5]), (MoveKind::Plunge, [20.0, 15.0, 11.5])][..]), "cut to Z 11.5: over the stock, and fed down the open column: {link:?}");
}
