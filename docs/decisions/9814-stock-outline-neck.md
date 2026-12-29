## #9814 - A Trace or an Engrave of the outline of the stock is judged against the standing stock

**Decided:** The centre of the tool rides on the outline of the stock, and the cutter goes into the block as in a slot. The laws (c), (c4) and (c5) now read such an operation (`Mode::Engrave`). They did not read it before, and no other law did.

- A new mode, `Mode::Mark`, keeps the old behaviour. `generate.rs` gives it to a Trace or an Engrave of a finished part or of a drawn sketch. The mark law (`mark_law.rs`) judges the whole tool there, and its answers do not change.
- `Mode::Engrave` is the strict one. A caller that does not know the new mode gets the stricter answer.
- In `Mode::Engrave`, law (c) reads all material outside the region as stock and not as the part. The region is only the line that the tool follows. Without this, a clear mark beside a wall of a cast stock was refused: a finding on the part is not read again against the solids. The parts that stand in the stock keep the mark law.

**Why:** The Prime Directive. A Trace 22 mm deep on 8 mm of flute posted with 14 mm of the neck in the block.

**What is out of date:** A Trace or an Engrave of the stock, or of a pick on the stock, whose shank or holder can go under the top of that stock (`stamp_9814.rs`, the heights of #9000). It is made again one time. No other stamp moves. An operation with a clear path is made again too, because the stamp does not know the path.

**Considered and dropped:**

- A flag in `VerifyContext` beside the mode. The mode is already the place that says which laws a path answers to, and a flag that a caller forgets is silent.
- To judge each Trace and each Engrave, also on a part or a sketch. It mixes this change with #9148, where a clear mark is refused.
- To run the mark law against the outline of the stock. Its budget is never more than the cutter radius, so it would refuse each deeper cut round the block that posts today and is clear.

**Limits:** The laws read a stock mesh again only if it is one closed shell. In a stock of more than one shell, a finding stays, on the safe side, as for the other milling operations. A Trace or an Engrave of a part with raw stock over it is still not read against that stock: that is #9822.

**Cost to change later:** one enum value, one line in `generate.rs` and one word in the stamp. No stored field and no file format changes.
