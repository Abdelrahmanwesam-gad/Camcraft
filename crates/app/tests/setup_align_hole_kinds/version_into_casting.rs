//! #9842: a new version of a body that comes into a stock made from a model (a casting)
//! asks for a review, as a move to that place does (#9754). The world has the old shape
//! when the update is made, so only the old shape was read, and the old program posted.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::turn_profile_casting::on_the_line;
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::VERSION;
use camcraft_app::commands::ImportFixture;

fn at(x: f64, y: f64, tris: Vec<Triangle>) -> Vec<Triangle> {
    moved(tris, Point3::new(x, y, 0.0), [0.0, 0.0, 0.0, 1.0])
}

/// The new version comes in, then the path and the post. A version that asks nothing, and
/// the undo, give the first answer of the post again. A row that is wrong gives its text.
fn wrong(world: &World, h: &mut History, body: &str, new: Vec<Triangle>, asks: bool) -> Option<String> {
    reviewed(world, h);
    let first = program(world, h);
    update(world, h, body, new);
    let said = own_notes(world, "Slot");
    let end = program(world, h);
    let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(VERSION));
    let right = if asks { said == [VERSION] && held } else { said.is_empty() && end == first };
    // The path, then the version.
    let back = h.undo(world) && h.undo(world) && own_notes(world, "Slot").is_empty() && program(world, h) == first;
    (!right || !back).then(|| format!("{said:?}, {}, undo={back}", end.err().unwrap_or_else(|| "it posts".into())))
}

/// The body stands beside the casting, whose side is at X-50. The slot is from X-34 to
/// X-26. A body with no tag can be the part, so its new version asks too.
#[test]
fn a_new_version_that_comes_into_the_casting_asks() {
    let shapes: [(&str, f64, f64, bool); 4] = [
        ("in the slot", 8.0, -30.0, true),
        ("grows into the slot", 70.0, -55.0, true),
        ("beside the casting", 12.0, -80.0, false),
        ("against the casting", 30.0, -65.0, false),
    ];
    let mut bad = Vec::new();
    for ((what, long, x, asks), (tagged, line)) in shapes.into_iter().flat_map(|s| [(true, false), (true, true), (false, false), (false, true)].map(|k| (s, k))) {
        let (world, mut h) = casting();
        if line {
            on_the_line(&world, &mut h);
        }
        floor(&world, 6.0);
        let import = ImportModel::from_mesh("Jaw", Mesh::from_facets(at(-80.0, 0.0, block(8.0, 8.0, 14.0))));
        if tagged {
            h.execute(&world, ImportFixture::new(&world, import, Some("Setup2")).expect("the jaw of Setup2"));
        } else {
            h.execute(&world, import);
        }
        program(&world, &mut h).expect("posts before");
        if let Some(why) = wrong(&world, &mut h, "Jaw", at(x, 0.0, block(long, 8.0, 14.0)), asks) {
            bad.push(format!("{what}, tagged={tagged}, line={line}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2 takes the casting from Setup1 and holds it turned. The jaw of Setup3 stands at
/// X400 Y400, and its new shape comes into the casting as Setup2 holds it. The gouge check
/// of Setup2 reads the casting as a model, so the note must be the reason of the hold.
#[test]
fn a_new_version_that_comes_into_a_carried_casting_asks() {
    let mut bad = Vec::new();
    for (angle, asks) in [0.0, 90.0, 180.0].into_iter().flat_map(|a| [(a, true), (a, false)]) {
        let (world, mut h, middle) = carried(angle, 6.0);
        // The shape is in the frame of the jaw.
        let (x, y) = if asks { (middle.x - 400.0, middle.y - 400.0) } else { (20.0, 0.0) };
        if let Some(why) = wrong(&world, &mut h, "part", at(x, y, block(8.0, 8.0, 14.0)), asks) {
            bad.push(format!("Setup2 at {angle}, asks={asks}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
