# docs/decisions - #9499: a block that stands in a soft jaw holds the post

## #9499 - a block that stands in a soft jaw holds the post

**What was decided.** The soft-jaw seat check judges a block the way it judges
a pair of parallels: `out_of_place` (crates/app/src/seat_check_soft.rs) now
reads the footprint of either kind as `(along, across)` spans in the vise plan
and runs the same soft-jaw face loop for both. A block's footprint is its four
corners through its own rotation (`quat_rotate_point` over `t.steel.at.rot`,
then `plan.local`), the pattern `Soft::steel_box` already uses for a jaw. The
finding text names the kind and the steel: "the block 'B' stands 6.000 mm in
the soft jaw 'J'", and the refusal advises "stand the block between the jaws".

**Why.** A block that stands past the clamping face of a soft jaw gave no
finding at all: the first line of `out_of_place` returned `None` for every
kind but `Kind::Bars`, so the post passed silently while the block steel stood
in the jaw (#9499, Prime Directive: a result that is unsafe must block the
post, never pass silently). The corner span is the true footprint: a 30x8 mm
block turned 90 degrees reaches 17 mm across at its corners while its centre
is quiet, so a centre-only reading would miss the standing part.

**The repair of the two review blockers (#9669), one rule.** Both blockers
were the selection of what to read, one line above the check each of them
never reached. The centre test of `shims::between` dropped a rotated block
whose centre stands past the jaws (its footprint still reaches them), and
the stock test (`held.heights`) dropped a block with no stock over it before
its place was read (the stock ends at the face of the soft jaw, so the
deeper a block stands in it, the sooner it was dropped). One rule closes
both: the place of each block whose footprint meets the jaws is read, and
the stock over it decides only if it carries. `block_spans`
(crates/app/src/seat_check_shims.rs) is the one footprint rule, shared by
the selection and `out_of_place`. A block with no stock over it stays in
the reading and lands in the `spare` of the soft-jaw judge, so `highest`
and `lowest` never let it say the seat (the fault of #9536); the plain-vise
path filters it out of the seat the same way, and reads it for no place.

**What was considered and dropped.**

- Keeping the Bars-only early return and adding a separate block check:
  dropped, it would duplicate the face loop and let the two readings drift
  apart.
- Reading the block by its centre point only: dropped, it misses the rotated
  footprint above.
- The "a narrower pair" clause: parallels only. It names the width over two
  bars; a block has no pair, and its advice carries no clause.
- Cutting the block footprint to the along range of a jaw before reading its
  across span: the four-corner box of a turned block can reach across a jaw
  at a corner that stands beside the jaw, so the finding can name a depth
  the steel does not touch (measured in the second review of #9669: a 30x8
  block at (32, 15) turned 45 degrees beside a 40 mm soft jaw reads "stands
  6.435 mm in the soft jaw" while its only corner under the jaw width stands
  at y = 7.2 and the jaw starts at y = 22). The reading errs to a refusal,
  the safe side, so the box stands here named as this limit; the cut is
  other work if a false hold is ever reported.
- The Block arm's `jaw` field in seat_check_shims.rs (always 0.0): left
  alone. It reads the bars against the jaws of a plain vise (#9447), and the
  plain-vise path (`seat_check_vise.rs`) is the named limit of this fix: the
  block against the jaws of a plain vise is other work (#9674).
- Test wiring: the new test file rides the alphabetical root
  (`crates/app/tests/roots/files_a_to_b.rs`, one `#[path]` include) instead of
  its own `[[test]]` entry in Cargo.toml. The roots are the convention of
  #7004 (`autotests = false`); a dedicated target was allowed by the root
  header but adds a second binary to build for one file and splits the a..b
  family. Moving the file later is mechanical either way.

**What it would cost to change later.** The footprint span is one match arm
and the face loop is shared; switching to edge sampling or a convex hull is
local to `out_of_place`. The text form is one `format!`; changing the words
changes the pinning tests in crates/app/tests/block_in_soft_jaw.rs. The
plain-vise limit stands until #9674 lands, whatever this fix does.