## #9934 - A fixture that rides the part is judged on the posted turn of an A table

**What was decided.** On a machine with an A table under a B head, the posted
turn of the table is now read by the joints that the post writes, for a fixture
that rides the part. Before, it was read by the letters of the tool axis only.

**Why.** The fixture laws turn the letters A and B of the axis between two
moves, and those letters have B outside. This machine has A outside. A turn
from A120 to A-120 goes through A0, and the letters of its two ends are A60
B180 and A-60 B180. A jaw at A30 to A90 was read as clear, with no message.

**How.** `verify::posted_turns` (sim) cuts such a turn into the same short
pieces as the other way round of #9929. A strike there is one of the posted
way, and not one of the other way only.

**Only where the two differ.** A move is left out when one letter stays at zero
on the two readings and the other one is the same. It is also left out when it
turns so little that the far end of the tool cannot stand more than 0.01 mm off
the sweep of the letters. That distance is the tolerance of the gate, and it is
calculated from the angles of the move. So a long 5-axis path of small steps
does not get slower by the pieces.

**The reading by the letters stays.** The new reading only adds findings. The
letters swing the tool over the side of the part, where this machine never
goes. For the turn from A120 to A-120 that is the side of +X while A is
positive, and the side of -X while it is negative. A jaw 9 to 29 mm to +X at
A30 is held by that reading, before and after this change. To take the reading
away would remove a hold of a safety law, so it is not done here.

**A machine that cannot be read is refused by name.** When a move needs the new
reading, and the line of the table or the head is not exactly along X or Y, the
job is refused, with each `rollover`. The steel that stands still has the same
refusal. A turn of one letter alone gets no new hold.

**Considered and dropped.** The same reading for a B table under an A head. Its
letters have the order of its joints. The half turns and the starts at B 180
that are still open there are in #9954, and #9880 repairs them.

**Limits that stay.**

- A feed on a piece is read wider than the tool, as #9929 says. A jaw beside the
  tool can be held with some mm of air.
- A machine with an A table that carries a B table is not read here. Its
  rotaries both turn the part.
- The laws of the part itself (gouge, contact) are not read on this turn.

**Cost to change later.** Low: `posted_turns` makes the pieces, and
`riding_turns` in `fixture_table_head` (app) reads them.
