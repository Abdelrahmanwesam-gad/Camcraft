## #9280 - The holder law also reads a block that only another folder shows

**Decided:** The law of the shank and the holder on a low rapid (`operation/rapid_stack.rs`) also takes the places where the operations ahead of the other folders cut (`rest/others.rs`). Each such place that is not proved to be on the first block has a block of its own. Only the first block is known to stand. Each enabled copy of the operation is read against that block too.

- This is so for each operation: with copies, with copy 1 alone, and in no folder. The table of the issue says that a drill at copy 1 alone is correct there. That was wrong: its holder goes through the second block from Y-30 to Y-25. Such a job is refused now.
- The places come from the same list that #9270 uses for the stock inside the edge of the first block. So the two laws know the same blocks.
- Two such places can be so near that only one of them has a block. Nothing says which one, so the two are read. The first form of this change read only the first one of its list. A copy 4 of the slot then hid the block of copy 3, and the job posted. A [pre-read](https://github.com/NeoTech/Camcraft/pull/9311#issuecomment-8101406517) found it.
- An operation at its own place only meets each cut of a folder ahead where it is. So those cuts are taken from the blocks, at each enabled copy. A drill in no folder that hops in the slot of copy 3 still posts.
- Each operation ahead that is in the program with a path shows its blocks. That is more than the operations that get credit for a cut: a T-slot cutter gets none (`rest/credit.rs`), and an operation in a folder with copy 1 off reads as one that cuts nothing for an operation in no folder (#9101). Their blocks stand all the same. What they cut still counts as standing. This holds for the law of #9270 too, and its part of the stamp has those places.
- The places are in the stamp of an operation that this law can read, when a different folder has a place that the operation has not. A copy of the other folder that goes on or off then makes the operation out of date. An operation behind such a folder reads Stale one time.
- In a turned setup, or for a tilted tool, a copy can stand higher along the tool than the first block. The stamp now asks if the tool rides under the highest of these blocks. It asked that of the first block only: a copy of the slot that was switched on left the old path fresh, and it posted. A [pre-read](https://github.com/NeoTech/Camcraft/pull/9311#issuecomment-8102498279) found it.
- When the program ahead cannot be read, or when it has more than 1024 such places, each low rapid with a shank or a holder that is wider than the cutter is refused.

**Why:** the Prime Directive. The drill went at rapid into a second block, 18 mm under its top, and the program posted.

**Considered and dropped:**

- To read only operations that have copies of their own, as the issue asked. A drill in no folder at the same place posted the same crash.
- To count the cuts of another folder in its own block also for an operation with copies. The law reads one grid for all copies, and counts only what is cut at each copy in the same way. The rest counts as standing, so a clear hop there can be refused. That is the known limit of #9212, on the safe side.
- To read the other places in the order of the copies, the near one first. An own copy further away then still hides the block.

**Limits:**

- A block that only an operation later in the program shows is not known.
- What an earlier setup cut in the second block counts as standing.
- Where two such places are too near for two blocks, a clear hop can be refused.
- For a stock of unknown shape each such place has a block of its own, so a clear hop can be refused.
- The cutter itself, and a feed, are not read in such a block (#3013). A vertical rapid is #9281.

**Cost to change later:** one module and one part of the stamp. No stored field and no file format changes.
