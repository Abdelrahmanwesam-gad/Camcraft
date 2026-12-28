## #9421 - The second read of the rapid law reads the true round of a bar that lies

**What was decided.** The second read of a sideways rapid (`uncut_in_capsule`,
#9318) runs one more time where the stock is a declared round that lies on its side
or leans. In that run the stock is the bar itself (`Ground::Bar`), with its exact
height over each point.

- The first run, with the outline and the one top of the stock, does not change. The
  new run stands beside it, so no rapid that was held before is clear now.
- A square of the read is dropped where the bar has no metal in it, or where the
  tool is over all metal in it. `RoundBar::top_near` gives that bound, also on a
  bar that leans, and `RoundBar::shadow` gives the box around the bar. A test
  compares the two with the exact height.
- The run has the tolerance of the march of #9335 (`z_tol`), so the two reads agree
  about a rapid that touches the bar.
- The slack of #9318 (a cut counts as one gouge tolerance wider) and its limit of
  squares are the same.
- The word of the salt in `stamp_9335` is a new one. The operations that can hold
  such a rapid are the same as in #9335, so they read Stale one time and no other
  operation does.

**Why.** The march finds a core only where one of its samples is in it. The second
read finds the thinner ones, but it knew only the mesh: its outline, and its highest
point. With a side of the mesh on top, a bar of 100 mm is 0.24 mm higher than that
and one of 300 mm is 0.72 mm higher. A rapid between the two heights was not read a
second time at all.

**Measured** (Linux, debug; the tests are in the branch).

- Law tests in `crates/sim`: without the repair, 279 of 480 rapids through a core
  over the mesh had no finding, and 104 of 120 through a web beside the outline.
  With it, none is missed, and the rapids 0.001 mm over the bar and 0.02 mm beside it
  stay clean.
- Whole jobs (a Circular with ring links, bars of 100 mm and 300 mm): 42 of the 72
  jobs have a link through metal. Without the repair the finding for that link is
  missing in 12 of them. With it, none is missing.
- No job of the 72 posted with a link through metal, also without the repair: in
  each of the 12, a different rapid of the same path was held. Thus the priority
  stays P2. The law tests show that the read itself was blind, so a path without
  such a second rapid would have no finding.

**Considered and dropped.**

- The true top in place of the mesh's top, with the outline: the outline has one
  height, so a hop beside the top line and over the round is held.
- More samples in the march: the reason is in the decision of #9318.
- A new stamp module: it would repeat the condition of `stamp_9335`.

**Limits.** A rapid down has no second read, on a bar as on each other stock. The
sliver of an *upright* round is still read by the march only (#9318, #9289).

**Cost to change later.** Small: one enum in `rapids_capsule`, two functions on
`RoundBar` and one word.
