# Issue #9769: Leaning cuts leave standing stock over their tilted flute volume in law (d7)

## What happens

Law (d7) (`sim::verify::rapid_stack_lean`) called `Rest::new(path, ...)` over the whole toolpath and checked standing stock with `rest.surface_before(q, at)`. `Rest` treats every cutting move as a vertical 2D disc clearing the entire infinite column above the move's tip. When an earlier cut leaned, any uncut stock standing above that leaning cutter read as air, hiding `ShankHit` collisions when a wide holder later turned or traversed through that standing metal.

## Choices made

1. **Separate upright and leaning cuts inside law (d7) rather than modifying `Rest` globally:**
   - *Chosen:* Keep `Rest` untouched for law (c) and upright cuts, pass a view of the path with leaning cuts converted to `Rapid` (preserving move indices and `bodies`) to `Rest::new`, and track leaning cuts separately in `LeaningCuts` (`rapid_stack_lean_cuts.rs` + `rapid_stack_lean_sweep.rs`).
   - *Dropped:* Changing `Rest` itself, which other laws rely on for upright column behavior and which would risk breaking unrelated tests outside (d7).
2. **Exact swept tilted cylinder + ball-nose sphere coverage along vertical lines `(qx, qy)`:**
   - *Chosen:* Intersect each leaning cut's swept flute cylinder (`s0..s1`) and ball-nose hemisphere (when `corner_r == radius`, `tip_angle == 0`, `flute_len >= 2*radius`, no `outline`/`pilot`/`undercut`) along `(qx, qy)` using analytical 2D stadium/circle XY support and ternary Z-extrema search; for turning/arc cuts, subdivide with `midpose::even_intervals` and shrink chord radius/span by sag + axis tilt error plus exact endpoints. Acquit a placed rapid band point `q` only if upright `Rest` cleared below it OR earlier leaning cuts continuously cover its `[low, high]` Z-interval below standing stock.
   - *Dropped:* Over-approximating leaning cuts by an upright bounding box or axis-aligned capsule, which would still over-clear metal and hide real strikes, or skipping swept-air credit altogether, which would falsely convict legitimate rapids passing through air cut by an earlier tilted pass.
3. **Scoped staleness salt (`stamp_9769`):**
   - *Chosen:* Add `leaning-cut-rapid-stock-9769` under `#3704` for the leaning operations covered by `stamp_9056::applies` (`Section::MultiAxis` outside `Undercut | Radial | Rotary | Revolve`, plus `Finish3D` with `holder_tilt`), and check `five-axis.camproj` / `example_catalog`.
   - *Dropped:* Bumping `GENERATOR_OUTPUT_VERSION` globally, which would needlessly churn upright 2D/3D/turning projects.

## Check

All listed `#9769` tests in `camcraft-app` (`drill_prior::leaning_link_9056`) and `camcraft-sim` (`verify::rapid_stack_lean`), plus `example_catalog*`, `clippy`, `cargo xtask gate quick`, and targeted `P1` heavy step pass after the final edit.
