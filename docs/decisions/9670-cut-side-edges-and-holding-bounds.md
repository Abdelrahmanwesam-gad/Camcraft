## #9670 - Cut-side bounds on steep flanks, crossing ribs, fine cusps, non-quarter turns, and `Body::holding_bounds`

- **What was decided**:
  1. Per-gap slope selection in `side_search::Side::steep_in` (`side_cross::cut_steep`): standard 4:1 `STEEP` applies when overlapping cuts stay within 4:1; cones use their exact `cot` slope, and rounded or tilted cuts use `Caps::cap` down to `0.002` mm instead of pruning below `4.0`.
  2. In `carry_cut::flanks` and `carry_cut::walls` plus `side_cross`: `flat_endmill` cuts only elide `flanks` when straight and axis-aligned, non-axis frames project every component in `walls`, and `at_walls` includes 2D line/arc crossing vertices and narrow-gap midpoints (`< cell`).
  3. In `carry_cover::covering`: before dropping `history` on non-quarter turns, `fold_tilted_features` probes filtered 2D cut crossings, acute corner bisectors, and close-wall midpoints along the tilted Z axis and folds non-film spans into the carried columns (`#9351`'s `carry_cover` covers the widened columns while `!body.has_continuous_history()` stays true).
  4. Non-quarter vertical turns (`[0, 0, 30]`): thick corners already hold from `#9351` (`PR #9428`), and thin `< cell/5` corner posts are held by `fold_tilted_features`.
  5. `Body::holding_bounds` widens XY via `side_reach` and widens Z via `carry_bounds_z::widen_z` (2D branch-and-bound + crossing probes) when continuous history is kept, so callers (`face_job::entered_bounds`, `setup_stock::incoming`, `setup_sheet::taken`, `setup_stock_view`) read cusps between grid lines accurately.

- **Why**:
  Fixed global grids (`1x1`, `5x5`, or `PLACES` with `STEEP = 4.0`) always miss arbitrarily narrow teeth between crossing slanted/arc cuts or steeper tapered/ball flanks, whereas per-interval slope bounds and analytical cut-boundary crossings target only the features that need closer rays without densifying flat areas.

- **Considered and dropped**:
  - Increasing the global `PLACES` sampling density or uniform `5x5` grid resolution everywhere: misses features narrower than the step size while multiplying ray work on smooth passes.
  - Keeping full continuous `History` across non-quarter turns: would reverse the column-hull contract enforced by `carry_tilt` and `carry_tilt_tests::block_turned_30_about_x_reads_exact`.

- **Cost to change later**:
  Local to `crates/sim/src/stock_sim/` (`side_cross.rs`, `side_cross_geom.rs`, `carry_bounds_z.rs`, `side_reach.rs`, `side_search.rs`, `side_cap.rs`, `carry_cut.rs`, `carry_cover.rs`, `carry_bounds.rs`), with no public API changes.
