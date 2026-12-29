//! #9377: one plate stays one plate after a cut in an earlier setup, also where a later setup in the same hold declares its own stock. Its
//! copies ask for no clearance over a second one. Parts that can stand apart still count.
//! Provenance: our own synthetic fixtures, specced from the job of the review of the PR of the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside), app::rest (on_the_table, one_part, others).

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::setup_stock::{StockSource, effective};

use super::*;

/// `setup` takes the stock `from` there.
fn stock_from(d: &mut Doc, setup: &str, from: StockSource) {
    let w = &d.world;
    if effective(w, setup) != Some(from) {
        d.history.execute(w, SetSetupStockSource::new(w, setup, from).expect("stock"));
    }
}

/// A slot across the plate at `y`, 4 deep from Z30.
fn slot_across(y: f64, half: f64) -> OpParams {
    let mut slot = super::super::super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-half, y), Point2::new(half, y), 20.0);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(55.0), Height::fixed(30.0), Height::fixed(26.0));
    }
    slot
}

/// The job of the review: a plate of 200 x 600 x 30 with one hole of Setup1. Setup2 declares a stock of the same size in the same hold. It
/// has a slot with 5 copies along Y- and a disc in the front, with the tool along Y-. The five are `apart`.
fn plate(hole: bool, apart: f64, clearance: f64) -> Doc {
    let size = StockShape::Box { dx: 200.0, dy: 600.0, dz: 30.0 };
    let mut d = Doc::carrying(None, size.clone(), Default::default());
    let w = &d.world;
    let machine = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/tilthead.mch");
    d.history.execute(w, LoadMachine::from_file(w, std::path::Path::new(machine)).expect("machine"));
    if hole {
        d.activate("Setup1");
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "Drill", catalog_tool("DR-0600")).expect("tool"));
        let mut params = drill(0.0, 32.0, 3.0);
        if let OpParams::Drill { top_z, holes, .. } = &mut params {
            *top_z = Height::fixed(30.0);
            holes.truncate(1);
            holes.iter_mut().for_each(|h| (h.xy, h.entry_z, h.floor_z) = (Point2::new(80.0, 200.0), 30.0, 20.0));
        }
        d.add("Hole", "Drill", SrcRef::Stock, params);
    }
    stock_from(&mut d, "Setup2", StockSource::Own);
    d.activate("Setup2");
    d.declare(size);
    d.add("Slot", "Mill", SrcRef::Stock, slot_across(280.0, 45.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 5, spacing: apart };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
    d.generate("Slot");
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let mut disc = disc_at(75.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
    if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
        (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(clearance), Some(Height::fixed(305.0)));
        (*top_z, *bottom_z) = (Height::fixed(300.0), Height::fixed(297.0));
    }
    d.add("Disc", "Short", SrcRef::Stock, disc);
    // The hole is beside a block more than before.
    if hole {
        ["Hole", "Slot", "Disc"].into_iter().for_each(|op| d.generate(op));
    }
    d
}

/// The Z travel of the machine is 500, so a clearance over a plate at the last copy cannot be reached. At 151 apart that copy is past the
/// end of the plate: there is a second one, and the machine cannot do the job.
#[test]
fn a_hole_of_an_earlier_setup_makes_no_second_plate() {
    for hole in [false, true] {
        posts(&format!("a hole: {hole}"), &plate(hole, 130.0, 330.0), "Disc");
        held(&format!("two plates, a hole: {hole}"), &plate(hole, 151.0, 330.0), "Disc", 904.0);
    }
}

/// What Setup1 cuts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    /// 15 mm off the side at Y-.
    OneSide,
    /// 10 mm off each side, so 20 mm are left.
    Narrow,
}

/// The block is 100 x 40 x 30, and the slot of the last setup has a copy 20.001 beside it. The part of 30 mm goes over the two places. Two
/// parts of 20 mm can stand there.
#[test]
fn a_part_that_was_cut_is_one_part_where_it_reaches_the_copy() {
    use StockSource::{FromPrevious, Own};
    let second = Some(40.001);
    for (cut, two, three, turned, want) in [
        (Cut::OneSide, Own, Own, false, None),
        (Cut::Narrow, Own, Own, false, second),
        (Cut::OneSide, Own, FromPrevious, false, None),
        (Cut::Narrow, Own, FromPrevious, false, second),
        (Cut::OneSide, FromPrevious, Own, false, None),
        (Cut::Narrow, FromPrevious, Own, false, second),
        // Setup2 is turned over, and Setup3 is back in the first hold with its own stock. That is a new block, and it is uncut.
        (Cut::Narrow, Own, Own, true, None),
        (Cut::Narrow, FromPrevious, Own, true, None),
    ] {
        let what = format!("{cut:?}, Setup2 {two:?}, Setup3 {three:?}, turned {turned}");
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        trims(&mut d, cut);
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        if turned {
            for (setup, turn) in [("Setup2", 180.0), ("Setup3", 0.0)] {
                if let Ok(command) = AlignPartToSetup::angles(w, setup, [turn, 0.0, 0.0]) {
                    d.history.execute(w, command);
                }
            }
        }
        for (setup, from) in [("Setup2", two), ("Setup3", three)] {
            stock_from(&mut d, setup, from);
            if from == Own {
                d.activate(setup);
                d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
            }
        }
        assert_eq!(disc_in_setup3(&mut d), (want, want), "{what}");
    }
}

/// The active setup cuts the block of 100 x 40.
fn trims(d: &mut Doc, cut: Cut) {
    for (name, y) in [("Trim", -17.5), ("Trim2", 17.5)].into_iter().take(if cut == Cut::Narrow { 2 } else { 1 }) {
        let mut slot = slot_across(y, 60.0);
        if let OpParams::Slot { width, bottom_z, .. } = &mut slot {
            (*width, *bottom_z) = (15.0, Height::fixed(0.0));
        }
        d.add(name, "Mill", SrcRef::Stock, slot);
    }
}

/// The slot `name` in the active setup, with a copy 20.001 beside it.
fn two_slots(d: &mut Doc, name: &str) {
    d.add(name, "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 20.001 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[name.to_owned()]).expect("folder"));
    d.generate(name);
}

/// The top that the disc in Setup3 is held for, by Generate and by the live read, with [`two_slots`] ahead of it there.
fn disc_in_setup3(d: &mut Doc) -> (Option<f64>, Option<f64>) {
    d.activate("Setup3");
    two_slots(d, "Slot");
    tilted_disc(d, 30.0);
    let read = |z: Option<f64>| z.map(|z| (z * 1e3).round() / 1e3);
    (read(verdict(d, "Disc").0), read(live(d, "Disc")))
}

/// Two setups have a slot at the two places. In the first one the block is 40 wide there, so its places are on one block. Then it is cut to
/// 20, and two of those can stand at the places of the second one. A proof of one of the two is no proof of the other.
#[test]
fn a_place_that_two_setups_show_needs_the_proof_of_each() {
    let second = Some(40.001);
    // With an own stock of Setup2, a cut of Setup1 is behind it.
    for (own, first_on) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        d.activate("Setup1");
        if own {
            d.add("First", "Mill", SrcRef::Stock, slot_across(0.0, 10.0));
            stock_from(&mut d, "Setup2", StockSource::Own);
            d.activate("Setup2");
            d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        } else {
            stock_from(&mut d, "Setup2", StockSource::FromPrevious);
        }
        two_slots(&mut d, "Before");
        if !first_on {
            switch_of(&mut d, "Before", 2, false);
            d.generate("Before");
        }
        trims(&mut d, Cut::Narrow);
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        assert_eq!(disc_in_setup3(&mut d), (second, second), "Setup2 has its own stock: {own}, the first slot has copy 2: {first_on}");
    }
}

/// Setup1 has no operation, so the program does not start on its block: the first one is that of Setup2. The way back ends there.
#[test]
fn the_block_of_an_empty_first_setup_proves_nothing() {
    for (empty, cut, want) in [(200.0, Cut::Narrow, Some(40.001)), (19.0, Cut::OneSide, None)] {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        d.activate("Setup1");
        d.declare(StockShape::Box { dx: 100.0, dy: empty, dz: 30.0 });
        for setup in ["Setup2", "Setup3"] {
            stock_from(&mut d, setup, StockSource::Own);
            d.activate(setup);
            d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        }
        d.activate("Setup2");
        trims(&mut d, cut);
        assert_eq!(disc_in_setup3(&mut d), (want, want), "the empty setup has a block {empty} wide");
    }
}

/// Setup1 cuts one side, Setup2 has the slot and its own stock in the same hold, and Setup3 is turned a quarter about X. The copies of the
/// slot are above each other along its tool. Copy 2 is on the plate, and copy 3 is past its end.
#[test]
fn the_copies_on_one_plate_are_no_second_one_in_a_turned_setup() {
    for (copy_3, hit) in [(false, false), (true, true)] {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        let mut slot = slot_across(-17.5, 60.0);
        if let OpParams::Slot { width, .. } = &mut slot {
            *width = 15.0;
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
        stock_from(&mut d, "Setup2", StockSource::Own);
        d.activate("Setup2");
        d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
        if !copy_3 {
            switch_of(&mut d, "Slot", 3, false);
        }
        d.generate("Slot");
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        let (mut d, top) = drilled_in(d, "Setup3", -90.0, 10.0, false);
        // The block of copy 3 is new to the first cut.
        ["Trim", "Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
        if hit {
            held("copy 3", &d, "Drill1", top + 40.002);
        } else {
            posts("copy 2", &d, "Drill1");
        }
    }
}
