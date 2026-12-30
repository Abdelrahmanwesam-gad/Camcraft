//! Local probe of #10170, never published. The usual second setups: Setup1 cuts the outside of a part and its top out of
//! a larger block, and Setup2 has the part upside down and holds it on the faces that Setup1 cut. Each job is right.
use super::version_places_stock::block;
use super::*;
use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, ActivateSetup, CreateSetup, ImportFixture, InsertAccessory, InsertProfileFixture, InsertVise, SetSetupStockSource, VisePlacement};
use camcraft_app::fixture_profile::{ExtrudeAxis, FixtureProfile, ProfilePoint};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::vise;

const TOOL: &str = "EM-1000-4FL";

fn at(x: f64, y: f64, z: f64, t: Vec<Triangle>) -> Mesh {
    Mesh::from_facets(moved(t, Point3::new(x, y, z), [0.0, 0.0, 0.0, 1.0]))
}

/// The part is 80 x 40 x 20 round the origin, out of 100 x 60 x 26, and Setup1 goes round it to Z-6.
fn job(turn: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", at(0.0, 0.0, 0.0, block(80.0, 40.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 26.0 }, Location { pos: Point3::new(0.0, 0.0, -13.0), ..Default::default() }).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, camcraft_app::tools::Tool { flute_len: 40.0, ..catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool") }).expect("tool"));
    let mut p = camcraft_app::operation::seed_params(OpType::Contour.ordinal());
    let OpParams::Contour { top_z, bottom_z, .. } = &mut p else { panic!("contour") };
    (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(-6.0));
    h.execute(&world, CreateOperation::new(&world, "Round", TOOL, SrcRef::Entity("part".into()), p).expect("contour"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    if turn {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [180.0, 0.0, 0.0]).expect("turn"));
    }
    // A new setup takes what the one before leaves; only another source needs the command.
    if let Ok(cmd) = SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious) {
        h.execute(&world, cmd);
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    h.execute(&world, GenerateOperation::new(&world, "Round").expect("generate"));
    (world, h)
}

#[test]
fn zz_usual_second_setups() {
    let s2 = Some("Setup2");
    let jaws = |w: &World, h: &mut History| {
        for (n, y) in [("Jaw 1", -30.0), ("Jaw 2", 30.0)] {
            h.execute(w, ImportFixture::new(w, ImportModel::from_mesh(n, at(0.0, y, -5.0, block(60.0, 20.0, 10.0))), s2).expect("jaw"));
        }
    };
    type Hold<'a> = (&'a str, &'a dyn Fn(&World, &mut History));
    let holds: [Hold<'_>; 6] = [
        ("imported jaws on the two sides", &jaws),
        ("a vise of CamCraft on the part", &|w, h| h.execute(w, InsertVise::new(w, &vise::size("6 in").expect("size").half_open(), s2, VisePlacement::FitStock).expect("vise"))),
        ("a stop at one end, drawn as a profile", &|w, h| {
            let points = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)].map(|(u, v)| ProfilePoint::line(u, v));
            let p = FixtureProfile::Extruded { points: points.to_vec(), axis: ExtrudeAxis::Z, depth: 10.0 };
            h.execute(w, InsertProfileFixture::new(w, "Stop", p, s2, Location { pos: Point3::new(45.0, 0.0, -10.0), ..Default::default() }).expect("stop"));
        }),
        ("two blocks of the library beside the part", &|w, h| {
            for y in [-30.0, 30.0] {
                let b = Accessory::Block { length: 60.0, width: 20.0, height: 10.0 };
                h.execute(w, InsertAccessory::new(w, &b, s2, AccessoryPlacement::At(Location { pos: Point3::new(0.0, y, -10.0), ..Default::default() })).expect("block"));
            }
        }),
        ("a plate under the part, and a clamp on its top", &|w, h| {
            h.execute(w, ImportFixture::new(w, ImportModel::from_mesh("Plate", at(0.0, 0.0, -20.0, block(200.0, 150.0, 20.0))), s2).expect("plate"));
            h.execute(w, ImportFixture::new(w, ImportModel::from_mesh("Clamp", at(45.0, 0.0, 15.0, block(30.0, 20.0, 10.0))), s2).expect("clamp"));
        }),
        ("imported jaws on the uncut lower band", &|w, h| {
            for (n, y) in [("Jaw 1", -40.0), ("Jaw 2", 40.0)] {
                h.execute(w, ImportFixture::new(w, ImportModel::from_mesh(n, at(0.0, y, 0.0, block(60.0, 20.0, 10.0))), s2).expect("jaw"));
            }
        }),
    ];
    for turn in [true, false] {
        for (what, hold) in &holds {
            let (world, mut h) = job(turn);
            hold(&world, &mut h);
            // SAFETY: the probe runs alone, on one thread.
            unsafe { std::env::set_var("CAM_PROBE_NAME", format!("usual: {what}, turned {turn}")) };
            camcraft_app::probe_10170::count(&world);
        }
    }
}

#[test]
fn zz_example_projects() {
    let list = std::env::var("CAM_PROBE_LIST").expect("list");
    for path in list.lines() {
        let world = new_world();
        // SAFETY: as above.
        unsafe { std::env::set_var("CAM_PROBE_NAME", format!("project: {path}")) };
        match camcraft_app::project::load(&world, std::path::Path::new(path)) {
            Ok(()) => camcraft_app::probe_10170::count(&world),
            Err(e) => println!("NOT LOADED {path}: {e}"),
        }
    }
}
