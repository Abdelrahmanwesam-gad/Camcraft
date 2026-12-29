## #9337 - The R plane law credits a hole the program ahead opened to the tool width

**Decided (2026-12-29).** A dive whose whole tool disc lies inside a hole
that the setup's earlier program already opened is no longer refused by
the R plane law. Where every drill of the program ahead reached the R
plane Z at the cycle centre with an open radius at least the tool's body
radius, the prior grid's material top over the tool disc is lowered to
the R plane Z before `r_plane_clear` reads it (`r_plane_open` in
`crates/app/src/operation/drill_reach.rs`).

**Why.** The prior grid pads the read disc by half a cell diagonal
(`PriorRead::surface`). A pad-ring cell whose centre falls outside the
previous hole but inside the tool disc reads the uncut stock top (Z 30
in the fixture), so the law refused the dive "R plane Z 12.000 is below
the stock top Z 30.000 over the hole" even though the whole disc lay
inside the open hole. The refusal also moved with the peck grid phase
(`deep`), which a cell-aligned reading cannot avoid. A drill that
reached the R plane Z at the centre with an open radius at least the
body radius cut the whole disc above that Z: the refused read was a
cell the tool's own earlier pass had already cut. The credit follows
the open-bore credit of #7454 (the same `drilled_radius` reading, now
taken at a point instead of a `Hole` record).

**Considered and dropped.**

- *The 0.10 mm `BORE_MARGIN` of the open-bore credit (#7454).* Dropped:
  the rapid crosses the whole disc, so the hole must cover it. A drill
  of the same diameter covers exactly (a 6 mm hole under a 6 mm tool
  gives open radius 3.0 = the body radius); `Z_SLACK` (1e-6) carries
  the equality. A margin would pass a hole slightly narrower than the
  rapid it feeds.
- *Overriding every prior read, not only the refusing ones.* Dropped:
  a read at or below `r_z + TOL` already passes `r_plane_clear` - that
  is exactly the stock-side refusal height. Overriding only a read
  above it is the smallest change, and the credited value stays
  `min(pb, r_z)`, which every downstream law reads soundly (the depth
  law only over-estimates depth, the safe direction; the #5613 note
  may fire when entry equals the R plane - advisory only).
- *The credit on a lathe's prior.* Dropped (#1631): a revolved read is
  the meridian, this credit is the mill's XY; and `None` stays `None` -
  the credit must not invent a program the grid could not read.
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
`drill_reach.rs`; removing it restores the refusal. `drilled_radius`
now takes a point, shared by both credits - reverting that touches the
open-bore caller too.