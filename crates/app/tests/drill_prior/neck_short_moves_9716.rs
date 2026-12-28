//! #9716: a 3D Finish with a ball whose neck is thinner than the cutter, 22 mm deep in a plain block on 8 mm of flute. Its moves
//! are about 0.8 mm long. With a neck thinner than the cutter by more than that on each side no move was named, and the program
//! posted with the neck in solid stock. The rows are the table of the issue. The control has flutes that reach over the block.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.
//!
//! Gate map (#9716): covers sim::verify (kerf_reach, kerf_left), app::operation (generate's verify), app::posting (the gate).

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

/// The shank findings of the job with a neck of `shank_d` over `flute_len`, and what the post says.
fn run(shank_d: f64, flute_len: f64) -> (usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 8.0))));
    history.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
    let ball: Tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
    let necked = Tool { flute_len, shank_d, shank_len: 20.0, holder_d: 20.0, holder_len: 25.0, ..ball };
    history.execute(&world, AddTool::new(&world, "Necked", necked).expect("tool"));
    let mut params = seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D { pattern, stepover, tolerance, clearance_z, retract_z, top_z, bottom_z, .. } = &mut params else {
        panic!("a 3D Finish");
    };
    (*pattern, *stepover, *tolerance) = (FinishPattern::Scallop, Some(2.0), 0.05);
    (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(45.0)));
    (*top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(8.0));
    history.execute(&world, CreateOperation::new(&world, "Finish1", "Necked", SrcRef::Entity("part".into()), params).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Finish1").expect("generate"));
    let e = model::find_by_name(&world, "Finish1").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    let shank = warns.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    (shank, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

#[test]
fn a_neck_in_stock_over_the_flutes_holds_the_post_at_each_diameter() {
    for neck in [3.0, 4.0, 4.3, 4.5, 5.0, 6.0] {
        let (shank, posted) = run(neck, 8.0);
        println!("neck {neck}: {shank} shank findings");
        assert!(shank > 0, "neck {neck}: no shank finding");
        let refusal = posted.expect_err("the neck is in stock");
        assert!(refusal.contains("shank/holder at move"), "neck {neck}: {refusal}");
    }
}

#[test]
fn the_same_job_with_flutes_over_the_block_posts() {
    let (shank, posted) = run(4.0, 23.0);
    assert_eq!((shank, posted), (0, Ok(())));
}
