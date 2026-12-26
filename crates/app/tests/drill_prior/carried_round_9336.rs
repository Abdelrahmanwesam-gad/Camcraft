//! #9336: a round stock from the setup before, with a cut there. The rapid law
//! reads the carried round as a box. The box ended in the round on the +X and +Y
//! sides where the diameter is no whole number of grid cells (80 and 110 mm), so
//! a drill that went past there at rapid was in the stock and the job posted.
//! The drill hops on a tangent of the round, `deep` mm in it, or goes down there.
//! Its shank and holder are as thin as the cutter, so the cutter alone is in
//! question.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9336): covers app::rest (across, round_rim), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The height of the hop, and of the plane that the drill rapids down to.
const HOP: f64 = 12.0;

/// Is the rapid in question named as a rapid in stock (or, for a dive, refused
/// before there is a path), and is the post refused?
/// `dive`: one hole at the contact, and the rapid down to it. Else the hop.
fn held(stock: &StockShape, reach: f64, deg: f64, deep: f64, dive: bool) -> (bool, bool) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, stock.clone(), Default::default()).expect("stock"));
    let thin = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Drill", thin), ("Mill", long_mill())] {
        h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
    }
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));
    h.execute(&w, CreateOperation::new(&w, "Slot1", "Mill", SrcRef::Stock, slot(0.0, 6.0)).expect("slot"));
    h.execute(&w, GenerateOperation::new(&w, "Slot1").expect("slot path"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));

    let mut params = drill(0.0, HOP, 3.0);
    let (s, c) = f64::to_radians(deg).sin_cos();
    let (at, half) = (reach + 3.0 - deep, reach * 1.2);
    let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
    for (hole, t) in holes.iter_mut().zip([if dive { 0.0 } else { -half }, half]) {
        hole.xy = Point2::new(c * at + s * t, s * at - c * t);
    }
    if dive {
        holes.truncate(1);
    }
    h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
    let refused = |w: &_| posting::post_setup_unwritten(w).is_err();
    match GenerateOperation::new(&w, "Drill1") {
        Ok(path) => h.execute(&w, path),
        // The R plane law reads the same box: this drill gets no path at all.
        Err(e) => {
            let e = format!("{e:?}");
            assert!(dive && e.contains("the rapid down to R would cross uncut stock"), "{e}");
            return (true, refused(&w));
        }
    }

    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
    let in_question = |m: &Move| {
        let far = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let way = if dive { far < 1e-9 && m.to.z < m.from.z } else { far > 20.0 };
        m.kind == MoveKind::Rapid && way && (m.from.z.min(m.to.z) - HOP).abs() < 1e-9
    };
    let at = tp.path.moves.iter().position(in_question).expect("the rapid in question");
    (tp.warnings.contains(&Warning::RapidInStock { at }), refused(&w))
}

fn each_side(stock: &StockShape, reach: f64, what: &str) {
    for deg in [0.0, 90.0, 180.0, 270.0] {
        for dive in [false, true] {
            for deep in [0.05, 0.1, 0.2] {
                assert_eq!(held(stock, reach, deg, deep, dive), (true, true), "{what} at {deg}, {deep} mm in it, down: {dive}");
            }
            assert_eq!(held(stock, reach, deg, -0.05, dive), (false, false), "{what} at {deg}, clear, down: {dive}");
        }
    }
}

/// The two diameters of the issue whose last column was air on +X and +Y.
#[test]
fn a_rapid_into_a_carried_round_is_held_on_each_side() {
    for dia in [80.0, 110.0] {
        each_side(&StockShape::Cylinder { diameter: dia, height: 30.0 }, dia / 2.0, &format!("{dia} mm"));
    }
}

/// These were held before, and a clear rapid posted.
#[test]
fn a_whole_round_and_a_box_read_as_before() {
    each_side(&StockShape::Cylinder { diameter: 100.0, height: 30.0 }, 50.0, "100 mm");
    each_side(&StockShape::Box { dx: 80.0, dy: 80.0, dz: 30.0 }, 40.0, "a box");
}
