//! #9636: the feeds of a face to size that nobody gave. They are those of its
//! tool for the material of the stock: the feed of the row in force
//! (`cutting_rows::row_in`), whose speed the operation runs, and a quarter of it
//! to plunge, the share of the start values 300 and 1200. Neither is above those
//! start values, which a face to size had before: a faster tool does not raise
//! them here. A feed that somebody gave stays as it is.
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use flecs_ecs::prelude::World;

use super::{CommandError, FaceToSizeSpec};
use crate::start_feeds::{MOST, feed_for, plunge_of};

/// The cutting and the plunge feed (mm/min) that `spec` runs on the active setup.
/// The plunge feed that nobody gave is at most that of the tool, and at most 300,
/// also under a higher cutting feed. `None`: a feed is missing, and the tool states none.
#[must_use]
pub fn face_to_size_feeds(world: &World, spec: &FaceToSizeSpec) -> Option<(f64, f64)> {
    if let (Some(feed), Some(plunge)) = (spec.feed(), spec.plunge_feed()) {
        return Some((feed, plunge));
    }
    let tool = crate::model::find_by_name(world, spec.tool()).and_then(|e| crate::model::tool_of(world, &e))?;
    let material = crate::stock_material::in_force(world, crate::setup::active(world).as_deref());
    let its = feed_for(&tool, material)?.min(MOST);
    let feed = spec.feed().unwrap_or(its);
    Some((feed, spec.plunge_feed().unwrap_or_else(|| plunge_of(feed.min(its)))))
}

/// [`face_to_size_feeds`], or the refusal.
pub(super) fn or_refuse(world: &World, spec: &FaceToSizeSpec) -> Result<(f64, f64), CommandError> {
    face_to_size_feeds(world, spec)
        .ok_or_else(|| CommandError::Needs(format!("face to size needs a feed and a plunge feed: the tool '{}' states no feed", spec.tool())))
}
