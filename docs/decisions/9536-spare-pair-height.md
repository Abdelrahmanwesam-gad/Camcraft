## #9536 - a higher spare pair inside the width of the vise does not stand the seat by its height

**Decided.** A pair carries the part only where the stock stands over its own
bars. The set the part lies on (`on_top`) is the highest of the carrying
pairs, in both seat judges:

- The plain judge (`seat_check_vise.rs`) picks `on_top` with the new
  `shims::highest_where`, and its carrying predicate is
  `shims::lowest(&s.held, &[t], &plan, stock_on).is_some()` - the stock
  stands over the feet of the pair, read at the faces of the stock itself.
- The soft judge (`seat_check_soft.rs`) partitions the pairs by carrying
  only: a pair that carries nothing goes to the `spare` list, wherever it
  stands. The partition reads the pair at the faces of the soft jaws, the
  same range the soft judge reads its own seat (`shims::lowest` at `jaws`),
  so the two reads cannot disagree. Where soft jaws stand wider than the
  stock a carrying pair can read as spare there; the soft pins stand the
  soft jaws at the faces of the stock, where the two reads agree. The
  off-floor chain now also covers the spares within the width
  (`shims.iter().chain(spare.iter().filter(|t| !beyond(t, p, plan)))`), so a
  spare that is off the floor of the vise is still judged and named.

A pair that carries nothing says nothing about the seat: its height does not
enter `under`, the seat reads no "reaches ... under" finding for it, and
`Seat fixture` does not move the vise or the pair for it. Every pair still
feeds the loose and in-jaw reads, the findings, the sizes, the steps and the
hang.

**Why.** The pre-read of the issue named the cause: `shims::lowest` puts the
two feet at the ends of the range it gets - not at the place of the bars - so
a pair within the width was read as carrying the part anywhere, and the
highest spare stood the seat. The carrying test reads each pair where the
seat reads it: the feet follow the x place of the steel, and the across band
is the faces of the stock, so a pair beside the stock carries nothing. The
full opening of the vise is the wrong band there: it puts the feet of a
centred pair outside the stock, and the pin
`a_pair_wider_than_the_new_opening_is_made_to_fit` proved that reading turns
a carrying pair into a spare. A pair within the width whose bars stand under
the stock still carries, and a wrong height of it still gives the finding:
the rows of the review probe and the room rows hold unchanged.

**Dropped.** Refusing the seat when a higher spare stands within the width
(name the unresolved seat): a correct seat with a higher spare beside it is
a plain setup, the finding is false and not unknown, and the refusal would
break the Seat fixture button on it. Rewriting `shims::lowest` to find the
place of the bars itself: the band the caller gives is the band the judge
means, and the carrying test already reads the feet of the pair; a change of
`lowest` would move every caller at once. A height special case (a pair
taller than the top of the stock says nothing): the carrying test is the
direct reading, and a height comparison would still fail for a pair whose
bars stand under a taller part.

**Cost to change later.** Small: the carrying predicate is one call in each
judge. If a later reading wants a pair to carry only where the stock stands
over both bars, or a window of heights, the predicate is the one line to
change; the texts and the steps do not move.