# docs/decisions/9651-drill-opening-rapid.md

## #9651 - the drill chain opens with a rapid over the first hole

**What was decided.** The drilling chain (`crates/motion/src/drilling/cycle.rs`)
is seeded with `PathBuilder::approached` instead of `PathBuilder::new`. With
the clearance plane at or below the R plane the seed already stands on the R
plane, the generator's own rapid to the R plane is a zero-length move the
builder drops, and before the fix the first recorded motion was the hole's
cut - a feed out of the tool-change position in the posted program. The
approach law states a zero-length rapid at the seed ahead of the first
non-rapid move, so every Drill cycle (Drill, Peck, Deep with and without the
deep-hole group, taps, bores) now opens with a rapid over the first hole.

**Why.** #690's posted-program law: the first motion after the tool call is
a rapid on the clearance plane, never a feed out of the tool-change position.
#9651 reported the law broken for the drilling chain when the clearance sits
at or below the R plane (Centroid mill and the lathe posts posted a slanted
feed through the part; verify stayed silent). The other clearance-seeded
generators (sinker, picks, side, deburr, thread entry, the 2-D and 3-D
machining families) already use `approached`; the drilling chain was the
remaining generator seeded at a height that can equal its own first move.

**What was considered and dropped.**

- `push_standing(MoveKind::Rapid, ...)` stated ahead of the first cut by
  hand in `cycle.rs`: dropped - it would need a new branch per cycle kind or
  a pre-loop push that fires even when the generator's own rapid has real
  length (changing the over-R chain, which must stay byte-identical).
  `open()` fires only when the first move is not a rapid, so the over-R
  chain is untouched by construction.
- Seeding the builder at `clearance_z` alone (no `.max(r_z)`): dropped - the
  seed height law (`start_z = clearance.max(r_z)`) keeps the two truths in
  agreement bit for bit, and the hop plane reads the same value.
- Changing `PathBuilder::push` to state an opening rapid for every path:
  dropped - the approach is a property of a generator's seeding law
  (#690's clearance-seeded paths), not of every builder; a lathe seeded at
  its own station and a hole list seeded on its first hole keep their
  behaviour (`seat_approach`'s doc names them).

**What it would cost to change later.** The one line at the seed is the
whole mechanism; reverting it restores the old chain exactly (the over-R
chain never changes). The pinning tests (`crates/motion/src/drilling/tests_opening_rapid.rs`,
`crates/app/tests/drill_opening_rapid.rs`) fail if a future change drops the
opening rapid or alters the over-R chain.
## Rework (PR #9923, decision 8196399293) - the opening rapid stays inside the group

**What changed after the first push.** The first repair moved the rapid ahead
of the cycle group in the posted text. The coordinator's second pre-read
(8196336717) showed two faults in that shape: it would have changed the canned
programs of `main`, and three lathe posts would have lost their #1026 refusal.
The rework decision keeps the generator's law (the chain opens with the rapid,
as above) and repairs the readers instead:

- **One helper gives the cut place.** `Cycle::cut` (`crates/cl/src/cl/cycle.rs`)
  over `opening_rapid` skips a leading opening rapid of no length (a Rapid at
  the hole's anchor xy at the R plane, within 1e-6) and returns the index of
  the cut. Each reader that needs the place of the cut uses it:
  `post/fine_bore.rs` (the G76 shift reading), `sim/verify/fine_bore.rs`,
  `sim/verify/reach.rs`, `sim/verify/prior.rs`,
  `sim/verify/kerf_stock_top.rs`, and `motion/drilling/axial.rs` - the census
  of `first_move` readers found the axial reader as the extra one. The canned
  posted text and the lathe refusals stay as on `main`: no reader changes what
  a post writes.
- **The salt for old paths** (`crates/app/src/operation/stamp_9651.rs`): the
  Drill stamp salts a cache whose clearance stands at or below the R plane -
  there the opening rapid replaced the dropped zero-length move and the chain
  changed, so those caches read Stale once. With the clearance over R the
  generator's own rapid has real length and the chain is unchanged: no salt,
  the control keeps its stamp. Both heights must be fixed numbers to compare
  (a non-fixed height takes no salt, as the traverse salts read the stated
  heights). No GENERATOR_OUTPUT_VERSION bump: the salt is scoped to the Drill
  variant, every other op's stream is unchanged.
- **The rows.** The posted-text rows carry the job of the issue: with the
  deep-hole group set, the six posts the issue names (Centroid mill, Fanuc,
  Haas, Centroid, Doosan Puma and Sinumerik Lathe) must write the group job
  with a rapid first - red on `main` for all six (each posted a feed first:
  `G01 ... Z48`), green on this tree. The postable row (R 2 over the top,
  clearance 1 over the top) proves a job a user can post opens with a rapid
  through the app path; it is green on `main` too - with the clearance under R
  that shape already opened with a rapid - so it is a postability guard, not a
  red pin. The fine-bore row pins the Haas G76 at R through the helper's cut
  place (red at the first PR head: "no shift move at the bottom of its
  chain" - the anchor occupied the first-move slot the shift reading needed).
  The clamp row pins the safety law the pre-read asked to keep: a clamp higher
  than a clearance at R holds the post by the name of the clamp; green on both
  trees.
- **The salt pin** (`crates/app/tests/drill_saved_before_9651.rs` + fixture
  `fixtures/drill_opening_rapid_pre_9651.camproj`, recorded at 35a7785693 -
  the tree before #9651, GENERATOR_OUTPUT_VERSION 8): a project saved before
  the fix loads its at-R and under-R drill caches Stale once and the post
  refuses them by name; the over-R control keeps its stamp; regenerated, the
  document posts. Red without the salt (`Ok` vs `Stale`), green with it. The
  fixture is never re-recorded on a later tree: it must hold the old law's
  path.
- **The lathe first block is not of this PR.** With no law reading a lathe's
  first traverse (`mill_order` is false for a lathe, `judge` returns before it
  reads), Fanuc, Haas and Centroid Lathe write `G00 X0. Z<R>` from the place
  where the tool stands. Filed as its own issue #9950 (P1, area:post) with the
  lines of the pre-read.

**Watch at merge time.** The pin fixture and the DO control assume
GENERATOR_OUTPUT_VERSION stays 8 and the app lib's Drill stamp inputs stay
field-identical since 35a7785693 (verified: `git diff 35a7785693 <head> --
crates/app/src/` empty at the rework start). If `main` bumps the version or
adds a stamp input to another op before this merges, the over-R control and
the fixture's stamps must be re-checked against the new tree.
