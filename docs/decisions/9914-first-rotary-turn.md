## #9914 - The first turn of a rotary operation is read at the post

**Decided.** The post gate reads the first rapid of each of the five rotary
kinds, on the machine and the post that are mounted now. Where the tool goes
through the part or the stock on that rapid, the post is held. The finding
has the kind `rotary_turn`, as the finding of #9876.

- The start is the one that the post writes: the target X/Y, Z at the
  clearance or at the target Z where that is higher, and A0 B0. Each section
  starts at A0 B0, because the Fanuc and Doosan DNM posts write the rotaries
  to zero before a section that follows a tilted one.
- The turn goes in the joint angles that the post writes (`JointTrack`), not
  in the letters of the pose. The clause reads each nest of A and B, also the
  one with B outside A.
- Two ways are read: all axes in proportion, and each axis at its own rapid
  rate. Where the machine does not state a rate, the two ends are read: Z
  before the rotaries, and the rotaries before Z. One way that strikes holds
  the post.
- The finding names a clearance height that is clear. If there is none, it
  names a first pose that is clear and that the rotaries can hold. If there is
  none, it says to cut that side in a second setup. The search reads each
  answer with the same law. The angles are written as in the program.
- A script that declares `rotariesBeforeTraverse` (Haas, Tormach) is not read:
  it turns at the safe Z. Each other shipped post without the joint solver
  turns A alone first, or refuses a tilted move. A user's own script that
  declares nothing is read the strict way.

**Why at the post.** Generate does not know the post, nor a machine that is
mounted later. No stamp moves and no saved job gets stale.

**Considered and dropped.**

- A start pose of A0 B0 in `rotary_hits`: it starts at the first point of the
  path, and the post does not go there with the tool upright.
- A turn at the clearance height, written by the post: the holder then stands
  in the bar (row of 2026-12-29 on #9727). It also changes posted text.
- A copy of `ways` of the open PR #9905: it moves the letters of the pose. The
  fractions of each way are in their own function here (`verify::turn_ways`),
  so that the two laws can share it when both are on `main`.

**Limits.**

- Where the first rapid is at the clearance height or higher, the post writes
  no X/Y move before it. X and Y then go together with the turn, from a place
  that the job does not know. The turn is read at the target X/Y.
- Fixtures are not read on this turn, only the part and the stock.
- On a table that turns, the tip is read on the programmed line, as in the
  other rotary laws.
- The other 5-axis kinds are not read here.

**Cost to change later.** Small: one file in `sim`
(`verify/rotary_first.rs`) and one in `app` (`operation/rotary_first_law.rs`).
