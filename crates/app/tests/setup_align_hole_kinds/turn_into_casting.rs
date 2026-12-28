//! #9754: a move that brings a body into a stock made from a model (a casting) asks
//! for a review, as a move out of it does. The share of the body was read at the old
//! place only, so a body that came back to a different place gave no note.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::turn_casting::{HALF, floor, reviewed, tag};
use super::turn_fixture_casting::{casting, program, vise};
use super::version_places::own_notes;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ImportFixture, MoveFixture, MoveModel, TagFixture};

fn at(x: f64, y: f64) -> Location {
    Location { pos: Point3::new(x, y, 0.0), rot: [0.0, 0.0, 0.0, 1.0] }
}

fn jaw_to(world: &World, h: &mut History, x: f64, y: f64) {
    h.execute(world, MoveFixture::new(world, "part", at(x, y)).expect("move the jaw"));
}

fn to(world: &World, h: &mut History, name: &str, x: f64, y: f64) {
    h.execute(world, MoveModel::new(world, name, at(x, y)).expect("move"));
}

fn half_turn(world: &World, h: &mut History) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", HALF).expect("turn Setup1"));
}

/// A jaw that is clear of the casting now, at the place where a turn of the setup puts
/// the casting.
fn jaw_where_the_turn_goes(world: &World, h: &mut History) {
    tag(world, h);
    let middle = || {
        let b = model::stock_world_aabb_for(world, Some("Setup1")).expect("the casting");
        ((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0)
    };
    to(world, h, "blank", 0.0, 200.0);
    let old = middle();
    half_turn(world, h);
    let new = middle();
    assert!(h.undo(world), "turn back");
    assert!((new.0 - old.0).hypot(new.1 - old.1) > 150.0, "clear of it: {old:?}, {new:?}");
    jaw_to(world, h, new.0, new.1);
}

type Step = fn(&World, &mut History);

/// The first step takes the body out of the casting, and the user confirms it. The
/// second one brings it in at a place that nobody confirmed.
#[test]
fn a_move_into_a_casting_holds_the_operation_on_that_stock() {
    let rows: [(&str, Step, Step); 6] = [
        ("jaw", |w, h| { tag(w, h); jaw_to(w, h, 0.0, 200.0) }, |w, h| jaw_to(w, h, 5.0, 0.0)),
        ("part", |w, h| to(w, h, "part", 0.0, 200.0), |w, h| to(w, h, "part", 5.0, 0.0)),
        ("a different part", |_, _| {}, |w, h| to(w, h, "next part", -300.0, 0.0)),
        ("casting onto the part", |w, h| to(w, h, "blank", 0.0, 200.0), |w, h| to(w, h, "blank", 5.0, 0.0)),
        ("casting onto a jaw", |w, h| { tag(w, h); to(w, h, "blank", 0.0, 200.0) }, |w, h| to(w, h, "blank", 5.0, 0.0)),
        ("turn of the setup onto a jaw", jaw_where_the_turn_goes, half_turn),
    ];
    let mut bad = Vec::new();
    for ((what, out, into), z) in rows.into_iter().flat_map(|r| [6.0, 2.0].map(|z| (r, z))) {
        let (world, mut h) = casting();
        floor(&world, z);
        out(&world, &mut h);
        reviewed(&world, &mut h);
        into(&world, &mut h);
        let said = own_notes(&world, "Slot");
        let result = program(&world, &mut h);
        let held = result.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        // The path, then the move.
        let back = h.undo(&world) && h.undo(&world) && own_notes(&world, "Slot").is_empty();
        if said != [LOOSE] || !held || !back {
            bad.push(format!("{what}, Z{z}: {said:?}, {}, undo={back}", result.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Out of the casting before the move and after it.
#[test]
fn a_move_beside_a_casting_asks_nothing() {
    let quiet: [(&str, Step, Step); 3] = [
        ("jaw", |w, h| { tag(w, h); jaw_to(w, h, 0.0, 200.0) }, |w, h| jaw_to(w, h, 5.0, 150.0)),
        ("part", |w, h| to(w, h, "part", 0.0, 200.0), |w, h| to(w, h, "part", 5.0, 150.0)),
        ("casting", |w, h| to(w, h, "blank", 0.0, 200.0), |w, h| to(w, h, "blank", 5.0, 150.0)),
    ];
    for (what, out, beside) in quiet {
        let (world, mut h) = casting();
        out(&world, &mut h);
        reviewed(&world, &mut h);
        beside(&world, &mut h);
        assert!(own_notes(&world, "Slot").is_empty(), "{what}");
    }
    // The jaws of a vise come up to the casting: the box is round it, the solids are not in it.
    let (world, mut h) = casting();
    let import = ImportModel::from_mesh("Vise", Mesh::from_facets(vise(0.0, 50.0)));
    h.execute(&world, ImportFixture::new(&world, import, None).expect("the vise"));
    for y in [300.0, 0.0] {
        h.execute(&world, MoveFixture::new(&world, "Vise", at(0.0, y)).expect("move the vise"));
        assert!(own_notes(&world, "Slot").is_empty(), "vise at Y{y}");
    }
}

/// A stock that is made from a jaw stands still with the other jaw in it.
#[test]
fn a_turn_of_the_setup_beside_two_jaws_asks_nothing() {
    let (world, mut h) = casting();
    tag(&world, &mut h);
    h.execute(&world, TagFixture::new(&world, "blank", Some("Setup2")).expect("the other jaw"));
    reviewed(&world, &mut h);
    half_turn(&world, &mut h);
    assert!(own_notes(&world, "Slot").is_empty(), "nothing under the slot moves");
}

/// The body comes into the casting between the copy of the operation and its paste.
#[test]
fn a_paste_after_a_move_into_the_casting_asks() {
    for (tagged, y) in [(true, 0.0), (false, 0.0), (true, 150.0), (false, 150.0)] {
        let (world, mut h) = casting();
        if tagged {
            tag(&world, &mut h);
        }
        let go = |h: &mut History, x, y| if tagged { jaw_to(&world, h, x, y) } else { to(&world, h, "part", x, y) };
        go(&mut h, 0.0, 200.0);
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        go(&mut h, 5.0, y);
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), y == 0.0, "tagged={tagged}, Y{y}: {notes:?}");
    }
}
