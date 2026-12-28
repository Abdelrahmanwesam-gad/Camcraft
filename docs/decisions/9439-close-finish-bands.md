## #9439 - Finish passes 0.1 mm apart or less no longer cross each other's leads

**Decided.** The fence around the ring of another radial band
(`contour_whole_fence::room`) keeps a gap of 0.1 mm around the band's own
rings. When the other ring is on the air side and nearer than 0.15 mm, the
gap is now half of the distance between the two bands. The lead fitter then
shortens, moves or refuses the lead with its usual note, as it did for bands
that are farther apart.

**Why.** With two bands 0.1 mm apart or less, the gap removed the near side of
the fence and the other ring with it. The leads of a later band crossed the
ring of an earlier band at one depth, and verify held the post. The distance
decided it, not the count of passes and not the type of the lead. With the
lead `none`, the crossing move was the link from the entry to the pass start:
it reads the same lead room.

The limit is 0.15 mm and not 0.1 mm. At 0.1001 mm and 0.101 mm the ring stood
so near to the edge of the fence that a lead still crossed it.

**Dropped.**

- *Do not count a lead in cleared material in the crossing check.* The check
  is a law on the path and does not know the stock. An exception there makes a
  safety check weaker for all operations. It did not change.
- *A fence for the ring with the smaller allowance too.* That ring is on the
  wall side, where no lead goes. A trial with this fence closed the entry
  link of the rough band and gave it a second dive.

**Limits.**

- The leads of close finish passes are short, or they are refused with a
  note. In the hole of the issue the finish pass meets the wall without a
  lead, as it did on `main` at an allowance of 0.08 mm.
- Bands 0.005 mm apart or less can still be held, as before. That is less than
  the gouge tolerance of 0.01 mm. The result is a refusal, not an unsafe
  program.

**Cost to change later.** One function, `own_gap`.
