//! The solid law with an allowance of its own for each move (#9434).
//!
//! Provenance: our own reading over [`super::solid`]; no other source. A
//! move that goes into a model by design (a chamfer, a mark) is granted what
//! the caller measured for that move, and no other move is granted it.

use super::probe::Cutter;
use super::solid::{judged, Exemptions, SolidLaw};
use super::types::Warning;
use super::warning::{unjudged, EnvelopeUnjudgedWhy};
use crate::cl::Toolpath;
use crate::geometry::Triangle;

/// [`super::solid_hits`] with `allow[i]` in place of [`SolidLaw::allow`] for
/// move `i`. A list that is not one finite number for each move is refused
/// ([`Warning::EnvelopeUnjudged`]), never read as a grant.
pub fn solid_hits_each(path: &Toolpath, facets: &[Triangle], cutter: &Cutter, law: &SolidLaw, allow: &[f64]) -> Vec<Warning> {
    if allow.len() != path.moves.len() || allow.iter().any(|a| !a.is_finite()) {
        return unjudged(Some(0), EnvelopeUnjudgedWhy::Unjudgeable);
    }
    judged(path, facets, cutter, law, Exemptions { each: allow, ..Exemptions::none() })
}
