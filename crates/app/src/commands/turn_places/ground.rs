//! What the places of a page stand on: the outlines and the edges of a source,
//! by their geometry alone. A new version of a body, or an edit of a drawing,
//! leaves a place alone when the outline nearest to it is the same one.
//! Provenance: our own content ids of edge chains, and plain point to polyline
//! distance.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::bodies::can_cut;
use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::feature::{self, Features};
use crate::geometry::sketch_chains::{ChainSegment, sample_segments};
use crate::geometry::sketch_data::SketchData;
use crate::geometry::{Point3, transform_point};
use crate::schema::{Location, Operation};
use crate::{model, sketch};

#[derive(Clone, Debug)]
enum Shape {
    /// The digest of the features tells two bodies apart at no cost.
    Body(Option<u64>, Arc<Features>),
    Drawing(Arc<SketchData>),
}

/// The bodies and the drawings that the source of an operation names.
#[derive(Clone, Debug)]
pub(super) struct Ground(Vec<(String, Shape)>);

/// The hash of an outline and its line.
type Outline = (u64, Vec<Point2>);

impl Ground {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        let shape = |name: &String| {
            let e = model::find_by_name(world, name)?;
            if let Some(sketch) = sketch::sketch_of(world, &e) {
                return Some(Shape::Drawing(sketch.data));
            }
            Some(Shape::Body(model::geometry_signature(world, &e), model::features_of(world, &e)?))
        };
        Self(can_cut(world, op).into_iter().filter_map(|n| shape(&n).map(|s| (n, s))).collect())
    }

    /// Whether a body or a drawing that is in both has other outlines.
    pub(super) fn differs(&self, now: &Self) -> bool {
        self.0.iter().any(|(name, old)| now.0.iter().any(|(n, new)| n == name && match (old, new) {
            (Shape::Body(a, _), Shape::Body(b, _)) => a != b,
            (Shape::Drawing(a), Shape::Drawing(b)) => !Arc::ptr_eq(a, b) && ids(a) != ids(b),
            _ => true,
        }))
    }

    /// Whether the outline nearest to each point is the same one in both. The
    /// points and the bodies are in the frame that `pose` gives.
    pub(super) fn holds(&self, now: &Self, pose: Location, points: &[Point2]) -> bool {
        let (old, new) = (self.outlines(pose), now.outlines(pose));
        points.iter().all(|p| {
            let near = nearest(&old, *p);
            !near.is_empty() && near == nearest(&new, *p)
        })
    }

    fn outlines(&self, pose: Location) -> Vec<Outline> {
        let at = |x: f64, y: f64, z: f64| {
            let p = transform_point(Point3::new(x, y, z), pose.pos, pose.rot);
            Point2::new(p.x, p.y)
        };
        self.0.iter().flat_map(|(_, shape)| match shape {
            Shape::Body(_, f) => feature::chains(f).iter()
                .map(|c| (hashed(&c.id), feature::chain_points(f, c).iter().map(|p| at(p[0], p[1], p[2])).collect())).collect::<Vec<_>>(),
            Shape::Drawing(d) => loops(d).map(|(segments, closed)| {
                let line = sample_segments(segments, closed, 0.01);
                let back = line.first().filter(|_| closed);
                (outline_id(segments), line.iter().chain(back).map(|p| at(p.x, p.y, 0.0)).collect())
            }).collect(),
        }).collect()
    }
}

fn loops(data: &SketchData) -> impl Iterator<Item = (&[ChainSegment], bool)> {
    let chains = data.chains();
    chains.closed.iter().map(|c| (c.segments.as_slice(), true)).chain(chains.open.iter().map(|c| (c.segments.as_slice(), false)))
}

/// An outline by its curves: not by its layer, which the id of a chain names.
fn outline_id(segments: &[ChainSegment]) -> u64 {
    hashed(&segments.iter().map(|s| format!("{:?}", s.curve)).collect::<Vec<_>>())
}

fn ids(data: &SketchData) -> Vec<u64> {
    let mut all: Vec<u64> = loops(data).map(|(segments, _)| outline_id(segments)).collect();
    all.sort_unstable();
    all
}

fn hashed(of: &impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// The outlines at the least distance: an upper and a lower edge can be equal.
fn nearest(all: &[Outline], p: Point2) -> Vec<u64> {
    let far = |line: &[Point2]| line.windows(2).map(|w| point_segment_distance(p, w[0], w[1])).fold(f64::INFINITY, f64::min);
    let gaps: Vec<_> = all.iter().map(|(id, line)| (far(line), *id)).collect();
    let least = gaps.iter().map(|(d, _)| *d).fold(f64::INFINITY, f64::min);
    let mut at: Vec<u64> = gaps.into_iter().filter(|(d, _)| *d <= least + 1e-6).map(|(_, id)| id).collect();
    at.sort_unstable();
    at.dedup();
    at
}
