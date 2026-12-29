## #9809 - At a copy, the part that an earlier setup cut is the proof, also behind an own stock

**Decided:** Two readings ask if a copy of a pattern folder stands on the first part: the program ahead (#9212, `rest/copies.rs`) and the rapids and the feeds at a copy (#9319, `operation/rapid_copies.rs`). The two now take the proof of the first traverse (#9377, `rest/on_the_table.rs`).

- A setup with its own stock in the same hold starts a chain without the cuts of the setups before it. The uncut shape of that stock was the proof. A bar that Setup1 had cut from 60 mm to 40 mm thus counted as one bar with a copy 45 mm beside it, and a low rapid through the second bar posted with no warning. Now the proof goes back through those cuts, to the block that was put on the table.
- Where each cut of those setups stays 0.1 mm or more over the bottom of an upright box, the bottom still has the whole size of the box, so the uncut box is the proof as before. Such a job keeps its verdict and its stamp. Without this rule a 4 mm slot in Setup1 held right jobs and made paths out of date.
- Only a cut on the list of `rest/cut_reading.rs` counts, also for a carried stock. After each other one there is no proof, and a copy counts as a block of its own.
- A place that another folder shows on the declared box was known as "on the first block". It is asked now, if a setup before the chain cut the part.
- An operation that goes from hole to hole takes off what it can reach round each hole, and not one box round all of them (`rest/reach_box.rs`). A plate with four tapped holes through it was no proof of one plate before, and a right job was held.
- The stamp of such a path has what the proof reads: the cuts of the setups before, their places, and how each one is read. A project with no such setup, and with only cuts that the columns follow, keeps each stamp.

**Why:** the Prime Directive. The job needs no turned bar and no rare tool: two flats by an end mill are enough. With the same stock carried, the program was held.

**Considered and dropped:**

- Only the list, as the title of the issue says. It does not close the job: the chain does not have the cuts at all.
- To give no copy a proof behind an own stock when the part was cut. That holds each plate with one hole and a row of copies.

**Replaces:** the limit in the decision of #9377 that these two readings have a proof of their own.

**Limits:**

- After a turning operation, a jet, a torch, a wire, an electrode or a cut that turns the work, each copy counts as a block of its own. A clear low rapid can be refused there. The way out is a rapid over the stock, or the places without a pattern folder.
- A path beside an own stock with a cut before it reads Stale one time.
- What was cut from the second block counts as standing.

**Cost to change later:** one function and one part of the stamp. No stored field and no file format changes.
