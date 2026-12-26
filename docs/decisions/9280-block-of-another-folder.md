## #9280 - The holder law also reads a block that only another folder shows

**Decided:** The law of the shank and the holder on a low rapid (`operation/rapid_stack.rs`) also takes the places where the operations ahead of the other folders cut. A place that is not proved to be on a block before it has a block of its own, as an own copy has since #9212 and #9271. Each enabled copy of the operation is read against that block too.

- The places come from the same list that #9270 uses for the stock inside the edge of the first block (`rest::copies::cut_ahead`). So the two laws know the same blocks.
- Only an operation ahead that cut something counts, and only its enabled copies.
- The places are in the stamp of an operation that this law can read, when a different folder has a place that the operation has not. A copy of the other folder that goes on or off then makes the operation out of date, also when that folder cuts all the copies of the operation in the same way. An operation without such a place keeps its stamp.
- When the program ahead cannot be read, or when it has more than 256 such places, each low rapid with a shank or a holder that is wider than the cutter is refused. That is the rule that #9212 has for more than 256 copies.

**Why:** the Prime Directive. The drill went at rapid into a second block, 18 mm under its top, and the program posted.

**Considered and dropped:** to count the cuts that the other folder makes in its own block. The law counts only what is cut at each copy in the same way. The rest counts as standing, so a clear hop there can be refused. That is the known limit of #9212, on the safe side.

**Limits:**

- An operation that is cut at its own place only, in no folder or with copy 1 alone, is not read against the block of another folder.
- A block that only an operation later in the program shows is not known.
- The cutter itself, and a feed, are not read at a copy (#3013). A vertical rapid is #9281.

**Cost to change later:** one function and one part of the stamp. No stored field and no file format changes.
