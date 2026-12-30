//! The Ramp arm of the 3-D ladder with no ramp angle (#10184), on
//! hand-built levels.
//! Gate map: covers camcraft_motion::machining3d (descent, descent_ramp,
//! reentry).
//! Provenance: our own tests; no vendor material.

use super::super::descent::{Ask, descend, start};
use super::super::descent_retry::tests::{ask, base_params, ctx, rect};
use super::super::level_ctx::LevelCtx;
use super::super::params::Entry3D;
use super::super::reentry::reenter;
use super::super::rest_standing::StockNow;
use crate::approach::{CENTER_CUT_REFUSAL, RAMP_ENTRY_REFUSAL};
use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{Backend, Stock};

/// The steepest straight feed down of `moves`, in degrees.
fn steepest(moves: &[Move]) -> f64 {
    let feeds = moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none() && m.to.z < m.from.z - 1e-9 && m.to.z < 10.0 - 1e-6);
    feeds.map(|m| (m.from.z - m.to.z).atan2((m.to.x - m.from.x).hypot(m.to.y - m.from.y)).to_degrees()).fold(0.0, f64::max)
}

/// #10184: a Ramp with no angle whose chord is steep zig-zags along the
/// first cut at the default angle, whatever angle the level link has, and
/// `start` aims a keep-down link there.
#[test]
fn a_steep_chord_with_no_ramp_angle_zigzags_at_the_default_angle() {
    let cen = rect(0.0, 0.0, 12.0, 6.0);
    let passes = [vec![Point2::new(5.0, 3.0), Point2::new(11.0, 3.0)]];
    let mut p = base_params(Entry3D::Ramp, 0.0);
    p.links.ramp_angle = 30.0;
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, Point2::new(5.0, 3.0), &passes[0]);
    let leg = Point2::new(1.0, 3.0);
    assert_eq!(start(&lvl, &a, leg), a.entry, "the link reaches the ramp's own start");
    let mut b = PathBuilder::new(Point3::new(leg.x, leg.y, 16.0));
    descend(&mut b, &lvl, &a);
    let deg = steepest(b.moves());
    assert!(deg > 2.9 && deg <= 3.0 + 1e-6, "{deg}: {:?}", b.moves());
    assert!(b.notes().is_empty(), "{:?}", b.notes());
    let end = b.at();
    assert_eq!((end.x, end.y, end.z), (5.0, 3.0, 9.3));
}

/// #10184: with no ramp and no helix the operation is refused by name: by
/// the ramp's own refusal, or by the centre-cutting law; nothing is fed down.
#[test]
fn a_ramp_with_no_angle_and_no_room_is_refused_by_name() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    for (centre, why) in [(true, RAMP_ENTRY_REFUSAL), (false, CENTER_CUT_REFUSAL)] {
        for restart in [false, true] {
            let mut p = base_params(Entry3D::Ramp, 0.0);
            p.links.approach.center_cutting = centre;
            let lvl = ctx(&cen, &passes, &p);
            let a = Ask { restart, ..ask(Entry3D::Ramp, Point2::new(0.2, 0.2), &passes[0]) };
            let mut b = PathBuilder::new(Point3::new(0.1, 0.2, 16.0));
            descend(&mut b, &lvl, &a);
            assert!(b.notes().iter().any(|n| n.starts_with(why)), "{centre} {restart}: {:?}", b.notes());
            assert!(b.moves().iter().all(|m| m.kind == MoveKind::Rapid), "{centre} {restart}: {:?}", b.moves());
        }
    }
}

/// #10184: a pass start inside a level with no room for a ramp or a helix.
/// Only the closing leg of the own rest passes keeps the named plunge
/// there, through at most one stepdown (0.7 mm; #8610). A deeper bite, the
/// stock of the program ahead and a plain level are refused by name.
#[test]
fn only_a_closing_leg_keeps_the_plunge_at_a_restart_and_through_one_stepdown() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    let p = base_params(Entry3D::Ramp, 0.0);
    for (what, stock_top, whole, kept) in [
        ("closing leg, 0.7 mm", Some(10.0), false, true),
        ("closing leg, 1.7 mm", Some(11.0), false, false),
        ("the program ahead, 0.7 mm", Some(10.0), true, false),
        ("a plain level", None, false, false),
    ] {
        let st = Stock::block(Backend::Column, -10.0, -10.0, 10.0, 10.0, stock_top.unwrap_or(10.0), 0.5).expect("block");
        let cols = st.columns().expect("columns");
        let now = StockNow::new();
        let lvl = LevelCtx { rest: stock_top.map(|_| &cols), rest_whole: whole, now: Some(&now), ..ctx(&cen, &passes, &p) };
        let a = Ask { restart: true, ..ask(Entry3D::Plunge, Point2::new(0.2, 0.2), &passes[0]) };
        let mut b = PathBuilder::new(Point3::new(0.2, 0.2, 16.0));
        now.mark(&b);
        let re = reenter(&mut b, &lvl, &a, Entry3D::Ramp, &[]);
        let said = |w: &str| b.notes().iter().any(|n| n.contains(w));
        assert_eq!(re.is_none(), kept, "{what}: {:?}", b.notes());
        assert_eq!((said("plunged there"), said(RAMP_ENTRY_REFUSAL)), (kept, !kept), "{what}: {:?}", b.notes());
        assert!(b.moves().iter().all(|m| m.kind == MoveKind::Rapid), "{what}: {:?}", b.moves());
    }
}

/// #10184: a column that an earlier cut at the level cleared is not stock:
/// the dive stands in there, named, and the operation is not refused.
#[test]
fn a_ramp_with_no_angle_and_no_room_dives_only_down_a_cleared_column() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    let p = base_params(Entry3D::Ramp, 0.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, Point2::new(0.2, 0.2), &passes[0]);
    let mut b = PathBuilder::new(Point3::new(-5.0, -0.8, 9.3));
    for (x, y) in [(5.0, -0.8), (5.0, 0.2), (-5.0, 0.2), (-5.0, 1.2), (5.0, 1.2)] {
        b.push(MoveKind::Feed, Point3::new(x, y, 9.3), Some(400.0));
    }
    b.push(MoveKind::Rapid, Point3::new(5.0, 1.2, 16.0), None);
    descend(&mut b, &lvl, &a);
    assert!(b.notes().iter().any(|n| n.contains("axial dive on the floor instead")), "{:?}", b.notes());
    assert!(!b.notes().iter().any(|n| n.starts_with("entry refused")), "{:?}", b.notes());
}
