//! #9767: a DXF profile that lies on a stock made from a model (a casting) goes along
//! when the setup turns the casting, and a jaw in the casting stands still. So an
//! operation on that profile asks for a review, as one on the casting itself does.
//! Provenance: the job of the issue, over the job of `turn_fixture_casting`.
use super::turn_casting::{HALF, floor, reviewed, tag};
use super::turn_fixture_casting::{SHIFT, casting, program, vise};
use super::version_places::own_notes;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, ImportDxf, ImportFixture, MoveFixture, MoveModel, SetSetupStockSource, UntagFixture};
use camcraft_app::operation::GeoSel;
use camcraft_app::setup_stock::StockSource;

/// A line from X-34 to X-26.
const LINE: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\ncut\n10\n-34\n20\n0\n11\n-26\n21\n0\n0\nENDSEC\n0\nEOF\n";

/// The Slot is on the line, 3 mm deep in the plate.
fn on_the_line(world: &World, h: &mut History) {
    h.execute(world, ImportDxf::from_bytes(world, None, "line.dxf", LINE.as_bytes(), &Default::default()).expect("the line"));
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    let (_, line) = camcraft_app::sketch::find(world, "line").expect("the drawing");
    let chain = line.data.chains().by_layer("cut")[0].id();
    op.src = SrcRef::Selection(vec![GeoSel { entity: "line".into(), feature: operation::FeatureSel::SketchChain(chain) }]);
    e.entity_view(world).set(op);
    floor(world, 2.0);
}

fn job() -> (World, History) {
    let (world, mut h) = casting();
    on_the_line(&world, &mut h);
    (world, h)
}

fn turn(world: &World, h: &mut History, by: [f64; 3]) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", by).expect("turn Setup1"));
}

type Step = fn(&World, &mut History);

/// Each change that moves the profile or the jaw, and not the two together.
#[test]
fn a_change_beside_a_jaw_holds_the_operation_on_a_profile_on_the_casting() {
    let rows: [(&str, Step); 6] = [
        ("half turn of the setup", |w, h| turn(w, h, HALF)),
        ("quarter turn of the setup", |w, h| turn(w, h, [0.0, 0.0, 90.0])),
        ("the setup turned over", |w, h| turn(w, h, [180.0, 0.0, 0.0])),
        ("move of the jaw", |w, h| h.execute(w, MoveFixture::new(w, "part", SHIFT).expect("move the jaw"))),
        ("move of the casting", |w, h| h.execute(w, MoveModel::new(w, "blank", SHIFT).expect("move the casting"))),
        ("turn, then the untag", |w, h| {
            turn(w, h, HALF);
            reviewed(w, h);
            h.execute(w, UntagFixture::new(w, "part").expect("no jaw"));
        }),
    ];
    let mut bad = Vec::new();
    for (what, change) in rows {
        let (world, mut h) = job();
        tag(&world, &mut h);
        reviewed(&world, &mut h);
        let first = program(&world, &mut h).expect("posts before");
        h.mark_clean();
        change(&world, &mut h);
        let said = own_notes(&world, "Slot");
        let result = program(&world, &mut h);
        let held = result.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        // The path, then each step of the change.
        while h.is_dirty() && h.undo(&world) {}
        let back = own_notes(&world, "Slot").is_empty() && program(&world, &mut h).is_ok_and(|again| again == first);
        if said != [LOOSE] || !held || !back {
            bad.push(format!("{what}: {said:?}, {}, undo={back}", result.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The setup turns between the copy of the operation and its paste.
#[test]
fn a_paste_of_an_operation_on_a_profile_after_a_turn_beside_a_jaw_asks() {
    for (tagged, by) in [(true, Some(HALF)), (true, Some([180.0, 0.0, 0.0])), (true, None), (false, Some(HALF))] {
        let (world, mut h) = job();
        if tagged {
            tag(&world, &mut h);
        }
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        if let Some(by) = by {
            turn(&world, &mut h, by);
        }
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), tagged && by.is_some(), "tagged={tagged}, {by:?}: {notes:?}");
    }
}

/// The part turns with the casting, a vise stands beside it, or the profile lies on a
/// box: nothing under the operation moves against another body.
#[test]
fn a_turn_that_moves_no_jaw_against_the_profile_asks_nothing() {
    let (world, mut h) = job();
    turn(&world, &mut h, HALF);
    assert!(own_notes(&world, "Slot").is_empty(), "the part turns with the casting");

    let (world, mut h) = job();
    let import = ImportModel::from_mesh("Vise", Mesh::from_facets(vise(0.0, 50.0)));
    h.execute(&world, ImportFixture::new(&world, import, None).expect("the vise"));
    reviewed(&world, &mut h);
    turn(&world, &mut h, HALF);
    assert!(own_notes(&world, "Slot").is_empty(), "a vise against the casting");

    let (world, mut h) = casting();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
    on_the_line(&world, &mut h);
    tag(&world, &mut h);
    reviewed(&world, &mut h);
    let ends = || model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params").params;
    let before = ends();
    turn(&world, &mut h, HALF);
    assert!(ends() == before, "the box stays, and the profile on it");
    assert!(own_notes(&world, "Slot").is_empty(), "a profile on a box");
}

/// Setup2 takes the casting from Setup1. The drawing lies on the box of Setup2 itself.
/// Setup2 turns, or the jaw moves: the operation asks, and so does a paste of its copy.
#[test]
fn a_profile_in_a_setup_that_takes_the_casting_over_asks_beside_a_jaw() {
    let mut bad = Vec::new();
    for by in [Some(HALF), Some([0.0, 0.0, 90.0]), Some([180.0, 0.0, 0.0]), None] {
        let (world, mut h) = casting();
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
        let e = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &e).expect("params");
        op.setup = Some("Setup2".into());
        e.entity_view(&world).set(op);
        on_the_line(&world, &mut h);
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
        h.execute(&world, camcraft_app::commands::TagFixture::new(&world, "part", Some("Setup1")).expect("the jaw"));
        reviewed(&world, &mut h);
        let mut copy = model::operation_of(&world, &e).expect("params");
        let (places, mut pasted) = (Places::copy(&world, &copy), Vec::new());
        match by {
            Some(by) => h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", by).expect("turn Setup2")),
            None => h.execute(&world, MoveFixture::new(&world, "part", SHIFT).expect("move the jaw")),
        }
        places.place(&world, "Pasted", &mut copy, &mut pasted).expect("the paste is not refused");
        if own_notes(&world, "Slot") != [LOOSE] || pasted != [LOOSE] {
            let end = GenerateOperation::new(&world, "Slot").map_err(|e| format!("{e:?}")).and_then(|g| {
                h.execute(&world, g);
                posting::post_setup_unwritten(&world).map(|p| p.program).map_err(|e| e.to_string())
            });
            bad.push(format!("{by:?}: {:?}, paste {pasted:?}, {end:?}", own_notes(&world, "Slot")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
