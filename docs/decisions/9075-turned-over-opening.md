## #9075 - A holder in the air of a turned-over opening reads the opening as stock

**What was decided.** `Held::into_tops` (crates/app/src/stock_sim_held.rs) gives the
Carried arm `b.display()` instead of the raw `b.dex`. The rest grid now reads a column
the program cut through as air, the same reading the viewer path
(`verdict_with_credits`, stock_sim_held.rs:328) and `Body::display`
(crates/sim/src/stock_sim/carry.rs:370) already made.

A cut-through is not a flag: the engine keeps it as `top < floor`, both finite
(carried_read.rs). `Body::carry` swaps top and floor on a flip
(`top[j] = tz - f; floor[j] = tz - t`, carry.rs:347-353), so a column cut through in
the first setup has its old underside as a finite standing top after the turn, with a
floor above it. `empty_at` (carry.rs:259) reads that column air (`t < f`), and
`display` sets its top to `NEG_INFINITY` when the floor is judged. The raw tops kept
the finite height, so the laws that read the rest grid saw a full column and refused
a holder standing in the air of the opening: "shank/holder at move N collides with
the uncut stock".

- A right holder in the air of the opening goes. Where the program can not prove the
  opening, the refusal stays: an unjudged floor keeps the raw reading (`display`
  returns the raw dex when `!floor_judged`), and a column with material standing
  (a partial cut, e.g. a 5 mm floor left under the opening) keeps its top, because
  `empty_at` is false for it.
- Staleness through a scoped salt, `crates/app/src/operation/stamp_9075.rs`:
  the #3704 law gives a bump **or** a scoped salt ("generator output changes bump
  the version or write a scoped salt so affected caches read Stale and cannot
  post before regeneration", stamp.rs). The salt
  `turned-over-opening-reads-air-9075` is written into the digest of an
  operation whose setup carries stock from an earlier one
  (`setup_stock::uses_carried_stock`) - exactly the reach of the fix:
  `Body::display` differs from the raw tops only when the floor is judged, and
  a floor is judged only by a turn (`floor_judged || turn.flips()`, carry.rs).
  An operation of the first setup, of a setup with its own stock, or of a
  document without setups keeps its stamp bit-for-bit (the implicit-setup law);
  every operation of a carried setup reads Stale once and cannot post before
  regeneration. A cache saved with the false `ShankHit` warning reads Ok today
  because a verify warning does not move the stamp; the salt is what moves it.

**The rework, on the coordinator's decision.** The first head of this PR
(coor ORDER, seq 221723, 2026-12-29: "no version bump, a stamp salt with its
own module (only the operations that it reaches), examples and goldens back
to main") replaced the version-bump path the first head carried:
`GENERATOR_OUTPUT_VERSION` 8 -> 9, the re-recording of the nine test
constants that digest the version (`waterjet_profile`, `wire_stamp`,
`deburr_cache_stamp`, `machine/laser_lead_plan`, `thread_entry`,
`rotary_flow_lead`, `contour_auto_level` + `floor_stock`,
`contour_dxf_sketch/open_chain_side_compat`) and the renewal of 75 stamp
lines of the 29 shipped example projects. That head passed the full
verification (SUITE_EXIT=0, quick gate 65 steps, 0 failed, 0 stalled). The
reworked head puts the examples and the constants back to their base values
and carries the scoped salt instead.

No shipped example carries stock from an earlier setup (no `examples/**`
declares `FromPrevious`), so the scoped salt moves no shipped stamp line:
the example projects stand at main's values and no golden moves. Root
first-part Pocket1 + Drill1 and guide-3d 3D Finish1 stay Stale by design,
exactly as on main, and the shipped `.nc` files keep encoding main's
regeneration sequence (the reading recorded during the first head's
verification: `examples/first-part.nc` line 60 `G00 X-46.49 Y-26.54 Z45.`
is the regeneration lead-in, and lines 312-330 post `G73 ... F115.` against
the cache feed of 300).

**The lesson of the dropped re-stamp path (kept as a record).** The first
head's re-stamp wrote fresh-load live digests - what `operation::op_stamp`
computes on a freshly loaded document ("the old value is the digest without
the salt", `2d19e5477f`). A first probe pass regenerated every operation in
memory before reading the stamps, and its values went red in the full
verification: `first_part_posts_the_shipped_program` and
`ramp_limit::stating_changing_or_clearing_a_limit_marks_the_operation_stale`
(SUITE_EXIT=101, 2 of 65 gate steps). The program-ahead rest term digests
each predecessor's *cached path signature*: `Ahead` (rest/ahead.rs) holds no
stamp field, and a regeneration pass rewrites the predecessors' caches, so
every operation regenerated after a drifted predecessor inherits a rest term
computed from moves that were never saved. The fresh-load pass - no
regeneration, one pass, no fixed point to chase, a stamp line never entering
a live digest - was the correct target. The machinery is dropped with the
version bump; the lesson stands for any future re-stamp.

**What the fix clears, and what it does not** (the pinning test's readings,
crates/app/tests/drill_prior/slot_stack_9000.rs):

- The false refusal's family is the carried-grid readings: `FluteShort { at: 12,
  depth_mm: 20.0 }` and `ShankHit` at moves 17, 18, 22 and 23. On the turned-over
  row before the fix they stand (the baseline reading with the committed assertion,
  `9075-measure-A.log`); after the fix the suite is green
  (`gate-logs/test-20261229-055029`): the turned-over row carries neither, and the
  upright row never carried them (a column whose raw top sits below the block is
  not stock to the laws on either reading).
- `Gouge` (moves 2, 3, 7, 8, 12, 13, 17, 18, 22, 23) and `RapidInPart` (moves 4, 6,
  9, 11, 14, 16, 19, 21, 24) are part-mesh readings of the fixture: its part cube
  is never cut, so the slot runs inside the part on every row, on every turn. The
  pre-fix upright reading (`9075-measure-B.log`) carries exactly the same two lists
  as the post-fix one: the fix changes no finding they name. They are not this
  issue's, and the pin does not touch them.

**Every reader of the changed grid** (the nine production callers of `into_tops`),
with what changes for it:

1. `rest.rs:311` `PriorPlan::sweep_batch` - the "program ahead" grid the laws read.
   Cut-through columns read air now instead of a finite old underside. This is the
   fix: the law (c) re-read and law (c5) wide_reach no longer refuse a holder in the
   air of a proved opening (the false finding of #9075).
2. `rest/staged.rs:73` `StagedPrior::simulate` - the same grid into `PriorState.grid`,
   which becomes `verify_prior` in generate (generate.rs:5058-5064). Same change.
3. `rest/declared_over.rs:97` `cut_by` - a declared block cut by the ops that cut it.
   Air columns read air; a cut-through column proves the opening.
4. `rest/standing.rs:141` `standing_stock` - the stock the program sim enters the
   setup with. Air columns read air now.
5. `rest/standing.rs:238` `carried_placed_body` - the carried body of active pattern
   placements. Same change.
6. `rest/setup_sure.rs:65` `box_on_lattice` - reads the lattice only ("the carried
   columns give only the lattice, never a height"). `display` clones the dex and
   changes values, never the lattice: nothing changes for it.
7. `rest/highest.rs:129` `opened()` - the Carried arm via `into_body`. Air columns
   read air; `recorded()` (:153-166) already writes columns the record reads lower
   as air, so the two readings now agree.
8. `stock_state/mod.rs:244` - the chain-sim finish: `finish(d, cap_box)` receives the
   air columns as `NEG_INFINITY` tops, the Dexel air convention `display` and
   `display_standing` (carry_bounds.rs:77) already use.
9. `operation/standing_way.rs:339` - the pattern-copy standing way. Air columns read
   air now.

`prior_material_top` (#5622, verify/prior.rs:365) does not read the raw tops: it reads
the retained carried spans through `carried_top_in_disk` (history, fail-closed) and
falls back to `prior_surface`. Its reading is unchanged. The drill laws keep their
memory of recorded cuts per column; no law in the tree needs a new one for this fix.

**Why there.** The issue names the cause: `Held::into_tops` gives tops only, floors
gone, so readers see a full column. `Body::display` already makes the column air for
the view, and the verdict path already uses it; the rest grid was the one reading
left with the old finite height. The change is one arm of one function, and it makes
the grid agree with its own doc ("The tops standing") and with `empty_at`.

**What was considered and dropped.**

- A repair at the verify feed alone (generate.rs:5058-5064): the same false reading
  flows to every reader of the rest grid, and the grid would then disagree with
  itself between laws. Dropped.
- A per-column memory of carried spans with a limit, for a law that asks at many
  points (the note of the issue): nothing in the tree asks that today; `display`
  gives the air per column from the floors the body already keeps. Dropped; the note
  stands if a law later needs it.
- The version bump 8 -> 9 with the fixture re-stamp: the first head of this PR
  carried it (and passed the full verification), and the coordinator's decision
  replaced it with the scoped salt. The bump moved every stamp of every
  project and churned 75 stamp lines of 29 example projects plus nine test
  constants, while the fix reaches only the operations of carried setups.
  Dropped.
- A finer scope than the setup's carry (by operation kind, or by a probe of
  the carried grid at stamp time): a grid probe would simulate the carry on
  every status read, and a kind scope risks missing a kind that reads the
  grid. `uses_carried_stock` is the cheap setup-level predicate, and it is
  exactly the condition under which `display` can differ from the raw tops.
  A carried setup without a flip gets the salt and regenerates to identical
  output - a harmless over-scope. Dropped in favour of the setup-level scope.

**What it would cost to change later.** Going back to the raw tops brings the false
refusal back (a turned-over opening reads as stock again), and a cache saved under
the salt would then read Ok with the old findings: dropping the salt per project
leaves that gap, so the salt stands with the fix. The #3704 discipline stands for
later changes: a fix that moves generator output bumps the version or writes a
scoped salt in the same PR.

**The word before the merge.** The issue carries the note: "More than one law reads
this grid. A repair at `into_tops` makes some of them accept a program that they
refuse now. Such a change needs the word of the maintainer before its merge." The PR
carries this note; the merge waits for that word.