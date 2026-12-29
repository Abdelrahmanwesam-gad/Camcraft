## #9337 - The R plane law credits a hole the program ahead opened to the tool width

**Decided (2026-12-29), corrected on the review of #9850 (2026-12-29).** A
dive whose whole tool disc lies inside a hole that the setup's earlier
program already opened is no longer refused by the R plane law. Where
every drill of the program ahead reached the R plane Z at the cycle
centre with an open radius at least the tool's body radius, the read is
lowered to the hole's **true full-width floor** - `tip + body * cot` for
a point, the tip for a flat - before `r_plane_clear` reads it
(`r_plane_open` in `crates/app/src/operation/drill_top.rs`, reading
`drilled_floor` in `bore_ahead.rs`). The credited read goes to the R
plane law **alone**: the entry, flute and holder laws keep the grid's
read.

**Why.** The prior grid pads the read disc by half a cell diagonal
(`PriorRead::surface`). A pad-ring cell whose centre falls outside the
previous hole but inside the tool disc reads the uncut stock top (Z 30
in the fixture), so the law refused the dive "R plane Z 12.000 is below
the stock top Z 30.000 over the hole" even though the whole disc lay
inside the open hole. The refusal also moved with the peck grid phase
(`deep`), which a cell-aligned reading cannot avoid. A drill that
reached the R plane Z at the centre with an open radius at least the
body radius cut the whole disc above that Z: the refused read was a
cell the tool's own earlier pass had already cut. The carrying
condition reads the hole's radius less the offset of the cycle's
centre from the hole's axis, inside the window where the two discs
overlap (`drilled_floor`): a centre 0.01 mm away is not the hole's
credit (#9850's third point), and a wider hole slightly off-centre
still carries the tool.

**The four points of #9850's review, as decided (unattended, per
Autonomous always):**

1. *The rows show the post.* `a_dive_into_a_hole_open_to_the_tool_width_posts`
   now asserts per row: no `Warning::RapidInStock`, the post gate
   (`posting::post_setup_unwritten`) open, and no false R plane note -
   with a `println!` per row, so a run records each row's state. The
   run on `main` at the recorded baseline sha is the record of which
   rows were red before the fix (in the PR body).
2. *No `unwrap()` in `r_plane_open`.* The function reads with a `match`
   and explicit guards; a missing prior is `None`, never a panic.
3. *The limits of the credit stay refused* (`the_limits_of_the_credit_stay_refused`):
   a hole narrower than the tool (5.9 mm under a 6 mm drill), a first
   hole that stops over the R plane (floor Z 15 against R plane Z 12),
   a pointed drill whose full width does not reach it (floor Z 11: at
   Z 12 the hole is 1.66 mm wide against the 6 mm disc), a centre
   0.01 mm away (not the same hole; the disc overhangs), and a pattern
   folder with one copy without a first hole (the second place stands
   in virgin stock). The refusal mechanism: where a hole of the program
   ahead stands under the tool disc (`hole_ahead`, the two discs
   overlap) but does not carry it, the row is refused **by the R plane
   law itself** - `r_plane_open` returns the error (a `GenError` whose
   text starts `R plane Z ...`), and no read reaches `r_plane_clear`.
   In a pattern folder, every place must show its own carrying hole
   (#9212): a place list with no hole in the window, or none readable,
   refuses the row too. Where no hole stands anywhere in the program
   ahead, nothing is invented and the grid's read stands; a drill far
   from the disc says nothing about it.

   The first design of #9850 returned `None` (no read credited) for a
   present-but-not-carrying hole. A probe run on the limits fixture
   proved that this did not refuse: `r_plane_open` returned `None` on
   both reach attempts of every limit row, yet all five rows posted.
   The laundering path is `r_plane_clear`'s part branch: with `None` as
   the read, it takes the hole's own mouth (entry Z 12) as the material
   top, and at the rim the stock facets do not reach the read disc (the
   rim chord sags below the 0.05 mm sliver the disc overlaps, so the
   stock side reads `None` or below the mouth) - the branch returned
   `Ok` at the mouth. A refusal that is a missing read cannot survive
   that branch; the refusal is now the law's own error, returned before
   any read is built. The baseline run on `main` at `49f7cc4c57` showed
   all five rows **posting** there as well: at the rim the read disc
   lies mostly in air outside the round stock, so the grid's read there
   is at or below the R plane and the row passes - the air hides the
   uncut ring the wider tool would cross. The credit is **the round
   stock's**: it fires only when the stock is a `StockShape::Cylinder`
   (`round_stock`, read in `job.rs`); a box or model stock keeps the
   grid's read, because the grid is the only sound floor for a shape it
   does not model.
4. *The note about the R plane tells the true floor.* The credited read
   is the floor, so `r_plane_clear` returns the floor and the #5613
   note fires only when the R plane truly sits on it
   (`the_r_plane_note_tells_the_true_floor`: a flat-bottom first hole
   to Z 10 under an R plane of Z 10 posts with the note naming Z 10.000).
   The first design credited `min(pb, r_z)`, which made the note fire
   on every credited row and name the R plane as the top - a false
   alarm; the floor corrects it.

**Considered and dropped.**

- *The 0.10 mm `BORE_MARGIN` of the open-bore credit (#7454).* Dropped:
  the rapid crosses the whole disc, so the hole must cover it. A drill
  of the same diameter covers exactly (a 6 mm hole under a 6 mm tool
  gives open radius 3.0 = the body radius); `Z_SLACK` (1e-6) carries
  the equality. A margin would pass a hole slightly narrower than the
  rapid it feeds.
- *Keeping a prior read at or below `r_z + TOL` uncredited.* Dropped
  on the second correction of #9850: the first design passed such a
  read through, and on the rim fixture the grid's read at the five
  limit rows is at or below the R plane (the air outside the round
  stock hides the uncut ring), so the limits test posted all five rows
  instead of refusing them. The round stock now always runs the credit
  check: a carrying hole lowers the read to its proved floor, a
  present-but-not-carrying hole refuses the row, and no hole keeps the
  grid's read - which is the pass-through for every row the credit does
  not name.
- *The credited read reaching the entry, flute and holder laws too.*
  Dropped (#9850): those laws read the material that stands, and the
  grid's read is their sound floor; the credit is the R plane law's,
  where the hole's floor is the truth. Loosening the flute law on a
  credited read would let a dive deeper than its flute post.
- *The credit on a lathe's prior.* Dropped (#1631): a revolved read is
  the meridian, this credit is the mill's XY. Where the grid could not
  be read at the disc (`None`), the credit still stands on the hole's
  own proved floor - the floor comes from the drills' moves, not from
  the grid - and with no hole nothing is invented.
- *A change to the band law (#842).* Not needed: the holder band face
  stands `bottom_z + flute + shank` above the tip (at least Z 72 in
  the fixture against the stock top Z 30), so the band law never fires
  there. A wider holder over a narrower hole is a genuine refusal, and
  the credit must not paper over it.
- *Part-source operations.* Out of scope, not fixed: `r_plane_clear`
  lowers only the stock side by the prior, never a part facet that
  stands above the R plane. This issue's fixture is stock-source (#7436:
  a stock source comes as stock with no part). A part-side gap would
  need its own issue with its own repro.

**Cost to change later.** The credit is one private function in
`drill_top.rs` plus `drilled_floor` in `bore_ahead.rs`; removing either
restores the refusal. The `round_stock` flag rides `GenJob` from
`job.rs`; dropping it widens the credit to every stock shape, which
the grid cannot prove sound.

## #9850 gate re-run - the refusal fires only where the rapid crosses material

**Fixed (2026-12-29), found by the quick gate of the first design.** The
first design's refusal fired for every present-but-not-carrying hole, at
every R plane. Its quick gate was red on one test:
`f0_thread_entry::a_tap_after_a_shallow_drill_in_a_lying_bar_is_refused`
(`crates/app/tests/thread_entry.rs`) - an M8 tap (disc radius 4) over a
shallow tap-drill hole (radius 3.4) in a lying D40 bar, R plane Z 20 =
the bar top. The credit's refusal replaced the tap's own pilot law
("not drilled yet ... above the tap's lowest point",
`crates/app/src/operation/tap_entry.rs`), and its message named Z 20.000
- the value the test's #8212 guard keeps out of the refusal. Both are
refusals, but the pinned diagnostic changed: the tap law owns the pilot
sufficiency of a tap, and at R = the material top the rapid stops on the
surface - it crosses no stock.

**The fix.** `r_plane_open` takes `crosses: bool`, proved at the call
site (`drill_reach.rs`): the raw material top over the tool disc -
`top_over(part, stock, ..., None)`, the facets as they stand, before the
prior - disproves the crossing when it stands at or below the R plane
(`r_z >= t - TOL`, the same tolerance `r_plane_clear` passes at), for
then the rapid stops on the surface and the cycle's own laws judge the
hole. Where the top cannot be read - the rim, air around the disc, the
stock facets do not reach the read disc - the refusal stands: the safe
side of the Prime Directive, and the grid's read there is exactly the
read that cannot be trusted. Both refusals (the hole that does not
carry, the folder place without a hole) take the gate; the credit itself
is unchanged.

**Why the gate is the raw top and not the grid's read.** The grid read
(`prior`) cannot prove the absence of a crossing: at the rim it reads air
at or below the R plane while the uncut ring stands at Z 30 (the
laundering path of point 3 above), and the five limit rows refuse with
the grid read at or below the R plane. The facet read proves the top
only where the facets reach the disc - an interior hole - which is
exactly where the tap fixture stands and the rim rows do not. The gate
is pinned from both sides by existing tests: the fixture (interior, R =
top: the refusal must step aside) and the five limit rows (rim: the
refusal must stand); dropping or inverting the gate turns one of them
red.

**Considered and dropped.**

- *Excluding the tap cycle kinds from the credit.* Dropped: a tap with
  the R plane under the stock top has a real rapid crossing (its disc
  rim sweeps the uncut annulus), and dropping the credit for taps would
  refuse it with the grid's padded read - the false refusal #9337 fixes.
- *Gating the refusal on the grid's read (`r_z >= prior`).* Dropped: the
  limit rows sit at the rim, where the grid read is at or below the R
  plane (point 3) - that gate would let all five rows post.
- *Moving the tap pilot law ahead of the R plane law.* Dropped: the tap
  law reads the stock the program ahead leaves with its own read, and
  the law order is the generation order; the crossing proof keeps the R
  plane law out of the tap's business exactly where it is wrong.
- *A new pinning test for the gate.* Not needed: the fixture and the
  limit rows pin both sides of it, and both mutations (gate removed,
  gate inverted) turn one of them red.

**Cost to change later.** `crosses` is one parameter of `r_plane_open`
and three lines at the call site; dropping the parameter restores the
unconditional refusal.