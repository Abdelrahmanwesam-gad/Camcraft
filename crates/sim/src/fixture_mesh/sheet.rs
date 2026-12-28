//! A surface with nothing behind it (#9034, #9146). Some exporters write
//! each facet two times, one time in each winding. The edges of such a mesh
//! pair up, so [`FixtureMesh::build`] takes it as closed, but each ray
//! crosses the two copies and every point reads as outside: the solid is
//! empty. The second copy need not reuse the same corners. Another
//! diagonal is the same empty sheet. A copy 0.001 mm smaller leaves a
//! skin that thin: the sample stands off the facet far enough to be
//! outside that skin, and still inside a solid of 0.02 mm.
//!
//! Provenance: our own design on the inside test of `ray`. No vendor
//! material.
//!
//! ## The law here
//!
//! - **Nothing solid on either side is a sheet.** A normal solid has steel
//!   on one side of each facet. A second copy of the same corners is not
//!   required (#9146).
//! - **A wall between two bodies is no sheet.** Two boxes that share a face
//!   also write it in the two windings. There is steel on its two sides, and
//!   the inside test is right.

use super::gjk::{add, cross, dot, scale, sub};
use super::FixtureMesh;

/// How far from the facet its two sides are read, in pads of the mesh.
const PADS: f64 = 1e3;

/// Least reach of that sample, in millimetres. It crosses the 0.001 mm
/// skin of #9146 and stays inside a closed solid of 0.02 mm.
const SKIN_MM: f64 = 2e-3;

impl FixtureMesh {
    /// Does this mesh have a facet with nothing solid on either side?
    /// Then [`Self::contains`] cannot say what is inside that surface.
    /// A second copy of the same corners is not required (#9146).
    #[must_use]
    pub fn has_sheet(&self) -> bool {
        self.tris.iter().any(|t| {
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let l = dot(n, n).sqrt();
            if !(l.is_finite() && l > 1e-12) {
                return false;
            }
            let mid = scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0);
            let off = scale(n, (PADS * self.pad).max(SKIN_MM) / l);
            !super::ray::inside(self, add(mid, off)) && !super::ray::inside(self, sub(mid, off))
        })
    }
}
