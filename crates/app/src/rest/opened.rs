//! What a V2 Bore or a V2 Circular may count on of the program ahead (#4889),
//! beside the reader of the copies of a pattern folder (`copies`, `pilots`,
//! #9212), which reads the stock and the drills at each place. This only takes
//! away: a suppressed operation drills nothing, a move with a pose of its own is
//! not along the axis of an upright hole, and a probe that sets the work offset
//! moves all that was cut before it.
//!
//! Provenance: our own document model of the program order (#3012).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::pilots::{DrillAhead, drills_at_each_place};
use crate::operation::{OpParams, OpType};
use crate::{active_program, model, setup};

/// The drills ahead of one operation, one list for each place that it is cut at. The default is no drill.
#[derive(Debug, Clone, Default)]
pub struct Opened {
    places: Vec<Vec<DrillAhead>>,
    /// A probe ahead sets the work offset after an operation cut: no cut before it has a place that is known.
    moved: bool,
}

fn suppressed(world: &World, name: &str) -> bool {
    model::find_by_name(world, name).is_some_and(|e| active_program::is_suppressed(world, &e))
}

/// The operations of the setup that stand before the last probe ahead of `name` that sets a work offset.
fn before_probe(world: &World, name: &str, op_setup: Option<&str>) -> Vec<String> {
    let here = setup::effective(world, op_setup);
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for (n, e) in setup::operation_order(world).into_iter().take_while(|(n, _)| n != name) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed && setup::effective(world, op.setup.as_deref()) == here) else { continue };
        if matches!(op.params, OpParams::Probe { set_wcs: Some(_), .. }) {
            out.clone_from(&seen);
        } else {
            seen.push(n);
        }
    }
    out
}

impl Opened {
    /// The drills ahead of `name` in its setup.
    #[must_use]
    pub fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let before = before_probe(world, name, setup);
        let mut places = drills_at_each_place(world, name, setup, |n| !suppressed(world, n) && !before.iter().any(|b| b == n));
        places.iter_mut().flatten().for_each(|d| d.moves.retain(|m| m.axis.is_none() && m.rotary.is_none()));
        Self { places, moved: !before.is_empty() }
    }

    /// The stock that was cut before stands where it was planned.
    #[must_use]
    pub fn in_place(&self) -> bool {
        !self.moved
    }

    /// The radius that is open at each place, by `read`, the radius that the drills of one place opened there: the smallest one.
    pub fn open(&self, read: impl Fn(&[DrillAhead]) -> Option<f64>) -> f64 {
        self.places.iter().map(|drills| read(drills).unwrap_or(0.0)).reduce(f64::min).unwrap_or(0.0)
    }
}

/// What the stamp holds of it beside the digest of the program ahead, which has the copies: each drill that is suppressed, or that a
/// probe moved.
pub(crate) fn write(world: &World, name: &str, op_setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let before = before_probe(world, name, op_setup);
    h.write_u8(u8::from(!before.is_empty()));
    let here = setup::effective(world, op_setup);
    for (n, e) in setup::operation_order(world).iter().take_while(|(n, _)| n != name) {
        if model::operation_of(world, e).is_some_and(|op| op.params.kind() == OpType::Drill && setup::effective(world, op.setup.as_deref()) == here) {
            h.write_u8(u8::from(suppressed(world, n)) + 2 * u8::from(before.contains(n)));
        }
    }
}
