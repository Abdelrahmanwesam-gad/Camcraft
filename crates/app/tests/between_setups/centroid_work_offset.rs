//! #9793: two setups (`G54` then `G55`) with the same tool on `Centroid CNC12 Mill`
//! must re-emit explicit `G00 X.. Y..` and `G00 Z..` positioning in `Face2`
//! under both `BetweenSetups::Pause` and `BetweenSetups::Continue`, rather than
//! dropping XY or plunging at the prior setup's location.
//! Provenance: our own fixtures over our own commands; no vendor material.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupWorkOffset, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::SrcRef;
use camcraft_app::schema::{BetweenSetups, Location};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::{choose, face, post_as, TOOL};

#[test]
fn centroid_mill_same_tool_across_g54_and_g55_positions_xy_before_z_and_feed() {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup1"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default())
            .expect("setup1 stock"),
    );
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face()).expect("create Face1"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate Face1"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup2"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("Setup2 G55"));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
            Location { pos: Point3::new(0.0, 56.0, 0.0), ..Location::default() },
        )
        .expect("setup2 stock"),
    );
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, face()).expect("create Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));

    for mode in [BetweenSetups::Pause, BetweenSetups::Continue] {
        if mode != BetweenSetups::Pause {
            choose(&world, &mut h, mode);
        }
        let nc = post_as(&world, "Centroid CNC12 Mill", &format!("centroid-9793-{}", mode.word()))
            .expect("Centroid CNC12 Mill posts");
        let face2: Vec<&str> = nc.lines().skip_while(|l| *l != "; Face2").collect();
        assert!(face2.contains(&"G90 G55"), "{mode:?} missing G90 G55:\n{nc}");
        let i_xy = face2.iter().position(|l| *l == "G00 X-32. Y28.").unwrap_or_else(|| {
            panic!("{mode:?}: Face2 missing G00 X-32. Y28.:\n{nc}")
        });
        let i_z25 = face2.iter().position(|l| *l == "G00 Z25.").unwrap_or_else(|| {
            panic!("{mode:?}: Face2 missing G00 Z25.:\n{nc}")
        });
        let i_feed = face2.iter().position(|l| l.starts_with("G01 ")).expect("Face2 G01");
        assert!(i_xy < i_z25 && i_z25 < i_feed, "{mode:?}: expected XY then Z25 before G01:\n{face2:?}");
    }
}
