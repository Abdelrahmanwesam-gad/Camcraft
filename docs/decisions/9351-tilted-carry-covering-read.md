## #9351 - The laws read a covering body after a tilted turn

**Decided.** After a turn off the quarter turns, the stock has two reads. The
exact read is the one of #5435: each column is read at its centre line. The
covering read is never lower than the stock, never higher at its floor, and never
narrower, in the full area of each cell. The laws read the covering one. What
shows, measures or holds the part keeps the exact one.

**Why.** After such a turn a face slants, and an edge can stand between two centre
lines. The exact read was up to 0.85 of a cell under the edge in the rows of the
issue. A first rapid 0.05 mm inside the stock then posted with no finding.

**Details.**

- Each column takes the highest top and the lowest floor of its five by five
  block, and a margin. The margin is `cell * sqrt(1.5)`, or
  `cell * (1 + 1/sqrt 2) * tan(tilt)` where that is less and the body did not lean
  before the turn. The proof is in the module text of `stock_sim/carry_cover.rs`.
- A turn about the tool axis raises nothing. A quarter turn is not changed at all.
- The bodies that a carry keeps from before the turns still clip the result. So a
  part that is turned back is as tight as it was.
- The covering read is for: the stock of the job (`carried_stock`), the standing
  stock (`standing_top`, `standing_way`), and the grid of the operations before
  (`rest`), with its copies (`rest/highest`).
- The exact read stays for: the simulation and its display, the hold check, the
  rest mask, and the setup probe. The probe states the height of a face as a work
  offset, so a raised top makes that number wrong. The proof that two copies
  stand on one part (`rest/one_part`) is exact too: a wider body could meet
  itself where the part does not.
- A path whose stock came through such a turn reads Stale one time
  (`stamp_9351`). Other paths keep their stamps.

**Considered and dropped.**

- The uncut block after such a turn. It is safe, but it refuses each start over
  stock that is really cut down.
- A margin only, with no wider block. It misses a cell at the edge of the stock
  whose centre line meets no material.
- The covering read for all. It moves the display and the volumes, and it gives
  the probe a wrong height.
- A finer grid. It makes the error smaller, and not zero.

**Limits.** A web that is thinner than 1.42 cells can fall between the centre
lines, as it can before the turn. A start that is less than about one cell over a
tilted stock can now be held when it is clear. The finding names the height.

**Cost to change.** Small: the bound is in one module, and each reader names its
read at one call.
