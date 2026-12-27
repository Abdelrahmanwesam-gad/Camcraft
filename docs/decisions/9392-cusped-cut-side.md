## #9392 - The box over a carried stock holds the cusps of a side

**What was decided.** #9365 moves each side of the box over a carried stock out to
the face that an earlier setup cut. It read each grid line at its centre. The top of
a cusp, a ridge or a slope can stand between two lines, so the box still ended up to
0.2 mm in the metal behind a 12 mm ball. Now `Body::side_reach`
(`camcraft_sim::stock_sim`) finds the side.

- It reads the exact record of the cuts at three places in each cell. The places do
  not repeat with the grid.
- Where two places beside each other do not agree, it reads closer between them. It
  stops when no metal between two reads can stand more than 0.005 mm past the side.
- A place where the metal ends inside the last column is read on for one cell. The
  first form stopped at the column. Three slopes there gave the same number, read as a
  level face, and a ridge between them stood up to 0.16 mm past the side.
- There is one more read between two walls of the cuts that stand closer together than
  the reads of a cell. A rib with upright walls on a level floor can stand there. The
  places of the walls come from the reach of each cut (`Cut::reach`).
- There is also one read on each side of each wall, 0.001 mm beside it. The bound for
  the metal between two reads (half of their distance times the steepest flank) is for
  metal with a flank on its two sides. A tooth with one upright wall has a flank that
  rises over the full distance. Without these reads the side was up to 0.4 mm in such a
  tooth. A wall that more than one level cut is read one time. No read is on a wall: the
  bound is not right beside it. The inner side of an arc (a contour round a boss) and the
  two ends of an arc or a slanted move count as walls too.
- Three reads that agree make a level face only where no cut that can leave a flank comes
  near. Two valleys of a cone can have the same height at the three places, with a ridge
  between them up to 0.44 mm higher. A flat tool on one level leaves no flank, and a
  straight level move leaves one only at its two ends.
- A tool with a corner radius can leave a flank, but it also cuts level faces. Where the
  level parts of its passes cover the blank over the full length of the rays, nothing
  stands past them. So such a face keeps its exact place. Without this rule it was read
  very closely: 31 seconds in place of 0.3 for a body of 24 mm in a debug build.
- Metal can stand further out behind a pocket or a slot. A read that started inside found
  the air of the pocket and stopped, so a wall 1.15 mm thick was missed. Where a cut is
  not open to the side, a read looks from the blank inward, in steps of half a cell and
  between each two walls of the cuts.
- A level face keeps its exact place, so a rapid 0.05 mm clear of it still posts.
- A side can move out by more than half a cell. A steep ridge between two lines can
  stand there. No side moves past the uncut stock.
- The rays of these reads run along the grooves that they come near to. An exact ray
  there cuts itself into very small pieces, spends its budget and is slow (16 to 68
  seconds for one body in a debug build). So `Cut::keep` takes the shortest piece as a
  value, and a read coarser than the exact one ends early beside a convex solid: the
  distance to it is convex along the ray, so three values bound it from below. What is
  not proven to be cut stays metal. The exact reads (`RAY_EPS`) do not change. The same
  bodies now take 17 and 71 milliseconds.
- Without a record of the cuts, the side moves by half a cell, as before.

**What was dropped.**

- The half cell on each side. It refuses a clear rapid, and it does not hold each
  ridge: the metal can stand further out.
- The half cell only where the lines beside each other differ. Cusps with a pitch of
  one or two cells give the same height on each line.
- A change of `Body::holding_bounds`. The size of a stock "From previous" and the
  setup sheet read it also, and this issue is about the rapid law.

**What it costs.**

- Each stored path in a setup with such a chain reads out of date one time. The salt
  is a second one beside that of #9365, because a path from between the two repairs
  has the first one.
- About four reads for each cell of a side, and more near the tops of cusps. In a debug
  build, a body of 24 mm took 0.02 to 0.2 seconds with ball grooves and up to 2 seconds
  with cone grooves. A limit of 20,000 reads for each side applies. After it, the places that are
  still open count as metal.

**What it does not cover.**

- A hop that is clear of the cusps by less than a cell can still be refused. The grid of
  the body can keep a column past the tops (0.2 mm in one row of the tests), and no side
  moves in from its columns (#9365). That is a safe refusal, and it was there before.
- A flank steeper than 4 mm on 1 mm (76 degrees). A rib with upright walls is held
  where its walls are edges of cuts along an axis. A rib or a tooth thinner than a third
  of a cell is not held where a turn by another angle leans the walls, or where slanted
  or round cuts cross and leave it between them.
- A side that a tool with a corner radius cuts level in slanted or round passes only. It
  is held, but it is read closely: slow, and up to 0.02 mm too far out on a long side.
- A piece of metal shorter than a film (0.02 mm) along the ray, as in each other read of
  a body. Where the rays cross a sharp ridge, the side is short by 0.01 mm times the
  slope at the most.
- Cusps with a pitch under a quarter of a cell.
- A body without a record of its cuts: a ridge between two lines can stand past the
  half cell there.
- The top of a face that a turn leans (#9351).
- `Body::holding_bounds` itself. It is short at cusps in the same way. What its other
  callers do with that size was not looked at here.

**To change it later.** `rest::across::round_rim::cut_side::held` is the one caller.
