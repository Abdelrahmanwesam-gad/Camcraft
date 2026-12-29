//! The salt of #9814: which Trace and which Engrave read stale, and a path saved before that does not post.
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.

use flecs_ecs::prelude::World;

use super::SKIP_STOCK_MARK_SALT;
use crate::commands::{AddTool, CreateOperation, CreateSetup, DxfOptions, GenerateOperation, History, ImportDxf, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::operation::{Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::stock::StockShape;
use crate::tools::{Tool, catalog};

const LINE: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n14\n11\n60\n21\n14\n0\nENDSEC\n0\nEOF\n";

/// The stamp now, and as a build before the salt wrote it.
fn stamps(world: &World, tool: &str, src: &SrcRef, p: &OpParams, setup: Option<&str>) -> (u64, u64) {
    let read = || current_stamp(world, tool, src, p, "Op", setup).expect("digest").0;
    let now = read();
    SKIP_STOCK_MARK_SALT.with(|c| c.set(true));
    let before = read();
    SKIP_STOCK_MARK_SALT.with(|c| c.set(false));
    (now, before)
}

/// The job of the issue: a block 30 high, a part 8 high, and mills with 8 mm of flute (the holder starts 38 over the tip).
fn job() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 8.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    for (name, shank_d) in [("Necked", 4.0), ("Wide", 10.0)] {
        let tool = Tool { flute_len: 8.0, shank_d, shank_len: 30.0, ..mill.clone() };
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    (world, h)
}

fn cut(kind: OpType, bottom: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    if let OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }
    | OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut p
    {
        (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(45.0)));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(bottom), 22.0);
    }
    p
}

#[test]
fn only_a_mark_of_the_stock_whose_stack_can_enter_it_reads_stale() {
    let (world, mut h) = job();
    h.execute(&world, ImportDxf::from_bytes(&world, None, "line.dxf", LINE, &DxfOptions::default()).expect("import"));
    let setup = crate::setup::names(&world).into_iter().next();
    let salted = |tool: &str, src: &SrcRef, p: &OpParams| {
        let (now, before) = stamps(&world, tool, src, p, setup.as_deref());
        now != before
    };
    let block = SrcRef::Entity(crate::setup::stock_entity_name(&world, setup.as_deref()));
    for kind in [OpType::Trace, OpType::Engrave] {
        for tool in ["Necked", "Wide"] {
            assert!(salted(tool, &SrcRef::Stock, &cut(kind, 8.0)), "{kind:?}, {tool}: the shank starts at Z16: stale");
            assert!(salted(tool, &block, &cut(kind, 8.0)), "{kind:?}, {tool}: the stock by its name: stale");
            assert!(!salted(tool, &SrcRef::Stock, &cut(kind, 22.0)), "{kind:?}, {tool}: the flutes reach the top: kept");
        }
        assert!(!salted("Necked", &SrcRef::Entity("part".into()), &cut(kind, 8.0)), "{kind:?}: a mark on the part: kept");
        assert!(!salted("Necked", &SrcRef::Entity("line".into()), &cut(kind, 8.0)), "{kind:?}: a mark of a sketch: kept");
    }
    assert!(!salted("Necked", &SrcRef::Stock, &seed_params(OpType::Slot.ordinal())), "a Slot has the salts of #9000 and #9716: kept");
}

/// The file holds what the build before wrote: its stamp, and a path with no finding.
#[test]
fn a_trace_saved_before_does_not_post() {
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op", "Necked", SrcRef::Stock, cut(OpType::Trace, 8.0)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op").expect("generate"));
    let e = crate::model::find_by_name(&world, "Op").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let (now, before) = stamps(&world, "Necked", &op.src, &op.params, op.setup.as_deref());
    assert_ne!(now, before);

    let cache = crate::model::toolpath_of(&world, &e).expect("path");
    e.entity_view(&world).set(crate::schema::Toolpath::new(cache.path, Vec::new()));
    let file = std::env::temp_dir().join(format!("camcraft-9814-{}.camproj", std::process::id()));
    crate::project::save(&world, &file).expect("save");
    let text = std::fs::read_to_string(&file).expect("read");
    let stamp = format!("\"stamp\": {now}");
    assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
    std::fs::write(&file, text.replace(&stamp, &format!("\"stamp\": {before}"))).expect("write");
    let old = crate::world::new_world();
    let loaded = crate::project::load(&old, &file);
    let _ = std::fs::remove_file(&file);
    loaded.expect("load");
    let posted = crate::posting::post_setup_unwritten(&old).map(|_| ()).expect_err("a path saved before does not post");
    assert!(posted.contains("Op: inputs moved since generation"), "{posted}");
    assert_eq!(status_of(&old, &crate::model::find_by_name(&old, "Op").expect("op")), OpStatus::Stale);
}
