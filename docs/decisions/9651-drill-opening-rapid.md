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