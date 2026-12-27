## #9539 - Lateral rapids at a copy read the carried stock and sub-cell walls

**What was decided.** `rapid_copies::judge` now passes Copy 1's actual carried solids (`carried.solids`), rather than the uncarved outer box `raw.solid`, as the `first` reference to `past_the_first` and `all_in_it`. When a setup has earlier operations (`copies.cuts`), `past_the_first` does not short-circuit on `covers(first, ...)` and also subtracts Copy 1's cuts before judging which regions Copy 1 already cleared. In `camcraft_sim::stock_sim::thin_gaps_onto`, each non-vertical facet of `solid` is clipped to each overlapping cell of `lattice` and tested at interior points against `first` (less Copy 1 cuts), so walls narrower than one cell (such as the 0.500 mm wall in Y) are kept without overflowing across shared outer boundaries.

**Why.** In #9539, Setup1 carried a stepped stock with a 28.0 mm land and a 30.0 mm wall into Setup2. `raw.solid` gave a 30.0 mm outer box across the whole part, so `gaps_between` hid the shifted wall at Copy 3 inside that box, while sub-cell walls outside the box could also pass between cell centers of `DeclaredGaps::of`. Keeping `thin_gaps_onto` inside `crates/sim/src/stock_sim/` keeps `rapid_copies.rs` under the 400-line limit and places geometry-only code in `sim`. Note that when Setup1 cuts two flat slots less than one grid cell apart in X (`0.5 mm`), the carried `Body` dexel drops the thin pin upstream before `rapid_copies` runs (see #9406). Note also that #9539's `118` degree `DR-0600` drill cone clears `Z30` geometrically at `d = 5.25 mm`, while `rapid_hits(..., Reads::Whole)` conservatively checks the full tool disc at copies, holding #9539 as in the issue's non-folder control.

**What was dropped.**

- Replacing `first` everywhere with `-inf` (checking full `solid` without `first`). That would trigger grid quantization and `model_excess` halos along edges where Copy 1 already stood cleanly beside `first`.
- Refining the `lattice` grid finer and finer. That increases cost and only shrinks the missed wall width without closing sub-cell features.

**What it costs.** Each facet of `solid` inside `area` clips against the cells of its XY bounding box when `gaps_between` has not already reached the facet's Z. This adds work proportional to the number of overlap cells per copy window, bounded by `cx.model_excess` and `cell`.

**To change it later.** Remove `thin_gaps_onto` from `crates/sim/src/stock_sim/` and revert the `carried_first` / `first_cut` parameters in `crates/app/src/operation/rapid_copies.rs::past_the_first`.
