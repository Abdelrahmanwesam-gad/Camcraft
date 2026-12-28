## #9729 - Verify a leaning rapid that turns more than 180 degrees in B on the short way round too

**What was decided.**

- When `rapid_stack_lean::places` sees a leaning rapid whose canonical `B` values at start and end differ by more than 180 degrees, it collects poses along both `midpose::even_intervals` (the canonical path) and `midpose::even_intervals_short_way` (the `short_letters` path through `B = +-180`).
- `midpose` exposes `even_intervals_short_way` (`Cut::Letters` with `short = true`) so every step along the short way round stays within `STEP` (0.5 mm at the stack's far end).
- A rapid is named (`Warning::ShankHit`) when either path brings a shank or holder band below the stock top and meets standing stock. A rapid that stays clear on both paths (such as `Z80`, or over cut-down air) stays clear.
- Added a scoped `#3704` staleness salt (`crates/app/src/operation/stamp_9729.rs`) for operations that can lean past 90 degrees (`max_tilt_deg > 90.0` or `Finish3D` with `holder_tilt > 90.0`) so saved projects that can hold a `|B1 - B0| > 180` turn read `Stale` once instead of posting silently. Operations with `max_tilt_deg <= 90.0` keep their stamps unchanged.

**Why.**

- Previously, `places` used `midpose::intervals` along the canonical path (`B100 -> B0 -> B-100`) and relied on `coarse = widest > STEP + 1e-6` to raise the check height by `widest` (~0.6 mm). When the ends cleared the block by 0.8 mm or more (`B100` to `B-100`, `B91` to `B-91`), or when `180.2 / 179.8` stayed under `STEP` (`B90.1` to `B-90.1`), `low_bands` saw only the overhead path and returned `Clear`, missing the short way round under the tip.
- Sampling both letter paths directly verifies the physical region either machine convention can sweep, without false positives when the whole region is air.

**Dropped.**

- Refusing every `|B1 - B0| > 180` turn unconditionally: rejects turns that are clear in both directions (such as `Z80` or over faced-down air).
- Checking only `even_intervals_short_way` without `even_intervals`: would miss an obstacle hit only on the canonical overhead path if a controller writes the canonical letters directly.
- Salting all multi-axis operations regardless of `max_tilt_deg`: unnecessary churn on `max_tilt_deg <= 90.0` projects (including `five-axis.camproj`) whose poses stay in `B in [-90, 90]`.

**Cost to change.**

- Small and local: one helper in `midpose.rs`, one walk call in `rapid_stack_lean::places`, and one scoped stamp module `stamp_9729.rs`.
