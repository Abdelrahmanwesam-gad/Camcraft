//! The scoped salt of #9310: under stock over Top Z, a helix turn of a Circular
//! vault with Pass start Outside dropped more than one stepdown and cut up to
//! 4.23 mm with a 3 mm stepdown under `OpStatus::Ok`. A cache made before reads
//! Stale once.
//!
//! Scope: each vault with Pass start Outside that can fly a helix. As in #9231,
//! a helix can stand in for an Arc or a Ramp that does not fit, so each entry
//! but Plunge takes the salt, and each Helix transition. The stock over Top Z is
//! read when the path is made and is not in the parameters, so a job without
//! such stock reads Stale once too. Pass start Inside and Auto and the flat disk
//! keep their helix and their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9231
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PassStart;
use crate::machining3d::Entry3D;

/// Whether #9310 can change the path of this operation.
fn applies(params: &OpParams) -> bool {
    let OpParams::Circular { vault, pass_start, entry, links, .. } = params else {
        return false;
    };
    *vault && *pass_start == PassStart::Outside && (*entry != Entry3D::Plunge || links.transition == Some(Entry3D::Helix))
}

/// Write the #9310 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"circular-vault-helix-over-stock-9310");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9310): digest as a document saved before the salt did.
    static SKIP_9310: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9310.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::tools::Tool;

    const TOOL: &str = "EM-1000-4FL";
    /// The same tool, but not centre-cutting.
    const NO_PLUNGE: &str = "FM";

    fn circular(dome: bool, start: PassStart, e: Entry3D, transition: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { vault, pass_start, entry, links, .. } = &mut p {
            (*vault, *pass_start, *entry, links.transition) = (dome, start, e, transition);
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn an_outside_vault_that_flies_a_helix_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, NO_PLUNGE, Tool { center_cutting: false, ..tool.clone() }).expect("tool"));
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let helix = Some(Entry3D::Helix);
        for name in [TOOL, NO_PLUNGE] {
            let stale = |p: &OpParams| {
                let digest = |before: bool| {
                    SKIP_9310.set(before);
                    let s = current_stamp(&world, name, &part, p, "C", None).expect("digest").0;
                    SKIP_9310.set(false);
                    s
                };
                digest(true) != digest(false)
            };
            // The generator can put a helix in the place of an Arc or a Ramp.
            for e in [Entry3D::Helix, Entry3D::Arc, Entry3D::Ramp] {
                for t in [None, helix, Some(Entry3D::Arc), Some(Entry3D::Ramp), Some(Entry3D::Plunge)] {
                    assert!(stale(&circular(true, PassStart::Outside, e, t)), "{name}, {e:?}, {t:?}: a helix can be in the path");
                }
            }
            assert!(stale(&circular(true, PassStart::Outside, Entry3D::Plunge, helix)), "{name}: a Helix transition");
            for t in [None, Some(Entry3D::Arc), Some(Entry3D::Ramp)] {
                assert!(!stale(&circular(true, PassStart::Outside, Entry3D::Plunge, t)), "{name}, {t:?}: no helix radius");
            }
            assert!(!stale(&circular(false, PassStart::Outside, Entry3D::Helix, helix)), "{name}: the flat disk");
            assert!(!stale(&circular(true, PassStart::Inside, Entry3D::Helix, helix)), "{name}: Inside keeps its helix");
            assert!(!stale(&circular(true, PassStart::Auto, Entry3D::Helix, helix)), "{name}: Auto keeps its helix");
            assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "{name}: another kind keeps its stamp");
        }
    }
}
