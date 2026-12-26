//! #9330: the stock that a setup takes from the one before it, as the law of a
//! first rapid on a top reads it ([`super::on_standing_top`]). Two readings: the
//! uncut block, which is cheap and never too low, and the body that the cuts
//! left, which is read only where the block gives a finding.
//!
//! The declared stock of the setup is not in it: a start on the setup's own
//! block is the choice of the user.
//!
//! Provenance: our own design over our own rest chain; no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::geometry::Point3;

/// An axis-aligned box, `(min, max)`.
type Bounds = (Point3, Point3);

/// The operation that asks, and the radius of its tool.
pub(super) struct Carried<'a> {
    pub world: &'a World,
    pub op_name: &'a str,
    pub setup: Option<&'a str>,
    pub tool_r: f64,
}

/// The uncut stock that a setup is entered with.
pub(super) enum Uncut {
    /// Nothing is carried in.
    Nothing,
    /// The block of the rest chain. The cuts ahead can have made it lower.
    Block(Bounds),
    /// Blocks that no cut of the program ahead touched: it only probes there.
    Whole(Vec<Point3>),
}

impl Uncut {
    /// The points that no point of the stock is higher than, along any axis.
    pub(super) fn corners(&self) -> Vec<Point3> {
        match self {
            Uncut::Nothing => Vec::new(),
            Uncut::Block(b) => corners_of(*b),
            Uncut::Whole(points) => points.clone(),
        }
    }
}

impl Carried<'_> {
    pub(super) fn uncut(&self) -> Uncut {
        match crate::rest::carried_stock_block(self.world, self.op_name, self.setup) {
            Ok(Some((_, block))) => Uncut::Block(block),
            // The rest chain does not stop in a setup that only a probe runs in,
            // and a refused carry has no block: the blocks as they stand.
            _ => {
                let points = super::standing_top::carried_uncut(self.world, self.op_name, self.setup);
                if points.is_empty() { Uncut::Nothing } else { Uncut::Whole(points) }
            }
        }
    }

    /// The corners of the stock that really comes in. A body that cannot be
    /// read keeps its uncut block: too much stock is the safe side.
    pub(super) fn left(&self, uncut: &Uncut) -> Vec<Point3> {
        let Uncut::Block(block) = uncut else { return uncut.corners() };
        match crate::rest::carried_stock_body(self.world, self.op_name, self.setup, self.tool_r, *block) {
            Ok(body) => body.map_or_else(Vec::new, |(bounds, _)| corners_of(bounds)),
            Err(e) => {
                tracing::warn!(op = %self.op_name, "the carried body is unreadable, its uncut block is judged: {e}");
                uncut.corners()
            }
        }
    }
}

fn corners_of((lo, hi): Bounds) -> Vec<Point3> {
    (0..8).map(|i| Point3::new([lo.x, hi.x][i & 1], [lo.y, hi.y][(i >> 1) & 1], [lo.z, hi.z][i >> 2])).collect()
}
