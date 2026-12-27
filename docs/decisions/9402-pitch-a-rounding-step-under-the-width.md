## #9402 - A pitch that is the width of the block, rounded, is two blocks

**Decided:** A shift of a pattern folder that is short of the width of the block by 0.0127 mm or less counts as that width. The place then has a block of its own. One number (`rest::PITCH_STEP`) is in each reader that takes a short shift as the proof of one block:

- `in_one_block` in `rest/plate.rs`: the stock that a copy inside the edge sees, and the places of a later folder;
- `share_a_point` in `operation/rapid_stack.rs`: the law of the shank and the holder, and the rapids of the whole tool at each copy.

0.0127 mm is half a thousandth of an inch. It is the most that a width loses when it is typed in inches with three decimals. So 1.5748 in and 1.574803 in for 40 mm are two blocks, and 39.9 mm is one plate as before.

The proof after a cut in an earlier setup (`Solid::meets_itself`) does not change. It asks for a patch that is some millimetres wide in the two parts, so a shift near the width was never one part there.

**Stamp:** a path gets one word more (`write_ahead`) where the new number can change its verdict. That is where two of its places are nearer to each other than the block is wide, by no more than 1.75 steps. In the frame of a tilted tool a step can be the square root of 3 times as long in the frame of the setup. Only a box of the setup's own has that proof. On a round stock, a stock from a model or a carried stock, each operation that a pattern folder concerns reads Stale one time.

**Why:** the Prime Directive. The drill went at rapid 18 mm under the top of the second block, and the program posted.

**Considered and dropped:**

- 0.01 mm, the example of the issue. A width in inches with three decimals can lose more than that.
- A warning and not a refusal. The rapid is in solid stock if two blocks stand there.
- A salt for each operation in a folder. It makes programs out of date whose verdict cannot change.

**Limits:**

- One plate with copies that are 0.0127 mm or less nearer than the plate is wide is read as two blocks. A low rapid past its edge is then held. This is on the safe side. The way round is a pitch that is not the width of the plate.
- A pitch that is short by more than that is one plate, also when the user means two blocks. The program cannot know it.

**Cost to change later:** one number and one word of the stamp. No stored field and no file format changes.
