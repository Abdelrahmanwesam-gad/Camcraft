# docs/decisions/9721-block-contact-class

## #9721 - The block selection reads the whole contact class of the vise

**What was decided.** The seat check reads a block against the vise as one
contact class: the rotated footprint of its eight corners (`block_spans`,
#9669) against the finite steel of the jaws and its height interval against
the height of the vise.

- `jaw` is the overlap of the footprint with the finite jaw bands
  `[face - jaw_body_depth, face]` and `[face, face + jaw_body_depth]` on both
  jaw faces, clamped to the band: `into(band) = band.1.min(hi) - band.0.max(lo)`,
  clamped at 0. A block that only straddles the back face says how far it
  stands in (2 mm for the probe of #9721), not how far its far edge reaches.
  The reading is valid only while the block's Z interval meets
  `[0, jaw_height]`: a block above the jaw top stands over the vise, not in
  it.
- A block stays in the reading while `along && meets && (in_steel || stands ||
  carries)`: the rotated along span reaches the vise mesh; `meets` - its Z
  interval meets `[0, jaw_top]` (#9733: the question is whether the range
  meets the vise, not where the range starts); and it reaches a jaw steel
  band with its Z interval inside the jaw height (`in_steel`), the opening
  (`stands`), or stock over its footprint (`carries`, #9674).
- `between` gains a `jaw_top` parameter. Its one caller,
  `soft::shims_between`, folds the top of the soft-jaw steel
  (`steel_box[2].1 - v.at.pos.z`) with `p.jaw_height`: a soft jaw is taller
  than the vise's own jaw, and a block that reaches into it above the vise
  jaw top is still in the vise.
- The BLOCKER 3 stopgap of #9669 in `seat_check_vise.rs` (the centre rule
  kept until #9674 gave the plain vise its full answer) is removed with its
  test rewritten to the full answer: the four rows give named in-jaw holds at
  the finite-band depths (25.000, 25.000, 63.000, 73.000), the post is
  refused, and the part keeps its own height reading.
- `foot_spans` (#9674's four-corner helper) is dropped: `block_spans` is the
  one footprint rule, shared by the selection, the soft path's retain and
  `out_of_place`. `highest` keeps its `carries` filter (#9674): a block that
  only stands in a jaw says nothing of the height of the part.
- The parallels arm is main's, unchanged. `beyond()` keeps its unrotated
  length: it is called only for `Kind::Bars`, whose rails are axis-aligned by
  construction - the pre-check's note on `seat_check_soft.rs:175-179` is
  validated against the merged tree: the block reads there use the rotated
  `block_spans`.

**Why.** The pre-check of the PR (comment 8162215992) reproduced two missed
holds and two false holds on both built-in vises: a block straddling the back
face of a jaw and a rotated block reaching the jaw from its end passed
silently, while a rotated block clear of the entire vise mesh and a block
above the jaw top were falsely held. #9733 reported the opposite boundary: a
block that stands on the table and reaches up into the vise was dropped
because its bottom is not over `-base_height` (exactly -69 fails `>`), so its
steel stands in the soft jaw with no finding. The ordered refit asks for the
whole contact class - finite jaw-volume overlap using the rotated block
footprint and its height interval, preserving non-carrier exclusion from the
part-height reading - with intersecting and disjoint controls at the back
faces, ends and vertical boundaries. The probe of the pre-check is pinned as
`probe9721_geometry_boundaries` (16 rows, both vises, both signs), and the
three silent rows of #9733 are pinned upright and upside down with the
fully-under exclusion.

**What was considered and dropped.**

- The unclamped far-edge reading of #9674 (the chosen far edge must stay
  inside the jaw's back boundary). Dropped: it rejects a block that straddles
  the back face, and where it reads, an unclamped penetration would report
  82.200 mm for a block that stands 2 mm in - the pre-check describes the
  expected reading as the 2 mm overlap.
- Retention by opening overlap only (main's `stands`). Dropped: it misses a
  row that stands wholly inside the steel band (the Y30 row of the #9674
  table) and the back-face probe.
- Retention by `carries` only for a block with no steel contact. Dropped: the
  soft-jaw rows of #9669 (a block wholly in the soft jaw, no stock over it)
  must stay in the reading for `out_of_place` to name them.
- Main's `level` gate for blocks (`zsel > -base_height`). Dropped: that lower
  bound is exactly the #9733 omission; `meets` replaces it for blocks, and
  the fully-under exclusion (`ztop > TOL`) keeps a block that carries nothing
  out. Amended by the review of this branch (BLOCKER 1): `meets` has two
  branches - the #9733 form above, and, for a block that carries stock, the
  bars' own reach (`zbot > -base_height && zbot < jaw_height + the stock's
  height`). Stock drawn with its top at or under the vise floor still stands
  over the block, and the seat then refuses the job by number ("15.000/20.000/
  50.000 mm off its floor", pinned by number) instead of dropping the block;
  a block 75 mm under stays out, as on main.
- Z interval against `[0, jaw_height]` only, with no `jaw_top`. Dropped: a
  block above the vise jaw top but within the soft jaw's steel would go
  silent - a regression against main, which keeps it and `out_of_place` names
  it.

**Expectation changes, recorded.** Two expectations in
`block_in_plain_vise.rs` move with the clamped reading, both for the Y30 row
(the footprint spans 26 to 34, the band starts at 22): the table row and the
taller-block test read 8.000 mm, not 12.000 mm. This is the ordered finite
band semantics of the refit, not a loosened check: the old number measured
past the back of the jaw.

**Found by the first gate run on this branch, fixed before the push.** The
first compile-clean run of the three test binaries failed three tests, all in
`block_in_plain_vise.rs`, and the probe caught both causes:

- The selection gated the block out with `stands` inside the along-jaw check
  (`inside = stands && X-span`), while the decision above keeps the across
  position as one of the three readings of `keep`, not a gate of its own. A
  block that lies wholly past the outer jaw face (`stands` false) was dropped
  even with `in_steel` true: the back-face rows of the probe (2.000 mm on both
  vises), the Y30 table row and the taller-block test all read empty. Fixed:
  `inside` is the along-jaw (X-span) check alone, as this file decided from
  the start. Every row that passed before keeps its retention (all soft-jaw
  rows have `stands` true or are excluded by `meets`; `rotated_clear_end`
  stays out by the X-span check), so only the three failing rows change.
- The probe's `above_jaw` rows deliberately stack a block above the jaw top,
  which lifts the fixture top (45.450) above the drill clearance the fixture
  used (45.000); an unrelated post law (a rapid that starts under the fixture
  top) then refused the post and the row read a mismatch. The fixture
  clearance in `block_in_plain_vise.rs` moves to `TALL + 45` so the post
  answers for the seat check alone. No assertion of the probe or of the other
  tests changes; the seat-check readings are untouched.

**The rework of the two reviews of this branch (ORDER of the coordinator),
one rule each.** The seat never makes a job that posts where it was held
before with a block in another place:

- `steps` never moves a block that carries nothing (BLOCKER 2): an
  upside-down block has no plan of its own, its origin stands over the part,
  and a `Move` step would drive its steel into the vise base. The pin: no
  `Step::Move` for the block, the seat still applies, and the job ends clean.
- A block that stands in a jaw steel refuses the seat (point 5): no step
  moves the steel out of the jaw, so the refusal "stand the block between the
  jaws" wins over a seat error and `seats()` is false.
- A block that carries nothing says nothing of its floor (SHOULD-FIX): the
  loose filter reads `(carries && over off the floor) || across bars`, so a
  stop that stands beside the stock is no finding.
- The across span of a block is cut to the X range of the vise before it is
  read (SHOULD-FIX, `block_across_within`): a slanted block that lies past
  the end of the vise says nothing of the jaw steel where no corner of its
  footprint stands. The soft path cuts to the vise and to each soft jaw the
  same way. Pinned: a 30 x 8 block turned 45 degrees, 10 mm past the end of
  the vise, reads no finding at Y15 and "3.657 mm in a jaw" at Y30, on both
  vises.
- The nest is read in the jaw's own frame (point 3): the direction test of
  the review pins it - a nest x 0 to 20 of each jaw, cut through, and a
  10 x 8 block at X+10 and X-10 at Y+28 and Y-28: the blocks in the nests
  give no finding, the blocks at the other ends are held with "10.000 mm in
  the soft jaw". The code was already right; the test is new.
**The page's word for a block in a jaw steel, recorded.** The not-judged line of the
vise card (#9496) stands where the seat check has none of its own word. Point 5 above
gave the seat check its own word for a block that stands in a jaw steel, so the
`a_block_in_a_jaw_takes_the_good_words_away` test of `vise_card_grips_tests.rs` moves
with it, and this is the only expectation of another PR that the rework changes: the
block in the jaw now answers the page through the seat check's refusal row ("stand the
block between the jaws", on the Workholding lines of the setup page, naming the vise
and the block), and the not-judged line is gone for it - the card's own rule. The
clear block on the vise floor and clear of the jaws keeps its good words and gives no
refusal. Nothing is loosened: the test still holds no good word on the hold, still
holds the clash warning of the placement dialog and still holds "moved to the stock".
