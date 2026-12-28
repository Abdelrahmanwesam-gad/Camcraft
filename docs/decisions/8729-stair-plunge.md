## #8729 - A stair of level and straight feeds is one steep run

**Decided:** A level feed (no descent) keeps the steep run of `PlungeChain` when the sum of the run stays steeper than `RAMP_LIMIT_DEG` and is not straight. A level feed that makes the sum shallower ends the run, as a ramp does. A straight step with no lateral travel still belongs to the plunge law.

**Why:** 1400 feeds by turns, Z -0.009 then X +0.012, go 6.3 mm down at about 37 degrees into solid stock. Each level tread ended the run, so the check named nothing. The slanted steps of #8576 were already named.

**Dropped:** to start the sum again at each step with no lateral travel. A stair of sloped and straight steps can hide the feed that way (#8576).

**Not covered:** `camcraft-sim check` (`crates/simview/src/check/entry_feed.rs`) still reads each move alone (`PlungeChain::steep_feed`). A stair is silent there. The verify path is the one that names it.

**Cost / Change later:** the tread test is a few comparisons in `PlungeChain::step`. No new field.
