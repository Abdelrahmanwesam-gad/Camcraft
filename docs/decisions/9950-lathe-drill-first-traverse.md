# Decision: First traverse check for lathe axial drilling (#9950)

Date: 2026-12-29
Agent: m3-agy · mkinney

## Context

On a lathe setup (`Kind::Lathe`), an axial drill (`OpParams::Drill` with empty `cross`) opens with one diagonal rapid `G00 X0. Z<R>` directly from the standing tool position to the R plane (`moves[0].to.z`), ignoring `clearance_z`. Previously `first_traverse` checked only mill orders (`mill_order`), so this opening rapid was never judged against stated fixtures.

## Chosen option

1. Add `first_traverse::judge_lathe_axial` (and `lathe_axial`) shared by `generate` and `first_traverse_live` to judge `moves[0].to.z` against `over.fixtures` via `verify::first_traverse_low` with `stock_top = f64::NEG_INFINITY`.
2. Add `#[serde(default)] lathe: bool` on `Warning::FirstTraverseLow` so persisted `.camproj` caches stay compatible while `warning_text` and UI `causes_words` state the lathe R-plane move and instruct raising the R plane (rather than `clearance_z`, which the lathe posts ignore on that block).
3. Add a scoped #3704 stamp salt (`first-traverse-lathe-drill-9950`) in `stamp_traverse` so pre-fix cached lathe drill toolpaths read Stale once and re-judge cleanly.

## Why

- Using `moves[0].to.z` judges the actual height emitted in `G00 X0. Z<R>` (even when `clearance_z` is higher than the fixture).
- Passing `f64::NEG_INFINITY` for `stock_top` avoids false positives against unfaced raw setup stock when a prior lathe `Facing` pass already lowered the bar end to `R`; `drill_reach` already judges prior/raw stock down to `R`.
- Reusing `Warning::FirstTraverseLow` keeps `CheckClass::Fixture`, live fixture re-checking in `first_traverse_live`, refusal folding, and `nc_sim` uniform with milling and cross-drilling.

## Dropped options

- **Judging against raw `over.stock_top`**: breaks valid face-then-drill lathe setups (`setup_align_lathe`, `drill_prior`) where raw bar stock starts taller than `R` before facing.
- **Adding a separate `Warning` variant**: duplicates `FirstTraverseLow` classification, merging, and refusal-folding logic across `sim`, `app`, and `ui`.
