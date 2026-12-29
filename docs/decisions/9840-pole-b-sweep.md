## #9840 - A swing to A 90 is read at the B that the post writes

**What was decided.** At A 90 and A -90 each B gives the same tool axis. A
path holds an axis and no angles, so the B that the sweep reads there comes
from rounding (or from the B that the operation stated). The post gate now
asks the joint solver of the post (`machine::tilt_chain::JointTrack`) which B
it writes at each such pose. Where that is a different B, the fixture laws
read the path a second time with the posted B. A strike on either reading
counts.

- A table that turns without end keeps the B that it held.
- A chain with A outside (an A table under a B head) goes to B 0.
- Each other machine writes the letters as they come. The path is read one
  time there, as before.

The pole is an A within 0.0005 degrees of 90, the limit of the solver.

**Why.** From the upright to A 90 with a stated B of 50, the sweep turned B
from 0 to 50 on the way. The machine holds B at 0. The holder goes 1.8 mm
into a fixture on that way, and the gate said nothing.

**Why the stated reading stays.** The order for this issue is: where the pole
leaves the way open, judge both ways, never the easier one. The second
reading only adds findings, so no verdict gets looser. The cost is that a job
can stay held for a swing at the stated B that the machine does not run. It
was held for that before this change too.

**Considered and dropped.**

- A limit for small numbers in `cl::axis_to_angles`, so that B reads 0 at the
  pole. The post uses the same function, so it changes posted programs. It is
  also wrong for a table that holds a B other than 0, and for a machine that
  writes the stated B.
- The two ways in `sim::verify::midpose`. The sim crate does not know the
  machine. A lone A table has no B, and a second way there is a false strike.

**Limits that stay.**

- The warnings at generation, the link planner and the laws of the part
  (gouge, contact) still sweep the stated B. The live post gate decides on
  the fixtures.
- After the pole, a table that turns without end can cross B 180 by the small
  step, and the sweep reads that move the long way through B 0 (#8085).
- On a chain with A outside, a move between two leans with both letters
  turns in the joints and not in the letters. The sweep lerps the letters.

**Cost to change later.** Low: one module in the app crate,
`fixture_pole_b`.
