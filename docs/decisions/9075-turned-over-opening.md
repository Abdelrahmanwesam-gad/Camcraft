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
- `GENERATOR_OUTPUT_VERSION` moves 8 -> 9 in the same PR (the #3704 law, stamp.rs:13):
  the fix changes generator output (a path the false refusal refused now generates
  clean, and a path saved with the false `ShankHit` warning reads Ok today because a
  verify warning does not move the stamp). Every cache a project saved under the old
  number reads Stale once and clears on regenerate. The goldens that digest the
  version are re-recorded in the same PR, per the re-record notes in those
  files: `waterjet_profile` (WATERJET_STAMP_BEFORE_5107), `wire_stamp`
  (ONE_PROFILE_STAMP), `deburr_cache_stamp` (LEGACY_AUTOMATIC_STAMP),
  `machine/laser_lead_plan` (LASER_STAMP_BEFORE_5107), the `thread_entry` drill
  constant (DRILL_STAMP_BEFORE_7461; the thread constant stays the pre-#7461
  reading the test asks the current stamp to differ from), `rotary_flow_lead`
  (the lead-off stamp, retaken per the #7207 pattern), `contour_auto_level`
  (the legacy zero-floor pin, 9_349_404_557_261_162_513) and the three legacy
  stamps of `contour_dxf_sketch/open_chain_side_compat` (LegacyOpen,
  LegacyInside, LegacyOutside). The version-floor const in
  `contour_auto_level/floor_stock.rs` moves 8 -> 9 with the bump.

**The fixture re-stamp.** Every shipped example project reads Stale once under
the new number, so the stamp lines of the 29 `examples/**/*.camproj` are
renewed in the same PR, the shape of the salt re-stamps (`10c106cfdd`,
`2d19e5477f`, `aa6bf2c5ff`: "only the stamp lines change"). 75 of the 78
lines differ from main across the 29 files: three keep main's values on
purpose (below).

The value written to a renewed line is the **fresh-load live digest**: what
`operation::op_stamp` computes on a freshly loaded document, the same target
the past re-stamps used ("the old value is the digest without the salt",
`2d19e5477f`). A local probe (never committed) walked every
`examples/**/*.camproj`, loaded each with the same `project::load` the tests
use, and printed each operation's saved stamp, its live digest and its
derived status: 74 of the 78 operations match, 4 do not.

**Why not regeneration-derived values.** A first probe pass regenerated every
operation in memory before reading the stamps, and its values went into the
tree; the full verification caught it red -
`first_part_posts_the_shipped_program` and
`ramp_limit::stating_changing_or_clearing_a_limit_marks_the_operation_stale`
failed (SUITE_EXIT=101, 2 of 65 gate steps). The program-ahead rest term
digests each predecessor's *cached path signature*: `Ahead` (rest/ahead.rs)
holds no stamp field, and rest.rs:42 records that a recorded `stamp` term
"was the first design". A regeneration pass rewrites the predecessors'
caches, so every operation regenerated after a drifted predecessor inherits a
rest term computed from moves that were never saved. The four wrong values
are exactly such inheritances: catalog first-part Pocket1 + Drill1 (after
Face1's 38 -> 39 move change), root first-part Drill1 (after Pocket1's
204 -> 239) and guide-3d 3D Finish1 (after 3D Pocket1's 2220 -> 1256). All
four read Stale on a fresh load. A stamp line never enters a live digest, so
the fresh-load pass has no fixed point to chase: one pass, no regeneration,
mutually consistent values. Catalog Pocket1 + Drill1 take their live digests
(`12410925846959210402`, `16083338479882234060`): their moves are identical
under regeneration, so the cache post equals the regen post, the goldens do
not move, and the ramp_limit Ok pin is restored.

**Three operations keep main's stamp on purpose (Stale by design).** Root
first-part 2D Pocket1 + Drill1 and guide-3d 3D Finish1 carry caches that
predate the current generation law: root Pocket1 regenerates 204 -> 239
moves (a different lead-in), Drill1 regenerates with the per-rev feed 115
against the saved 300 (`5d9ca61fb5`), guide-3d Finish1 regenerates
1829 -> 4206. The shipped goldens encode the current-law regeneration output,
not the caches: `examples/first-part.nc` line 60 is `G00 X-46.49 Y-26.54
Z45.` - the regeneration lead-in (the caches say -46.5/-26.55) - and lines
312-330 post `G73 ... F115.` (the cache feed is 300). On main these
operations read Stale, and `cam.generate` skips the Ok ones and regenerates
the Stale ones (script/api.rs:238), so `process` reproduces the .nc
byte-for-byte on every run. Stamping them Ok would switch the post to the
stale caches and break `first_part_programs`; main's values (differ from any
v9 digest) keep main's exact regeneration sequence, including Drill1's regen
reading Pocket1's fresh 239-move cut. Renewing those caches and regenerating
the .nc files would be golden churn outside #9075: a fixture-hygiene finding
is recorded, not done here. (`guide_3d_posts` asserts post success and size
only, but main's pattern is the anchor for all three.)

The drift the first pass measured stands as an observation, with one
correction: a test in the tree does compare the posted program against a
fresh regenerate's product - `first_part_programs` posts and compares the
shipped .nc - and that comparison is what pinned the mechanism above. The
last-digit precision family (`rough-finish` 3D Pocket1, the four `five-axis`
surfaces, `indexed` Tilted pocket: 1-2 ulp, equal counts) and the older
recordings (catalog Face1 38 -> 39, `guide-workholding` 2D Contour1 45 -> 30)
move no stamp on a fresh load: their lines carry the live digest, the
operation reads Ok, and the cache post matches the golden (the example
catalog suites and `catalog_2d_first_part` are green in the verification
runs). None of these files reaches the Carried arm the fix changes.

The three WRITE_GOLDEN families (`first-continuous-4axis-part`,
`first-4axis-part`, `first-router-part`) regenerate to bit-identical moves
(probe), so their stamp lines renew the same way and their .nc files stay
untouched; the suite run below is the check that `continuous_project::compare`
and the posting tests accept the renewed files.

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
- A scoped salt file (the stamp_9000 pattern) instead of the version bump: a salt
  tightens (an old cache cannot post a feed that the new law refuses); this fix
  loosens a false refusal, and the #3704 law gives the bump for a defect fix that
  moves generator output. Dropped.

**What it would cost to change later.** Going back to the raw tops brings the false
refusal back (a turned-over opening reads as stock again). The version bump cannot be
undone per project: every cache saved under 9 reads Stale once after a later bump,
which is the settled cost of the #3704 law.

**The word before the merge.** The issue carries the note: "More than one law reads
this grid. A repair at `into_tops` makes some of them accept a program that they
refuse now. Such a change needs the word of the maintainer before its merge." The PR
carries this note; the merge waits for that word.