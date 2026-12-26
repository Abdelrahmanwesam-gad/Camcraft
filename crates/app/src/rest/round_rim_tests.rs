//! Pins of #9336: the box over a carried round holds the round, and only a
//! chain that starts on a round is read in a new way. Provenance: our own
//! synthetic fixtures; no vendor material.

use super::*;
use crate::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geo2d::Point2;
use crate::operation::{Height, OpParams, OpType, SrcRef, current_stamp, seed_params};
use crate::schema::Location;
use crate::setup_stock::StockSource;

const HIGH: f64 = 30.0;

fn slot() -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, width, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, .. } = &mut p else { panic!("a slot") };
    (*a, *b, *width, *stock_to_leave) = (Point2::new(0.0, 0.0), Point2::new(0.0, 5.0), 6.0, 0.0);
    (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(50.0), None, Height::fixed(HIGH), Height::fixed(26.0));
    (*stepdown, *stepover) = (4.0, 2.4);
    p
}

/// The stock upright on Z0.
fn two_setups(shape: StockShape, turn: f64) -> World {
    placed(shape, Location::default(), turn)
}

/// A slot in Setup1, and the operation "Reader" in Setup2, which takes the
/// stock of Setup1 and is turned by `turn` degrees about X.
fn placed(shape: StockShape, at: Location, turn: f64) -> World {
    let w = crate::world::new_world();
    let mut h = History::default();
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
    h.execute(&w, AddTool::new(&w, "M6", mill).expect("tool"));
    let part = crate::geometry::cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, 2.0));
    h.execute(&w, ImportModel::from_mesh("part", part));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, shape, at).expect("stock"));
    h.execute(&w, CreateOperation::new(&w, "Slot1", "M6", SrcRef::Stock, slot()).expect("slot"));
    h.execute(&w, GenerateOperation::new(&w, "Slot1").expect("slot path"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    if turn == 0.0 {
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    } else {
        // A turned setup takes the stock of the setup before without a word.
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [turn, 0.0, 0.0]).expect("turn"));
    }
    h.execute(&w, CreateOperation::new(&w, "Reader", "M6", SrcRef::Stock, slot()).expect("reader"));
    w
}

/// The uncut block of the reader, the bounds of its body, and the same bounds
/// by the columns alone.
fn read(w: &World) -> (Bounds, Bounds, Bounds) {
    let setup = Some("Setup2");
    let (_, block) = super::super::carried_stock_block(w, "Reader", setup).expect("carry").expect("a carried block");
    let (body, dex) = super::super::carried_stock_body(w, "Reader", setup, 3.0, block).expect("carry").expect("a carried body");
    (block, body, bounds_in(&dex, block).expect("columns"))
}

/// The largest distance of a side of `a` in XY from the same side of `b`.
fn apart(a: Bounds, b: Bounds) -> f64 {
    [a.0.x - b.0.x, a.0.y - b.0.y, a.1.x - b.1.x, a.1.y - b.1.y].into_iter().fold(0.0, |m, d| m.max(d.abs()))
}

/// Upright and upside down, no side of the box is in the metal.
#[test]
fn the_box_over_a_carried_round_reaches_its_rim() {
    let mut short: f64 = 0.0;
    for turn in [0.0, 180.0] {
        for dia in [31.0, 47.3, 80.0, 100.0, 110.0, 127.0] {
            let w = two_setups(StockShape::Cylinder { diameter: dia, height: HIGH }, turn);
            let (block, body, columns) = read(&w);
            assert!((block.1.x - block.0.x - dia).abs() < 1e-6, "{dia} mm, {turn} degrees: the block is exact: {block:?}");
            assert!(apart(body, block) < 1e-9, "{dia} mm, {turn} degrees: {body:?} in {block:?}");
            short = short.max(apart(columns, block));
        }
    }
    assert!(short > 0.1, "the columns alone end in the metal, by {short} mm");
}

/// A bar that lies along Y with its top at Z30: its widest line is a rim too.
#[test]
fn the_box_over_a_carried_bar_reaches_its_widest_line() {
    for dia in [47.3, 80.0, 110.0] {
        let rot = crate::geometry::quat_from_axis_angle(0, std::f64::consts::FRAC_PI_2);
        let at = Location { pos: Point3::new(0.0, 60.0, HIGH - dia / 2.0), rot };
        let w = placed(StockShape::Cylinder { diameter: dia, height: 120.0 }, at, 0.0);
        let (block, body, _) = read(&w);
        assert!((block.1.x - block.0.x - dia).abs() < 1e-6, "{dia} mm: the block is exact: {block:?}");
        assert!(apart(body, block) < 1e-9, "{dia} mm: {body:?} in {block:?}");
    }
}

#[test]
fn a_carried_box_reads_as_before() {
    for turn in [0.0, 180.0] {
        let w = two_setups(StockShape::Box { dx: 80.1, dy: 61.3, dz: HIGH }, turn);
        let (_, body, columns) = read(&w);
        assert_eq!(body, columns, "{turn} degrees");
    }
}

/// A side that the cuts took back by a cell or more is where the cuts left it.
#[test]
fn a_side_that_was_cut_back_keeps_its_place() {
    let block = (Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, HIGH));
    let body = (Point3::new(-39.0, -39.7, 0.0), Point3::new(39.875, 39.6, 20.0));
    let read = to_rim(body, block, 0.375);
    assert_eq!(read, (Point3::new(-39.0, -40.0, 0.0), Point3::new(40.0, 39.6, 20.0)));
}

/// Only an operation whose stock comes from a round of an earlier setup.
#[test]
fn a_stored_path_on_a_carried_round_reads_stale() {
    let salted = |shape: StockShape, name: &str, setup: &str| {
        let w = two_setups(shape, 0.0);
        let stamp = |before: bool| {
            SKIP_RIM_SALT.with(|c| c.set(before));
            let s = current_stamp(&w, "M6", &SrcRef::Stock, &slot(), name, Some(setup)).expect("digest");
            SKIP_RIM_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    let round = || StockShape::Cylinder { diameter: 80.0, height: HIGH };
    assert!(salted(round(), "Reader", "Setup2"), "the round of Setup1");
    assert!(!salted(round(), "Slot1", "Setup1"), "its own round, no carry");
    assert!(!salted(StockShape::Box { dx: 80.0, dy: 60.0, dz: HIGH }, "Reader", "Setup2"), "the box of Setup1");
}
