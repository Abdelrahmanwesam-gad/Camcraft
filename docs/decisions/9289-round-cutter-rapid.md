## #9289 - The cutter's rapid law reads the true circle of a round stock

**What was decided.** Law (d) (`RapidInStock`) reads an upright round stock at
its true circle. The mesh of a round is a polygon of 32 sides with its corners
on the circle, so metal stands outside each side: 0.24 mm at 100 mm, 0.72 mm at
300 mm. A sample of the cutter in that sliver is in stock now.

- `RoundStock` (`verify/round_stock.rs`) finds the circle from the outline
  itself: one loop, with each side at 0.99 or more of the radius of the corners.
  `VerifyContext::analytic_stock` says that the stock is a declared shape, so a
  model that really is a polygon stays as it is.
- The re-reads that clear a rapid by the solids under the tool read the mesh of
  the round made wider until it holds the circle. Without it, a low part under
  the tool cleared the same rapid again.
- A stored path on a declared cylinder with a tip height under the top reads
  Stale one time (`stamp_9289`). A path on a box keeps its stamp.

**Why.** The error is sideways only: the flat top of an upright round is exact.
So the footprint of the stock grows, and neither the radius of the tool nor a
height does. A tool in a channel that its own cuts opened, or level with the top
of the round, keeps its verdict. Because the circle is exact, a hop that is
clear by 0.05 mm at a corner of the mesh posts too.

**Considered and dropped.**

- The error in `model_excess`: that number also lowers the tool and tightens
  other laws, so it holds clear jobs (the table on #9258).
- The outline grown by the error on all sides: it holds a clear hop at each
  corner of the mesh.
- A finer mesh for each round stock: it changes the simulation, the display and
  each stored stamp, and an error remains.
- The number read from the stock of the setup: with a carried stock it can be
  the stock of a different setup. The outline is what the law reads.

**Limits.** A round that lies on its side or that leans in a 3+2 plane reads as
before. The laws for a feed and for the shank and the holder read the mesh as
before too: the holder on a rapid is #9258.

**Cost to change later.** Small: one module, one field and one salt.
