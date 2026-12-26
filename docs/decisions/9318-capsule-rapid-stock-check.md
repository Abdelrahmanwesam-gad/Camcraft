## #9318 - Catch uncut sub-step cores inside a lateral rapid's capsule

**What was decided.** Keep [`verify::rapids::rapids_in_stock`] on its fast `d / RINGS` station-and-footprint march, and add a capsule quadtree backstop (`crates/sim/src/verify/rapids_capsule.rs`) that runs only on lateral rapids below `stock_top_z` that passed the march. Using `CutIndex::near_capsule` and the triangle inequality (`dist(p, chord) + half_diag <= r` with `clear_of_island` when `cx.model` is present), it prunes cleared tiles in one check and subdivides down to `MIN_HALF = 0.01 mm` so uncut cores narrower than `d / RINGS` (both Case 1's `0.194 mm` core after Face and Case 2's `0.232 mm` core) emit `Warning::RapidInStock` and block posting.

**Why.** In `Circular`, a ring link lifted to a user-specified `retract_z` below `stock_top_z` or below an earlier `Face` cut crosses the central uncut core at the exact height the user configured. The `RINGS = 8` footprint (`d / RINGS ~ 0.374 mm` for a 6 mm tool) stepped clean over cores narrower than `0.374 mm` on both cases, allowing unsafe rapids to post silently. Fixing the verifier's rapid law fixes Case 1, Case 2, and any other operation whose rapid crosses a thin uncut core or rib, instead of special-casing `Circular` link heights in `camcraft-motion`.

**What was considered and dropped.**
1. *Increasing `RINGS` globally (e.g. `RINGS = 64`) or reducing station step everywhere*: increases per-station sample counts by ~64x-512x across every lateral rapid in every operation, adding substantial cost even on large clean pocket floors.
2. *Changing `Circular` ring link lifting in `camcraft-motion` only*: would not flag Case 2 (`Retract / Retract` with `retract_z = 12 < stock_top = 13`) as `RapidInStock` and would leave the verifier's rapid law blind to thin uncut cores in other 2D/3D paths.

**What it would cost to change later.** Self-contained inside `crates/sim/src/verify/rapids_capsule.rs` with one helper on `CutIndex` and one call site in `rapids.rs`; changing `MIN_HALF` or swapping the backstop is a one-module edit with no schema or UI impact.
