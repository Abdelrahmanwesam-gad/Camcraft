//! The scoped salt of #9347: a feed straight down of a tool that does not cut at its centre is read at each copy of a pattern folder.
//! A cache from before can hold such a feed into solid at a copy with a clean verdict, so it reads Stale one time and cannot post.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

/// Write the salt into `h` for a member of a folder with `copies`, where [`super::plunge_copies`] reads the operation.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, copies: bool, h: &mut std::hash::DefaultHasher) {
    if copies && !skip_salt() && super::plunge_copies::reads_named(world, tool_name, params) {
        h.write(b"plunge-at-each-copy-9347");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: the digest of a document saved before the salt.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{Height, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::schema::PatternKind;
    use crate::stock::StockShape;
    use crate::tools::{Tool, catalog};

    /// A block, a coupon in front of it, and the operation "Op" of `kind` on the coupon, in a folder of 2 copies when `folder`. Copy 2
    /// is off the block too, so the path has no finding.
    fn world(kind: OpType, center_cutting: bool, folder: bool) -> (World, History) {
        let w = crate::world::new_world();
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("coupon", cube(Point3::new(-10.0, 75.0, 24.0), Point3::new(10.0, 85.0, 30.0))));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&w, AddTool::new(&w, "Mill", Tool { center_cutting, ..mill }).expect("tool"));
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, .. } = &mut p {
            (*top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(27.0));
            (*retract_z, *clearance_z) = (Height::fixed(40.0), Height::fixed(55.0));
        }
        h.execute(&w, CreateOperation::new(&w, "Op", "Mill", SrcRef::Entity("coupon".into()), p).expect("create"));
        if folder {
            let row = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 10.0 };
            h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &["Op".to_owned()]).expect("folder"));
        }
        (w, h)
    }

    /// The stamp of "Op" now, and as a build before the salt wrote it.
    fn stamps(w: &World) -> (u64, u64) {
        let e = crate::model::find_by_name(w, "Op").expect("Op");
        let op = crate::model::operation_of(w, &e).expect("operation");
        let read = || current_stamp(w, &op.tool, &op.src, &op.params, "Op", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        SKIP_SALT.with(|c| c.set(true));
        let before = read();
        SKIP_SALT.with(|c| c.set(false));
        (now, before)
    }

    #[test]
    fn only_a_mill_that_does_not_cut_at_its_centre_moves_its_stamp_in_a_folder() {
        for (kind, center_cutting, folder, moves) in [
            (OpType::Contour, false, true, true),
            (OpType::Face, false, true, true),
            (OpType::Pocket, false, true, true),
            (OpType::Contour, true, true, false),
            (OpType::Contour, false, false, false),
            (OpType::Trace, false, true, false),
        ] {
            let (now, before) = stamps(&world(kind, center_cutting, folder).0);
            assert_eq!(now != before, moves, "{kind:?}, cuts at its centre {center_cutting}, folder {folder}");
        }
    }

    #[test]
    fn a_cache_saved_before_the_fix_reads_stale_one_time_and_does_not_post() {
        let (w, mut h) = world(OpType::Contour, false, true);
        h.execute(&w, GenerateOperation::new(&w, "Op").expect("generate"));
        let (now, before) = stamps(&w);
        let path = std::env::temp_dir().join(format!("camcraft-9347-{}.camproj", std::process::id()));
        crate::project::save(&w, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let stamp = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
        let load = |text: &str| {
            std::fs::write(&path, text).expect("write");
            let back = crate::world::new_world();
            crate::project::load(&back, &path).expect("load");
            back
        };
        let status = |w: &World| status_of(w, &crate::model::find_by_name(w, "Op").expect("Op"));
        assert_eq!(status(&load(&text)), OpStatus::Ok, "a cache of this build is current");
        let old = load(&text.replace(&stamp, &format!("\"stamp\": {before}")));
        let _ = std::fs::remove_file(&path);
        assert_eq!(status(&old), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&old).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("Op: inputs moved since generation"), "{err}");
        History::default().execute(&old, GenerateOperation::new(&old, "Op").expect("generate"));
        assert_eq!(status(&old), OpStatus::Ok, "one time");
        assert!(crate::posting::post_setup_unwritten(&old).is_ok());
    }
}
