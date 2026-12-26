//! #9319: an earlier setup made the part narrower, so two parts can stand nearer to each other than their uncut blocks could. A shift
//! that is shorter than the uncut block proves no plate there, and copy 2 has a part of its own with no hole in it.
//! Provenance: our own synthetic jobs, from the table of the issue.

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::setup_stock::StockSource;

use super::*;

#[path = "two_parts_9270.rs"]
mod two_parts;

/// The block from X-12 to X28. With `trim` Setup1 cuts X13 to X28 away through the whole height, so a part of 25 is left. Setup2 takes
/// that stock.
fn narrowed(trim: bool) -> (World, History) {
    let (w, mut h) = world(BLOCK, camcraft_app::geometry::cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 1.0)));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(8.0, 0.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, at).expect("stock"));
    if trim {
        let mut o = mill(OpType::Slot, TOP, 0.0, false);
        if let OpParams::Slot { a, b, width, retract_z, entry, stepover, .. } = &mut o.p {
            (*a, *b, *width, *retract_z, *entry, *stepover) = (Point2::new(20.5, -30.0), Point2::new(20.5, 30.0), 15.0, None, Entry3D::Plunge, 2.4);
        }
        (o.tool, o.src) = (Tool { flute_len: 31.0, shank_d: 6.0, shank_len: 30.0, ..cat("EM-0600-4FL") }, SrcRef::Stock);
        add(&w, &mut h, "Trim", &o).expect("the side is cut away");
    }
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    (w, h)
}

/// Generate and post of the reader with a copy at X `at`, after a drill at the first place only or in the same folder.
fn answer(trim: bool, (ahead, o): &(Op, Op), at: f64, both: bool) -> Result<(), String> {
    let (w, mut h) = narrowed(trim);
    add(&w, &mut h, AHEAD, ahead).expect("the drill");
    add(&w, &mut h, OP, o).expect("in no folder");
    let kind = PatternKind::Linear { dir: [at.signum(), 0.0, 0.0], count: 2, spacing: at.abs() };
    folder(&w, &mut h, &kind, if both { &[AHEAD, OP] } else { &[OP] });
    generate(&w, &mut h, AHEAD).expect("the drill again");
    generate(&w, &mut h, OP)?;
    post(&w).map(|_| ())
}

#[test]
fn a_copy_nearer_than_the_uncut_block_can_have_a_part_of_its_own() {
    let rows = [("tap", (drill(5.0, &[0.0], (TOP, TOP, 4.0)), tap())), ("thread", (drill(6.6, &[0.0], (TOP, TOP, 4.0)), thread()))];
    for (what, row) in &rows {
        // At X25.5 copy 2 is where Setup1 cut the side of the first part away: a part of its own was never cut there.
        for pitch in [-26.0, -30.0, -41.0, 25.5, 30.0, 41.0] {
            let why = answer(true, row, pitch, false).expect_err(what);
            assert!(why.contains("copy 2") && why.contains("not drilled yet"), "{what}, {pitch}: {why}");
            answer(true, row, pitch, true).unwrap_or_else(|e| panic!("{what}, {pitch}, the drill in the folder: {e}"));
        }
        // An uncut block of 40: copy 2 is past the edge of the one plate, in air.
        for pitch in [-26.0, -30.0] {
            answer(false, row, pitch, false).unwrap_or_else(|e| panic!("{what}, {pitch}, one plate: {e}"));
        }
    }
}

/// Setup1 drilled one hole or the two in the plate: the plate meets itself after the shift, so it is one part, and
/// what Setup1 cut at the place of copy 2 counts there.
#[test]
fn a_plate_that_an_earlier_setup_cut_inside_stays_one_plate() {
    for holes in [&[0.0][..], &[0.0, 30.0]] {
        let (w, mut h) = world(PLATE, camcraft_app::geometry::cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 1.0)));
        h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
        let at = Location { pos: Point3::new(PLATE.at, 0.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: PLATE.long, dy: 40.0, dz: TOP }, at).expect("stock"));
        for (i, x) in holes.iter().enumerate() {
            add(&w, &mut h, &format!("A{}", i + 1), &drill(5.0, &[*x], (TOP, TOP, 4.0))).expect("a hole in Setup1");
        }
        h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        add(&w, &mut h, OP, &tap()).expect("in no folder");
        folder(&w, &mut h, &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 30.0 }, &[OP]);
        let made = generate(&w, &mut h, OP);
        assert_eq!(made.is_ok(), holes.len() == 2, "{holes:?}: {made:?}");
        assert_eq!(post(&w).is_ok(), holes.len() == 2, "{holes:?}");
    }
}

/// More work than is read: the moves of Setup1 are counted at each copy as before, also where they are not laid. So a face that is in no
/// folder counts for no copy, and the drill at 128 more places has the uncut stock over it.
#[test]
fn a_program_that_is_too_much_to_read_stays_too_much() {
    let (w, mut h) = world(BLOCK, camcraft_app::geometry::cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 1.0)));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Location::default()).expect("stock"));
    let mut peck = drill(6.0, &[-30.0, -10.0, 10.0, 30.0], (31.0, 30.0, 10.0));
    if let OpParams::Drill { peck, clearance_z, holes, .. } = &mut peck.p {
        (*peck, *clearance_z) = (0.02, Height::fixed(50.0));
        holes.iter_mut().for_each(|h| h.xy.y = 12.0);
    }
    let moves = add(&w, &mut h, "Pecks", &peck).expect("the pecks").moves.len();
    assert!(moves * 128 > 1_000_000, "{moves} moves");
    let slot = |a: [f64; 2], b: [f64; 2], wide: f64, low: f64| {
        let mut o = mill(OpType::Slot, 30.0, low, false);
        if let OpParams::Slot { a: from, b: to, width, clearance_z, retract_z, entry, stepover, .. } = &mut o.p {
            (*from, *to, *width) = (Point2::new(a[0], a[1]), Point2::new(b[0], b[1]), wide);
            (*clearance_z, *retract_z, *entry, *stepover) = (Height::fixed(50.0), None, Entry3D::Plunge, 2.4);
        }
        (o.tool, o.src) = (Tool { flute_len: 31.0, shank_d: 6.0, shank_len: 30.0, ..cat("EM-0600-4FL") }, SrcRef::Stock);
        o
    };
    add(&w, &mut h, "Trim", &slot([-60.0, 12.5], [60.0, 12.5], 15.0, 0.0)).expect("the side is cut away");
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    add(&w, &mut h, AHEAD, &slot([-70.0, -7.0], [70.0, -7.0], 100.0, 10.0)).expect("the face, at the first place only");
    let mut o = drill(6.0, &[0.0], (31.0, 10.0, 8.0));
    if let OpParams::Drill { clearance_z, holes, .. } = &mut o.p {
        *clearance_z = Height::fixed(50.0);
        holes[0].xy.y = -13.0;
    }
    o.tool = Tool { flute_len: 10.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..cat("DR-0600") };
    add(&w, &mut h, OP, &o).expect("in no folder");
    let grid = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 128, spacing1: 0.1, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: 27.0 };
    folder(&w, &mut h, &grid, &[OP]);
    change(&w, OP, |d| d.disabled_instances = (2..=128).collect());
    assert!(generate(&w, &mut h, OP).is_err() || post(&w).is_err());
}
