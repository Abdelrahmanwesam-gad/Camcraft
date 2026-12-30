## #9934 - A fixture that rides the part: the posted turn of an A table is read, or refused by name

**What was decided.** On a machine with an A table under a B head, the posted
turn of the table is read by the joints that the post writes, for a fixture that
rides the part. #9880 (`pole_swing`, #9954) does this reading on `main`. This
change pins it for the turn of the issue. It adds the refusal that was missing:
when a move needs that reading and the machine file does not permit it, the job
is refused by name.

**Why.** The fixture laws turn the letters A and B of the axis between two
moves, and those letters have B outside. This machine has A outside. A turn from
A120 to A-120 goes through A0, and the letters of its two ends are A60 B180 and
A-60 B180. A jaw at A30 to A90 was read as clear, with no message. After #9880 it
was still read as clear when the machine file states no axis for the A or the B,
or a line that is far from X or Y, with `rollover: false`.

**When the job is refused.** Only for a fixture that rides the part, on an A
table under a B head, and only when a move needs the reading by the joints:

- The solver has the pair, a move turns on a way of its own, and the line of the
  table or the head is not exactly along X or Y. The solver takes a line up to
  about 2.6 degrees off, and the reading turns about the exact one. The steel
  that stands still has this refusal already.
- The solver has no pair (a line further off, or no axis stated), and a move
  turns while the two letters are in use. The post then writes the letters as
  they come, and on this chain they are a different pose.

A turn of the table alone, a turn of the head alone and a held tilt need no such
reading. They get no new refusal. An earlier form of this change refused them
too, when the solver had no pair.

**The second reading was dropped.** The first form of this change
(`verify::posted_turns` in sim) was made before #9880 was merged. It read the
same turn a second time. With the two on one tree:

- each row of the issue has the same verdict with it and without it, and 3,000
  random jaws on the posted turn are all found without it;
- it held right jobs. It took the joints of the solver for each post. The Haas
  and the Tormach post write A alone and count on through 180, so a jaw at A30 to
  A90 is not on their way from A120 to A-120. Two tests of `main` went red.

**The reading by the letters stays.** The letters swing the tool over a place
where this machine never goes, and a jaw there is held without cause. For the
turn from A120 to A-120 the place depends on the sign of the zero in the X of the
two axes: +X while A is positive for `+0` then `-0`, the other side for `-0` then
`+0`, and A180 for equal signs. A test pins the three. To take the reading away
would remove a hold of a safety law, so it is not done here.

**Considered and dropped.**

- To close the issue with the tests alone. A machine file with no axis would
  still give a clear verdict for a jaw that is struck.
- To refuse each job with a riding fixture on such a machine. A job that turns
  one rotary is right, and it posts on `main`.
- The same refusal for a B table under an A head. Its letters have the order of
  its joints.

**Limits that stay.**

- A turn of one rotary about a line that is not X or Y is not refused here. The
  index swing law refuses a table line that leans.
- With `rollover` not stated and no pair, #9929 refuses each job that leans. This
  did not change.
- The warnings at generation read the letters only. The post gate decides.
- A machine with an A table that carries a B table is not read here.

**Cost to change later.** Low: `posted_turn_read` in `fixture_table_head` (app),
and one call in `fixture_pole_b`.
