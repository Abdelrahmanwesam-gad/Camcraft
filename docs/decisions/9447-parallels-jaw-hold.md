## #9447 - A pair whose bar stands in a jaw holds the post

**Decided:** A pair of parallels whose bar reaches past a jaw face by more than the tolerance is a hold (`Level::Hold`, kind "fixture_off_the_stock") that names the pair in its text; the hang word never covers it. The seat step moves the pair to the middle of the jaws, also when the jaws already touch the stock, and re-creates an over-wide pair so the seat button ends the hold. The rule reads the span of the pair: a pair counts while any of its span stands between the jaws, so a pair whose middle is on or past a jaw face is read too.

**Why:** The checks put the bars of a fitted pair at the jaw faces without reading where the bars stand. A pair saved at the old place — its middle on the jaw face, or one micron inside — posts a drill beside the real parallel. The scope of the fix (issue comment 8121425860, section 3, and the decision of the coordinator in comment 8122280131) asks for a hold on the safe side, with the text naming the pair, and a way out: the seat step moves the pair to the middle.

**Considered and dropped:**

- The unfinished outside try of qsmits (fork branch `cand/9447-pair-hold`, commits eaf15376 and 11b396e3): a new file `seat_check_pair.rs` with the rule "right is one of two: each bar against its jaw, or both bars between the jaws and under the stock with top at it". Its rule answers a different question: it would hold a narrow pair in the middle of the vise that carries nothing, and the decided scope lets those pass (row R6). Nothing of it is taken; the scope formulation is implemented in `seat_check_vise.rs` and `seat_check_shims.rs`.
- A note instead of a hold: the scope decides a hold on the safe side; a note does not block the post.
- Requiring the pair to touch both jaws: the scope says a pair need not touch both jaws, and a narrow pair in the middle is normal shop practice (row R6).

**Cost to change later:** The hold reads one field (`jaw`) that `between` computes; the seat step reads the same field. No stored field and no project format changes.