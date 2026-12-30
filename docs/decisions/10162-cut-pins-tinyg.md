# docs/decisions - decisions taken unattended on issue branches

One file per PR; gathered into `RECOMMENDED.md` at the cut (see `README.md`).

## #10162 - Pins for the cycle cut, the TinyG record named, and the matrix comparison

The #9923 review discussions left six points; this PR closes the four that
were still open (points 1-3 and 5) and records the two that are done or
dropped (points 4 and 6). The #9651 decision file
(`9651-drill-opening-rapid.md`) holds the original records; this file adds
only what #10162 decided, and cites that file where a record already stands.

- **Point 1: the cut pins, red with the old reading.** A holder that strikes
  at the cut of a Drill with the clearance at R was a finding: the readers of
  `Cycle::cut` (`crates/cl/src/cl/cycle.rs`) had pins only in `cl` itself.
  **Chosen:** one pin per reader file the issue names, each red when `cut`
  stops stepping past the opening rapid (the pre-#9923 reading,
  `moves.get(self.first_move).map(|_| self.first_move)`):
  - `crates/sim/tests/reach_laws/cycle_cut.rs` (reach row, new module:
    `plunge_depth.rs` is past the 400-line law): a real-length rapid into a
    deep drill, `first_move` at the rapid, the ShankHit expected at the
    plunge. `cut` reads only a move's end, so the geometry is exactly the
    proven `judge_cycle` case; the mutation names the rapid instead and the
    row goes red.
  - `crates/sim/tests/reach_laws/stepped_holder.rs` (kerf row): the #9651
    chain with an opening rapid inserted at move 7, the cycle's `first_move`
    at 7 and the word at 8; the acquittal must keep the word. The control
    (same chain, no cycle) drops the word, so the keep comes from the
    cycle's cut, not from the stock.
  - `crates/sim/src/verify/prior_cycle_tests.rs` (prior row): the round-5
    row stands (`drill_at_r`: zero-length rapid at R, stock faced to Z5,
    asserts only the hit at the plunge remains).
  - `crates/motion/src/drilling/tests_user_values.rs` (axial row): a Drill
    at R whose envelope word must name the plunge (`at: 1`), not the
    zero-length opening rapid (`at: 0`); the mutation flips `at` and the
    row goes red.
  **Why:** the issue's Tests row asks for one red-with-`first_move` row per
  sim file; each pin above is green on this tree and red under the mutation,
  which the mutation run records in the PR.
- **Point 2: TinyG at clearance = R = stock top posts - the record named.**
  The loosening in #9923 (tinyg's `startXY` no longer runs when the chain
  opens with the rapid of #690) was settled by a fleet council before the
  merge: **record: PR #9923 comment `issuecomment 8221857339`,
  2026-12-30, "Council: #9923 · 02e16337ad94cefbffccbf58a2dbe779f21a94b2 ·
  yes · class a PR that loosens a check, a tolerance or a refusal of the
  product (all votes, 20 minutes)"**. The reading itself is recorded in the
  #9651 file ("The tinyg reading", bullet "One helper gives the cut place")
  and is not duplicated here. **Chosen:** the Tests row gets one test that
  runs the issue's own case - `crates/app/tests/drill_opening_rapid.rs`,
  `tinyg_posts_at_r_and_is_refused_under_the_stock_top`: TinyG on the EMCO
  VMC-200 the matrix mounts posts at clearance = R = stock top with the
  rapid first, and a clearance under the stock top is refused by name (the
  app's first-traverse law holds it; `crates/app/tests/first_traverse.rs`
  pins the clamp row). **Both halves run the app's posting path**
  (`post_setup` / `post_setup_unwritten` with the TinyG post selected): the
  matrix route bypasses the first-traverse law - the open risk recorded
  during the design run, which materialized (the EMCO's safe retract let
  tinyg post at clearance 45 through the matrix) - and a Drill is read at
  its clearance (#9585), so the law refuses a clearance under the stock top
  with the text of `crates/sim/src/verify/warning_text.rs`. Dropped: the
  matrix assertion for the refusal half.
- **Point 3: the matrix of all posts, not the deep group only.**
  **Chosen:** `every_post_that_posts_over_r_also_posts_at_r_for_drill_deep_and_tap`
  in the same file: for a plain Drill, the deep group and a tap, every mill
  post that posts the job over R also posts it at R. The comparison is
  stronger than `assert_law` (a refusal of any text satisfies that law,
  #690): an at-R refusal of a job that posts over R fails the test. Red with
  the old reading: before #9923 the at-R chain opened with the plunge and
  tinyg's `startXY` refused it at R while it posted over R. The plain drill
  and the deep group run the world route; the tap runs the generator route
  (`tap_matrix`, `drill_opening_rapid/tap.rs`): the app's command door
  refuses a tap on solid stock without a pilot hole (#5180, the tap gate),
  and the comparison's world builds that stock - the same reason the issue's
  own chain and the Klartext row go straight from `drilling::drill` to the
  dump. The tap feed is the tool's own pitch x rpm (TAP-M6: 600 x 1.0).
  **Why:** the issue's Tests row names exactly this comparison, "with a
  plain drill and a tap".
- **Point 4: the 601-line test file - done by the round-5 split.** The suite
  is five files, each under the 400-line law: the root
  `drill_opening_rapid.rs`, `support.rs`, `words.rs`, `klartext.rs` and
  `tap.rs` (the tap row's fixtures, added by this PR). The two rows live in
  the root file; every file stays under the law. No further split is needed;
  nothing was dropped.
- **Point 5: the texts.** (a) One-more-rapid-line on `grbl`, `carvera` and
  `fluidnc`: recorded in the #9651 file (bullet "One helper gives the cut
  place") and the reason stands in one test - the doc of
  `the_deep_hole_group_job_is_written_with_a_rapid_first_by_every_post_the_issue_names`
  in the root file, which records the five-of-six reading and the
  centroid-mill exception. (b) The tilt a Drill does not have: the salt in
  `crates/app/src/operation/stamp_9651.rs` compares the resolved heights
  through the generator's own seam, "the op's tilt frame when it states one"
  (#9651 file, bullet "The salt for old paths"); a Drill states no tilt
  frame, so its salt compares the plain heights. (c) Trailing newlines: the
  five files of this suite that lacked one
  (`drill_opening_rapid.rs`, `support.rs`, `words.rs`, `klartext.rs`,
  `crates/sim/src/verify/prior_cycle_tests.rs`) end with their newline now;
  the new module `cycle_cut.rs` was written with one.
- **Point 6: the viewer mark - dropped with a reason, the record stands.**
  The viewer maps the canned-cycle line at the group's first move; at or
  under R that is the opening rapid of hole 1. The #9651 file records
  "**Noted, no change**": a viewer mark is not posted text, and the mark
  stands where the tool enters the cycle. The viewer reads
  `cnc::Record::Cycle`, which carries the whole cycle including `first_move`;
  no cut-style skip is needed for the mark to be right. Dropped: no change.

**Cost to change later.** If the council record of point 2 were withdrawn,
the tinyg `startXY` guard could be restored post-side and the new test's
first half would go red - the test is the pin of the new reading, so a
reversal is visible at once. The four pins of point 1 pin `Cycle::cut`'s
stepping itself; they stay correct under any post-side reading.