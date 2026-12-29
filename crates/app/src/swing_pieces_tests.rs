//! A turn of a lone A table is read as the angle about X that the post writes (#9863).
//! Provenance: the rows of the issue; the shipped LinuxCNC and microARC machine files.

use super::*;
use crate::commands::{CreateSetup, GenerateOperation, ImportModel, SelectPost, SetSetupWcsFromPivot, SetStock, TagFixture};
use crate::fixture::FixtureBox;
use crate::fixture::a_turn_tests::{machine as a_table_with, seam_world};
use crate::geometry::cube;
use crate::schema::{Location, PostRef};
use crate::stock::StockShape;

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];
/// The two shipped machines whose one rotary is an A table, with their posts.
const SHIPPED: [(&str, &str); 2] = [("LinuxCNC 4-axis", "LinuxCNC"), ("Tormach 770MX + microARC 4", "Tormach PathPilot")];
/// The tip of each turn: over the bar of the operation, and clear of it.
const TIP: Point3 = Point3 { x: 0.0, y: 0.0, z: 40.0 };

fn shipped(name: &str) -> Machine {
    crate::machine::parse_mch(crate::posting::builtin_machine_text(name).expect("shipped")).expect("parses")
}

/// One move on the spot for each pose [A, B] of the letters.
fn turns(kind: MoveKind, poses: &[[f64; 2]]) -> Toolpath {
    let feed = (kind == MoveKind::Feed).then_some(500.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(kind, TIP, TIP, feed) }).collect())
}

/// A 1 mm box on the shank, 15 mm up the tool at `deg` about X.
fn on_the_tool(deg: f64) -> (Point3, Point3) {
    let (sin, cos) = deg.to_radians().sin_cos();
    let at = |d: f64| Point3::new(TIP.x + d, TIP.y - 15.0 * sin + d, TIP.z + 15.0 * cos + d);
    (at(-0.5), at(0.5))
}

/// The moves that strike a box that rides the part, by the function that the post gate calls.
fn struck(m: &Machine, path: &Toolpath, (min, max): (Point3, Point3)) -> Vec<usize> {
    let (world, _h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(m));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    crate::fixture_struck::warned_moves(&crate::fixture_struck::op_hits(&world, &op, path, &[FixtureBox { min, max }], &[], &[]).expect("judged"))
}

fn each_b() -> impl Iterator<Item = (MoveKind, f64)> {
    KINDS.into_iter().flat_map(|k| (-18..=18).map(move |i| (k, f64::from(i) * 10.0)))
}

/// Into the pole and out of it, for the 37 values of B at both poles.
#[test]
fn a_jaw_on_the_way_of_a_lone_a_table_is_struck_for_each_stated_b() {
    for (name, _) in SHIPPED {
        let m = shipped(name);
        for ((kind, b), pole) in each_b().flat_map(|c| [90.0, -90.0].map(|p| (c, p))) {
            let into = turns(kind, &[[0.0, 0.0], [pole, b]]);
            assert_eq!(struck(&m, &into, on_the_tool(pole / 2.0)), vec![1], "{name} {kind:?}: up to A{pole} B{b}");
            // A20 B180 is 160 degrees about X.
            let out = turns(kind, &[[pole, b], [pole / 90.0 * 20.0, 180.0]]);
            assert_eq!(struck(&m, &out, on_the_tool(pole / 90.0 * 125.0)), vec![1], "{name} {kind:?}: A{pole} B{b} to A160");
        }
    }
}

/// A jaw on the far side of the bar is off the way of the table, for each B.
#[test]
fn a_jaw_off_the_way_stays_clear() {
    let m = shipped("LinuxCNC 4-axis");
    for ((kind, b), pole) in each_b().flat_map(|c| [90.0, -90.0].map(|p| (c, p))) {
        let path = turns(kind, &[[0.0, 0.0], [pole, b], [0.0, 0.0]]);
        assert_eq!(struck(&m, &path, on_the_tool(-pole / 2.0)), Vec::<usize>::new(), "{kind:?}: A{pole} B{b}");
    }
}

/// Only a machine whose one rotary is an A table is read so, and only where the letters leave the way.
#[test]
fn the_other_machines_and_the_plain_turns_have_no_second_way() {
    let lone = shipped("LinuxCNC 4-axis");
    let to_pole = turns(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]);
    assert!(about_x(&lone, &to_pole).is_some());
    for with in ["b_on_a", "b_head"] {
        assert!(about_x(&a_table_with(Some(with)), &to_pole).is_none(), "{with}");
    }
    assert!(about_x(&crate::fixture_table_head::tests::endless_b_table(), &to_pole).is_none(), "an endless B table");
    for poses in [&[[0.0, 0.0], [60.0, 0.0], [-40.0, 0.0]][..], &[[90.0, 0.0]], &[[90.0, 0.0], [90.0, 130.0]], &[[30.0, 180.0], [70.0, 180.0]]] {
        assert!(about_x(&lone, &turns(MoveKind::Rapid, poses)).is_none(), "{poses:?}");
    }
    assert!(about_x(&lone, &turns(MoveKind::Rapid, &[[0.0, 0.0], [30.0, 40.0]])).is_none(), "off the YZ plane: the post refuses it");
}

/// The pieces join, take the short way, and a half turn is read on its two sides.
#[test]
fn a_turn_is_cut_into_pieces_of_one_degree_the_short_way() {
    let lone = shipped("LinuxCNC 4-axis");
    let about = |p: &Pieces| -> Vec<f64> { p.path.moves.iter().map(|m| angle_about_x(m.axis.expect("posed")).expect("in the plane")).collect() };
    // 160 degrees to -160 degrees: 40 degrees through 180, not 320 through 0.
    let seam = about_x(&lone, &turns(MoveKind::Rapid, &[[20.0, 180.0], [-20.0, -180.0]])).expect("the letters go through B 0");
    assert!(seam.path.moves.len() == 41 && about(&seam).iter().all(|t| t.abs() > 159.0), "{:?}", about(&seam));
    let quarter = about_x(&lone, &turns(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]])).expect("a way of its own");
    assert_eq!((quarter.source(0), quarter.source(1), quarter.source(90)), (None, Some(1), Some(1)));
    assert!(about(&quarter).windows(2).all(|w| (w[1] - w[0] - 1.0).abs() < 1e-6), "{:?}", about(&quarter));
    let half = about_x(&lone, &turns(MoveKind::Rapid, &[[0.0, 0.0], [0.0, 180.0]])).expect("a half turn");
    let at = about(&half);
    assert!(at.iter().any(|t| (t - 90.0).abs() < 1e-6) && at.iter().any(|t| (t + 90.0).abs() < 1e-6), "{at:?}");
}

/// The lines that turn A, and what the post says, for a job on `machine` with a jaw of 1 mm at `jaw`.
fn posted((machine, post): (&str, &str), b: f64, jaw: (Point3, Point3)) -> Result<Vec<String>, String> {
    let (world, mut h, _) = seam_world();
    crate::machine::set(&world, "m.mch", Some(&shipped(machine)));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
    let bar = Location { pos: Point3::new(-16.0, 0.0, -6.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 12.0, dz: 12.0 }, bar).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("jaw", cube(jaw.0, jaw.1)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut path = turns(MoveKind::Rapid, &[[0.0, 0.0], [0.0, 0.0], [90.0, b]]);
    // In over the jaw, down, and then the turn.
    let high = Point3::new(TIP.x, TIP.y, 60.0);
    (path.moves[0].from, path.moves[0].to, path.moves[1].from) = (high, high, high);
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    let posted = crate::posting::post_setup_unwritten(&world)?;
    Ok(posted.program.lines().filter(|l| l.contains(" A") && !l.contains('(')).map(str::to_owned).collect())
}

/// The whole application on each shipped machine: the posted line turns A alone to 90 degrees, and a jaw on
/// that way holds the post by name.
#[test]
fn a_job_on_each_shipped_machine_is_held_for_the_jaw_and_posts_a_alone() {
    for on in SHIPPED {
        for b in [0.0, 90.0, -120.0] {
            let lines = posted(on, b, on_the_tool(-45.0)).unwrap_or_else(|why| panic!("{on:?} B{b}: a clear jaw posts: {why}"));
            assert!(lines.last().is_some_and(|l| l.contains("A90") || l.contains("A-90")), "{on:?} B{b}: {lines:?}");
            assert!(lines.iter().all(|l| !l.contains('B')), "{on:?}: no B word: {lines:?}");
            let why = posted(on, b, on_the_tool(45.0)).expect_err("the jaw is on the way");
            assert!(why.contains("strikes a fixture") && why.contains("jaw"), "{on:?} B{b}: {why}");
        }
    }
}
