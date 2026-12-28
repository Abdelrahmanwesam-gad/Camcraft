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

**What was considered and dropped.**

- Keeping the Bars-only early return and adding a separate block check:
  dropped, it would duplicate the face loop and let the two readings drift
  apart.
- Reading the block by its centre point only: dropped, it misses the rotated
  footprint above.
- The "a narrower pair" clause: parallels only. It names the width over two
  bars; a block has no pair, and its advice carries no clause.
- The Block arm's `jaw` field in seat_check_shims.rs (always 0.0): left
  alone. It reads the bars against the jaws of a plain vise (#9447), and the
  plain-vise path (`seat_check_vise.rs`) is the named limit of this fix: the
  block against the jaws of a plain vise is other work (#9536).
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
plain-vise limit stands until #9536 lands, whatever this fix does.