//! The scoped salt of #10187. The first rapid of a path is now read from the
//! clearance height down, as the post sends it. A path that opens with a rapid of no
//! length at its Retract height, inside the stock, had a clean verdict before. A cache
//! made then reads Stale once and cannot post. The parameters do not state how a path
//! opens. So the scope is each operation that the reading is for and that has a Retract
//! of its own: without one, a path opens at the clearance height.
//!
//! Provenance: our own staleness design (`stamp`, `#3704`, the `#10002` pattern);
//! no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the salt into `h` where a path can open under its clearance height.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::first_traverse::opens_low(params) {
        h.write(b"first-rapid-from-the-clearance-10187");
    }
}

#[cfg(test)]
thread_local! {
    static SKIP_OPENING_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_OPENING_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{Height, KIND_COUNT, OpType, seed_params};

    /// Whether the salt changes the digest of `params`.
    fn salted(params: &OpParams) -> bool {
        let digest = |skip: bool| {
            SKIP_OPENING_SALT.with(|c| c.set(skip));
            let mut h = std::hash::DefaultHasher::new();
            write(params, &mut h);
            SKIP_OPENING_SALT.with(|c| c.set(false));
            h.finish()
        };
        digest(false) != digest(true)
    }

    fn contour(retract: Option<Height>) -> OpParams {
        let mut p = seed_params(OpType::MultiAxisContour.ordinal());
        let OpParams::MultiAxisContour { retract_z, .. } = &mut p else { panic!("MultiAxisContour") };
        *retract_z = retract;
        p
    }

    #[test]
    fn only_a_contour_with_a_retract_of_its_own_reads_stale() {
        assert!(salted(&contour(Some(Height::fixed(42.0)))));
        assert!(!salted(&contour(None)), "it opens at its clearance");
        let others = (0..KIND_COUNT).filter(|k| *k != OpType::MultiAxisContour.ordinal());
        assert!(others.map(seed_params).all(|p| !salted(&p)));
    }
}
