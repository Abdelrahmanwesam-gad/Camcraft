## #9293 - The first wall beside a column tells open bodies that overlap from a bore

**Decided.** In a declared stock that is not closed, two more readings tell where a
column is material (`stock_sim::declared_walls`). A column that one of them finds is
solid through the whole height of the declared stock, as in #9286.

- **The first wall.** From a column in air, the first wall that a level line meets
  goes into the material. This is so in a bore too. Where the first wall on one of
  the four sides goes out, the column is in material. This is read only where each
  of the four sides has a wall.
- **The number of the walls.** Some bodies have each facet in both directions
  (`stock_sim::declared_sheets`). Their walls face no side, so their directions tell
  nothing. An odd number of them on one side is material.

The reading of #9286 stays. The two new ones only add material.

**Why.** Where two open bodies overlap and one is inside out, their walls cancel as
those of a bore do. The number of the walls is the same in the two cases, but their
order is not. A holder went into the declared material with no finding, and the
program posted. A two-sided open body had the same result.

**Walls on all four sides.** Beside a body that is inside out, the first wall goes out
too. Without this condition, all the air in line with such a body reads as material.

**A whole model that is inside out keeps its bores.** The sign of its volume tells it,
and the first wall is then read the other way. The volume is read from the middle of
the block, where a missing top or bottom changes it least.

**Known limits.**

- **Unsafe side.** A body that is inside out and lies wholly in another body, with
  the two open at their tops and bottoms, reads as air. Its walls are those of a
  bore, in the same order. No reading of the walls can divide the two.
- **Unsafe side.** Where the walls cancel and a column also has no wall at all on one
  of its sides, the first wall is not read.
- **Unsafe side.** A two-sided body that shares an edge with facets that have no copy
  is not read as two-sided.
- A true bore of a two-sided body that is open can read as solid. It is the safe side.

**Dropped.**

- To make each column solid that has walls on all of its sides and no surface. It also
  fills the true through bores of a model with one bad facet.
- To refuse such a model when the stock is set. #9286 dropped it for the same reasons.

**Cost to change later.** Low: two small modules with one caller.
