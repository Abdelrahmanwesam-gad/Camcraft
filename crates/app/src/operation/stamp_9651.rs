//! The scoped salt of #9651: the drill cycle chain is seeded on the first
//! hole at `clearance.max(r_z)` and opens with the approach rapid (#690's
//! posted-program law). With the clearance at or below the R plane the
//! generator's own rapid to the R plane is a zero-length move the builder
//! drops, and the chain now states a zero-length anchor at the seed ahead of
//! the cut - the path moves, so a cache made before reads Stale once. With
//! the clearance over R the generator's own rapid has real length and the
//! chain is unchanged, so those caches keep their stamp. The salt reads the
//! two heights as they stand: a height that is not a fixed number cannot be
//! compared here and takes no salt, exactly as the traverse salts read the
//! stated traverse heights.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #5766 / #7026 scoped-salt pattern); no vendor material.

use std::hash::Hasher;

use super::*;

/// Write the #9651 salt into `h` for a Drill whose clearance stands at or
/// below the R plane.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if let OpParams::Drill { clearance_z, top_z, .. } = params {
        // `top_z` is the cycle's R plane (the generator's `r_z`): at or
        // under it is exactly the case whose opening rapid replaced the
        // dropped zero-length move.
        if clearance_z.is_fixed() && top_z.is_fixed() && clearance_z.offset <= top_z.offset {
            h.write(b"drill-opening-rapid-9651");
        }
    }
}