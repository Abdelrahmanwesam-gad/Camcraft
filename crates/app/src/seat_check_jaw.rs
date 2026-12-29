//! The steel of a jaw of a built-in vise, for a block that is drawn in it (#9674,
//! `seat_check`). The one place that says where that steel is: the plain vise
//! (`seat_check_shims`) and the vise with soft jaws (`seat_check_soft`) both read it here.
//!
//! - **The frame of the vise** is on its floor, or on the step of a grip jaw. So a jaw goes
//!   from Z0 up to [`vise_grip::jaw_reach`], and under a step it goes on down to the floor.
//! - **Under the step** the face is further in, by the width of the step.
//! - **A dovetail lip** is steel over the top of the jaw, as `vise::self_centering` draws it.
//! - **A touch is not steel in steel**: a share of up to [`TOL`] on an axis is none.
//!
//! Provenance: our own geometry over the profiles of `vise::mesh` and
//! `vise::self_centering`.

use super::Steel;
use super::bed::cut;
use super::shims::{block_across_within, block_corners, block_spans};
use crate::held_stock::{Foot, Plan, Range, TOL};
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip;

/// One box of the steel of a jaw, all along the vise, in the frame of the vise.
pub(super) struct JawSteel {
    /// On the side of the vise frame's +y.
    pub(super) plus: bool,
    pub(super) across: Range,
    pub(super) up: Range,
    /// The body of the jaw, from the frame up to its top. A leaning block is read there by
    /// its box, as before; in each other part it is read by its steel.
    body: bool,
}

/// The steel of the two jaws of `p`.
pub(super) fn steel(p: &ViseParams) -> Vec<JawSteel> {
    let (faces, top, back) = (vise_grip::jaws(p), vise_grip::jaw_reach(p), p.jaw_body_depth);
    // Each part from its face to its back, both read from the face of the jaw.
    let mut parts = vec![(0.0, back, (0.0, top), true)];
    if let ViseStyle::SelfCentering(sc) = &p.style {
        if sc.has_grip() {
            parts.push((-sc.grip_width, back, (-p.seat_height(), 0.0), false));
        }
        if sc.lip_height > 0.0 {
            parts.push((0.0, sc.lip_depth.min(back), (top, top + sc.lip_height), false));
        }
    }
    let both = |(face, back, up, body): (f64, f64, Range, bool)| {
        [
            JawSteel { plus: false, across: (faces.0 - back, faces.0 - face), up, body },
            JawSteel { plus: true, across: (faces.1 + face, faces.1 + back), up, body },
        ]
    };
    parts.into_iter().flat_map(both).collect()
}

impl JawSteel {
    /// The face that a block must stand clear of.
    pub(super) fn face(&self) -> f64 {
        if self.plus { self.across.0 } else { self.across.1 }
    }

    /// Do the heights `z` of the setup meet this steel of a vise whose frame is at `floor`?
    pub(super) fn meets(&self, z: Range, floor: f64) -> bool {
        z.1.min(floor + self.up.1) - z.0.max(floor + self.up.0) > TOL
    }

    /// How far across the vise a block reaches, at the heights of this steel and within
    /// `along`; `None` when it does not meet them. It can still stand clear of the steel.
    pub(super) fn span(&self, block: &Steel, foot: Foot, height: f64, plan: &Plan, floor: f64, along: Range) -> Option<Range> {
        let spans = block_spans(block, foot, height, plan);
        if !self.meets(spans[2], floor) || spans[0].1.min(along.1) - spans[0].0.max(along.0) <= TOL {
            return None;
        }
        let across = if self.body {
            block_across_within(block, foot, height, plan, &[along])
        } else {
            across_at(block, foot, height, plan, along, (floor + self.up.0, floor + self.up.1))
        };
        (across.0 <= across.1).then_some(across)
    }

    /// How deep the span `across` stands in this steel.
    pub(super) fn depth(&self, across: Range) -> f64 {
        (across.1.min(self.across.1) - across.0.max(self.across.0)).max(0.0)
    }

    /// How far the span `across` reaches past the face, for a vise with soft jaws. What stands
    /// clear behind the step or the lip reaches past nothing.
    pub(super) fn past(&self, across: Range) -> Option<f64> {
        let past = if self.plus { across.1 - self.across.0 } else { self.across.1 - across.0 };
        (self.body || self.depth(across) > TOL).then_some(past)
    }
}

/// The across span of that part of a block which stands within `along` and the heights `z`.
/// The block is convex, so its ends are on its faces.
fn across_at(block: &Steel, foot: Foot, height: f64, plan: &Plan, along: Range, z: Range) -> Range {
    let corners = block_corners(block, foot, height, plan).map(|(a, b, z)| [a, b, z]);
    let mut out = (f64::INFINITY, f64::NEG_INFINITY);
    for face in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
        let mut poly = face.map(|k: usize| corners[k]).to_vec();
        for (axis, r) in [(0, along), (2, z)] {
            poly = cut(&poly, axis, r.0 + TOL, 1.0);
            poly = cut(&poly, axis, r.1 - TOL, -1.0);
        }
        out = poly.iter().fold(out, |o, q| (o.0.min(q[1]), o.1.max(q[1])));
    }
    out
}
