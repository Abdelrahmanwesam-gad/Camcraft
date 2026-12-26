## #9330 - A first rapid on the top of a carried stock is held

**Decided.** The live first-traverse law holds a start that is at the top of the
stock that a setup takes from the one before it, or less than 0.002 mm over it.
This is the rule of #9272 for a chain of setups in which no setup has "Its own
stock". A start 0.01 mm over the top posts.

**Why.** #9272 already held a carry behind a setup with its own stock. A chain that
only carries was free, so the same "what Setup1 leaves" had two rules.

A start on the top of the block in a job with one setup still posts. There the user
sets the clearance on the block that the same setup shows. A carried stock is what
an earlier setup left, and the operation does not show it.

**Details.**

- The carried stock is read in addition to the standing stock, not in place of it.
  Setup2 can have an own block of 25 in a standing stock of 19.5, and Setup3 takes
  that block.
- Two readings. The uncut carried block comes first. No cut makes it higher, so no
  finding on it is final, and the cuts are not simulated. On a finding, the body
  that the setup is entered with is read, and only its finding counts. So a stock
  that Setup1 faced from 60 to 58 does not hold a start at 60.
- A body that cannot be read keeps its uncut block: too much stock is the safe side.
- The rest chain does not stop in a setup that only a probe runs in. The block of
  that setup stands uncut, so it is read as it is. When no operation runs in an
  earlier setup, the program starts in this one, and it is judged as a job with one
  setup.
- A block that the setup declares over the carried stock is not read as carried. A
  start on its top is judged as before.
- Only the live law changes. No stamp changes, and a path that was generated before
  is held with no new generation.

**Known limits.**

- The law reads the stock as the setup is entered. After a face in Setup2, a later
  operation of Setup2 that starts at the old top is held. The law for a start under
  that top does the same.
- After a tilted turn of the part, the carried body can be read some cells too
  large. The start is then held at that larger top, which is on the safe side.

**Considered and dropped.**

- The carried stock only when no other stock stands. It lets a start on the higher
  carried block pass (the case of 25 over 19.5).
- The uncut block alone. It is cheaper, and it refuses a clear start over a stock
  that an earlier setup faced.
- The same step for a job with one setup. That is a different rule and a choice of
  the user.

**Cost to change.** Small: one module, `operation/carried_top.rs`, one function in
`operation/standing_top.rs`, and the two reads in `operation/on_standing_top.rs`.
