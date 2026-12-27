//! #8648: the rapids beside the tabbed levels of a 2D Contour rise over the
//! stock as the last change of the path: after the links over the fixtures and
//! over the "Do not touch" items, and before the verification. So the routes,
//! the heights and the notes of these links are those of the path without the
//! lift, and no later step moves a raised rapid.
//!
//! A raised rapid is judged by the laws that the post and the verification have
//! for it, at each place where the program cuts the path. Where one of them
//! hits, or a fixture cannot be read, the rapid stays and a note says so.
//!
//! Provenance: our own order of the laws of this program; no vendor material consulted.

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::{Move, TiltedFrame, Toolpath};
use crate::fixture::MeshedFixture;
use crate::geometry::Point3;
use crate::machining2d::{ARC_FIT_TOL, TabLift};
use crate::tools::ToolGeom;
use crate::verify::{AVOID_PAD, AVOID_VERIFY_TOL, AvoidSpec, Workholding};

/// What a raised rapid is judged with.
pub(super) struct Judge<'a> {
    pub tool: (&'a ToolGeom, &'a HolderStack),
    /// The fixtures and the steel of the machine, as the post reads them.
    pub wh: Workholding<'a>,
    pub spindle: Option<(f64, f64)>,
    pub meshes: &'a [MeshedFixture],
    /// The fixtures that cannot be read.
    pub unread: &'a [String],
    /// The protected items, in the frame of the path.
    pub avoid: Option<&'a AvoidSpec>,
    /// The frame of the path; `None`: the world.
    pub frame: Option<&'a TiltedFrame>,
    /// The shift of each place where the program cuts the path, in the world.
    pub places: Vec<[f64; 3]>,
}

impl Judge<'_> {
    /// Does the tool hit something on these rapids? `items`: with the gap of the
    /// links over the items, so that no later link moves them.
    fn hits(&self, moves: &[Move], items: Option<&AvoidSpec>) -> bool {
        let own = Toolpath::new(moves.to_vec());
        let world = self.frame.map_or_else(|| own.clone(), |f| f.world_path(&own, ARC_FIT_TOL));
        !self.unread.is_empty()
            || self.places.iter().any(|&place| {
                let there = moved(&world, |p| Point3::new(p.x + place[0], p.y + place[1], p.z + place[2]));
                !crate::fixture_struck::path_hits(&there, self.tool, &self.wh, self.spindle, self.meshes).is_empty()
                    || items.is_some_and(|spec| {
                        let there = self.frame.map_or_else(|| there.clone(), |f| moved(&there, |p| f.to_local(p)));
                        spec.hits_named(&there, AVOID_VERIFY_TOL).map_or(true, |hits| !hits.is_empty())
                    })
            })
    }
}

/// The path with its points moved, each move upright in its own frame.
fn moved(path: &Toolpath, to: impl Fn(Point3) -> Point3) -> Toolpath {
    Toolpath::new(path.moves.iter().map(|m| Move { from: to(m.from), to: to(m.to), ..*m }).collect())
}

/// `path` with its rapids beside the tabbed levels raised.
pub(super) fn last(mut path: Toolpath, lift: TabLift, judge: &Judge<'_>, z_ceiling: Option<f64>) -> Toolpath {
    let items = judge.avoid.filter(|spec| !spec.is_empty()).map(|spec| AvoidSpec { clearance: spec.clearance + AVOID_PAD, ..spec.clone() });
    if let Some(spec) = judge.avoid.filter(|_| judge.frame.is_none()) {
        // The links over the items come first. The verification lays them once
        // more on the same rapids, and says then what it could not lay.
        let said = path.notes.len();
        let _ = super::avoid::route_links(&mut path, spec, z_ceiling);
        path.notes.truncate(said);
    }
    let raised = lift.raise(&mut path, |moves| judge.hits(moves, items.as_ref()));
    // The note of a link over a fixture names the height of that link.
    if raised > 0 && path.notes.iter().any(|n| n.starts_with("fixture: ") && n.contains("raised over the workholding")) {
        path.notes.push(format!("tabs: {raised} rapid(s) beside the tabbed levels cross at Z {:.3}, over the stock", lift.plane()));
    }
    path
}
