//! The block under a page whose Source is a stock. No part is the one part in it, so
//! a place can lie on the side of the block, which stays when a body in it moves.
//! Provenance: our own stock law, and plain point to segment distance.

use flecs_ecs::prelude::World;

use super::bodies::{Part, picked, stock_at};
use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::Triangle;
use crate::operation::{SrcRef, stock_facets};
use crate::schema::Operation;

/// The facets of each stock that the source names, in the setup. Empty: it cannot be
/// read, and then nothing says what lies on it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Block(Vec<Vec<Triangle>>);

impl Block {
    pub(super) fn of(world: &World, op: &Operation, part: &Part) -> Self {
        let stocks = match &op.src {
            // The places in a stock belong to the one part in it.
            _ if matches!(part, Part::One(_)) => Vec::new(),
            SrcRef::Stock => vec![SrcRef::Stock],
            _ => picked(op).into_iter().filter(|n| stock_at(world, n).is_some()).map(SrcRef::Entity).collect(),
        };
        Self(stocks.iter().map(|src| stock_facets(world, op.setup.as_deref(), src).unwrap_or_default()).collect())
    }

    /// Whether the point is as near to the side of a block, seen from above. A block
    /// that has no upright side can be near to each point.
    pub(super) fn near(&self, p: Point2, reach: f64) -> bool {
        self.0.iter().any(|facets| {
            let at = |q: crate::geometry::Point3| Point2::new(q.x, q.y);
            let sides = facets.iter().map(|t| [at(t.a), at(t.b), at(t.c)])
                .filter(|[a, b, c]| ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() <= 1e-6);
            let gap = sides.flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)]).map(|(a, b)| point_segment_distance(p, a, b)).reduce(f64::min);
            gap.is_none_or(|gap| gap <= reach)
        })
    }

    pub(super) fn known(&self) -> bool {
        self.0.iter().all(|facets| !facets.is_empty())
    }
}
