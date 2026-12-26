## #9336 - The box over a carried round ends at its rim

**What was decided.** A setup that takes a cut round stock from the setup before
judges its rapids against a box over that stock. The box came from the grid
columns that have material. A column at the rim is air where its centre is
outside the circle, so for 80 and 110 mm the box ended 0.125 mm inside the round
on +X and +Y. Now, for a stock that starts as a round, a side of the box that
ends less than one cell inside the uncut block is read at the block
(`rest::across::round_rim`). The block of a round is exact on each axis: a carry
takes a round only at quarter turns, and there its mesh has corners on the axes.

**Why there.** All laws that read the carried stock get this one box: the rapid
law, the R plane law of a drill, the entries and the note of an overhang. One
correct box repairs each of them.

**What was dropped.**

- To count a rim column as material when a part of it is in the circle. That
  changes the grid of each simulation, each rest path and each stock volume.
- To hand the true circle of #9289 to the rapid law of a carried stock. It would
  hold rapids through material that the earlier setup did cut away.
- To make each side of each carried stock one cell wider. A box is exact, and a
  clear rapid beside it would be refused.

**What it costs.**

- A side of a round that the earlier setup skimmed by less than one cell is read
  as not cut. A rapid in that thin space is refused, on the safe side.
- Between the axes the box stands outside the round, as before. A clear rapid
  there is refused, as before.
- Each stored path that takes a round from an earlier setup reads out of date one
  time. No other path does.
- 'Probe work offset' reads the centre of the same box, so its point on such a
  round moves to the axis (0.06 mm at 80 mm).

**To change it later.** Remove `round_rim` and its two calls and one salt in
`rest/across.rs`.
