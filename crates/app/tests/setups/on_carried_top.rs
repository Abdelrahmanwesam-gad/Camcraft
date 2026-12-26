//! #9330: a first rapid at the exact height of the stock that a setup takes from
//! the one before it, where no setup in the chain has a block of its own.
//! Gate map: covers app::operation::carried_top, app::operation::on_standing_top and app::operation::standing_top.
//! Provenance: our own blocks, our own numbers.

use super::own_block_in_standing_stock::{Job, drill, face, generate, held_at, low_tops, post};
use super::standing_stock_gaps::{next, no_cut};
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, box_stock, new_world};
use camcraft_app::commands::{AlignPartToSetup, ImportModel, SetSetupStockSource};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::Tilt;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;
use flecs_ecs::prelude::World;

/// Setup1: a block of 60 x 60 x 60 with one drilled hole, and a face to 58 when
/// `faced`. Setup2 takes what Setup1 leaves, and is active. The part is 50 high.
fn carried(faced: bool) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-0400-2FL");
    add_tool(&world, &mut h, "DR-0400");
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 50.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    box_stock(&world, &mut h, 60.0, 60.0, 60.0);
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, drill(10.0, 60.0)).expect("drill"));
    generate(&world, &mut h, "Drill1");
    if faced {
        face_in(&world, &mut h, "Face1", SrcRef::Stock, face(Height::fixed(85.0), 58.0));
    }
    next(&world, &mut h, "Setup1", "Setup2", StockSource::FromPrevious);
    (world, h)
}

fn face_in(world: &World, h: &mut History, name: &str, src: SrcRef, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, "EM-0400-2FL", src, params).expect("face"));
    generate(world, h, name);
}

fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

/// The table of the issue: the top is at 60 and nothing cut it. The rounded
/// number can go under it, and 0.01 over it can not.
#[test]
fn a_start_on_the_carried_stock_does_not_post() {
    for (z, held) in [(60.0, true), (60.001, true), (60.01, false)] {
        let (world, mut h) = carried(false);
        face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(z), 59.0));
        if held {
            held_at(&world, "Face2", 60.0).unwrap_or_else(|why| panic!("clearance {z}: {why}"));
        } else {
            assert_eq!(low_tops(&world, "Face2"), Vec::<f64>::new(), "clearance {z}");
            post(&world).unwrap_or_else(|why| panic!("clearance {z}: {why}"));
        }
    }
}

/// Setup1 is faced to 58. The top is the one that the cut left, for a model and
/// for the stock as the source: a start at the old top of 60 is clear.
#[test]
fn a_faced_carried_stock_is_read_at_the_top_that_the_cut_left() {
    let rows = [(part(), 58.0, true), (part(), 58.001, true), (part(), 58.01, false), (part(), 60.0, false), (SrcRef::Stock, 60.0, false)];
    for (src, z, held) in rows {
        let (world, mut h) = carried(true);
        let what = format!("{src:?}, clearance {z}");
        face_in(&world, &mut h, "Face2", src, face(Height::fixed(z), 49.0));
        let tops = low_tops(&world, "Face2");
        assert_eq!(tops.len(), usize::from(held), "{what}: {tops:?}");
        assert!(tops.iter().all(|t| (t - 58.0).abs() < 1e-6), "{what}: {tops:?}");
    }
}

/// The stock of 19.5 stands in Setup2, whose own block is 25 high. Setup3 takes
/// that block: the carried stock is read as well as the lower one that stands.
#[test]
fn a_carried_block_over_the_standing_stock_is_read_too() {
    for (z, held) in [(25.0, true), (25.01, false)] {
        let (world, mut h) = Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [40.0, 40.0, 25.0], over: 0.0 }.setups();
        next(&world, &mut h, "Setup2", "Setup3", StockSource::FromPrevious);
        face_in(&world, &mut h, "Face3", SrcRef::Stock, face(Height::fixed(z), 24.0));
        let expected = if held { vec![25.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "Face3"), expected, "clearance {z}");
    }
}

/// Setup1 only probes its block, so the rest chain does not stop there, and the
/// block stands in Setup2 as it is. With no operation in Setup1 the program
/// starts in Setup2: that is a job with one setup.
#[test]
fn a_carried_block_that_the_program_only_probes_is_held() {
    for (probed, z, held) in [(true, 60.0, true), (true, 60.01, false), (false, 60.0, false)] {
        let (world, mut h) = no_cut(60.0, probed);
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from the setup before"));
        face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(z), 59.0));
        let expected = if held { vec![60.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "Face2"), expected, "probed {probed}, clearance {z}");
    }
}

/// Setup2 declares a block of 65 over the carried stock of 60. A start on its
/// top is on the setup's own block, which is judged as before.
#[test]
fn a_start_on_a_declared_block_over_the_carried_stock_is_judged_as_before() {
    let (world, mut h) = carried(false);
    box_stock(&world, &mut h, 60.0, 60.0, 65.0);
    face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(65.0), 64.0));
    assert_eq!(low_tops(&world, "Face2"), Vec::<f64>::new());
}

/// The top that a low start names, then a start on it and a step over it.
fn held_on_its_top(what: &str, tops: impl Fn(f64) -> Vec<f64>, low: f64) {
    let top = *tops(low).first().unwrap_or_else(|| panic!("{what}: nothing is held at {low}"));
    let on = tops(top);
    assert!(on.len() == 1 && (on[0] - top).abs() < 1e-6, "{what}: on the top of {top}: {on:?}");
    assert_eq!(tops(top + 0.01), Vec::<f64>::new(), "{what}: a step over {top}");
}

/// Setup2 holds the part upside down: the stock goes with it.
#[test]
fn a_start_on_a_carried_stock_that_is_turned_over_is_held() {
    let tops = |z: f64| {
        let (world, mut h) = carried(false);
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
        face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(z), z.min(49.0) - 1.0));
        low_tops(&world, "Face2")
    };
    held_on_its_top("turned over", tops, 45.0);
}

/// A 3+2 plane reads the carried stock along its own tool axis.
#[test]
fn a_tilted_plane_on_the_carried_stock_is_held() {
    let tops = |z: f64| {
        let (world, mut h) = carried(false);
        let mut p = face(Height::fixed(z), 40.0);
        let OpParams::Face { tilt, .. } = &mut p else { panic!("a face") };
        *tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
        face_in(&world, &mut h, "Face2", SrcRef::Stock, p);
        low_tops(&world, "Face2")
    };
    held_on_its_top("a tilted plane", tops, 50.0);
}
