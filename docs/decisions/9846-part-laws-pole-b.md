## #9846, #9954 - The post gate reads the part on the turn that the machine makes

**What was decided.** At A 90 and A -90 each B gives the same tool axis, so a
path cannot say which B the machine holds there. The joint solver of the post
can. A new app module, `pole_swing`, gives each swing to or from such a pose
as the machine turns its joints, in the pieces of #9863 (`swing_pieces`). It
gives only the swings whose way differs from the way that the path states.

- A table that turns without end keeps the B that it held.
- A chain with A outside (an A table under a B head) goes to A 90 B 0. Where
  the travel of A has no A 90, it goes to A -90 B 180. The two hold the same
  tool, but the tool turns there on a different side of the part.
- The same chain keeps the A that it held where the tool lies along X (B 90 and
  B -90). The travel of A can also turn a lean to its other solution: A 45 B 0
  is A -135 B 180.
- The same chain turns its joints evenly from one lean to the next. The letters
  of a lean with an A and a B do not turn evenly then, so the two ways part
  between the ends (#9954).
- B 180 and B -180 are one pose. A table that turns without end takes the near
  one, so a turn across B 180 or a half turn is given too, with a pole in the
  path or without one.
- A lone A table turns about X alone (#9863).
- A machine with two rotaries whose B has a travel writes the letters as they
  come. It has no second way, and its verdicts stay as they were.

The post gate reads these swings against each part, for a feed and a rapid,
and a rapid against the raw stock too. The 'Do not touch' law and the fixture
laws (#9840) read the same swings. A finding holds the program.

**Why in the post gate and not at generation.** The machine is not in the
stamp of a toolpath: a user can change the machine, or the travel of an axis,
and no operation generates again. A verdict in the cache would then be of the
old machine. The gate reads the machine, the parts and the path as they stand.

**Why only what the stated way does not enter.** Generation reads the stated
way, with the allowances of each kind of operation (an engraved mark, a
chamfer, an undersize wall). The gate does not know them all. If the stated
way enters the part on a move, that is the finding of generation, or an
allowed cut. The gate adds a move that only the way of the machine enters.
The shank and the holder are judged apart from the edge, so an allowed cut of
the edge does not hide them. For the raw stock the stated way is not compared:
an operation ahead can have cut the stated way free, and then a strike on it is
no finding of generation.

**The kind of the finding.** `stock_sim`, the kind of a tool that enters the
stock or the part. No new kind.

**Considered and dropped.**

- A list of the kinds of turns to read (the pole, B 180, one letter), the form
  before #9954. It left out the lean with two letters. Now one comparison
  decides: a turn is read when the joints leave the stated way by more than
  0.001 degrees. On a chain with A outside that is most moves of a cut with both
  letters.
- A machine argument for `sim::verify::midpose`. The sim crate does not know
  the machine, and each law of each kind of operation would need it.
- The stated way with only its B replaced (the first form of #9840). It is
  correct for a held B and for B 0. It is wrong for A -90 B 180: the letters
  A 90 B 0 give the right tool at the end and the wrong side on the way.
- A second reading of the whole path. It reports the moves that generation
  allows, and it costs the time of a full check at each post.

**Limits that stay.**

- The warnings at generation and the link planner still read the stated way.
  The gate decides.
- If the stated way of a move enters the part inside an allowance, and the way
  of the machine enters it deeper with the same part of the tool, the gate
  says nothing of that move.
- A rapid is read against the raw stock as it was before the first operation.
  Metal that an operation ahead cut away still counts, so a correct job can
  be held. The message tells the user to move the tool away before the turn.
- Copies of a pattern after the first one are not read for this.

**Cost to change later.** Low: `pole_swing` and `operation::part_pole_b` in the
app crate, and one line in the post gate.
