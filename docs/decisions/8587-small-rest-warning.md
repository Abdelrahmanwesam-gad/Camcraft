## #8587 - a small grip that remains gives a warning that names its length

**Decided.**

- A grip that is still in the stock but at most `SMALL_GRIP` (1.0 mm) gives one
  warning, `Level::Unchecked`: it names the length that is still in the grip.
  It does not hold the post. The three probes of the issue (0.5 mm in the jaws
  of a chuck, 0.05 mm between the jaws of a vise, 0.8 mm of a block under the
  stock) each get their word, and each was proven silent before the fix.
- The limit is an absolute 1.0 mm, the same for all fixtures. The lower bound
  is one film (`TOL`, 0.02 mm): a rest that is at or below one film reads as
  no stock at all, and the existing refusals and holds already speak for it.
- **Named limit.** In a **cut** stock world the body is the discretized grid,
  and the grid drops a sliver below one cell: a sub-cell rest between vise
  jaws is not seen, and the vise judge refuses by "holds nothing" instead of
  the small-grip warning. The warning covers uncut stock, where the section is
  exact, for every length from one film to 1.0 mm. A cut world cannot state a
  finer limit without a finer grid.
- A stop that keeps 1.5 mm of the block under it stays silent: the existing
  tests of that case name their own state, and 1.0 mm keeps them true. The
  warning is for a grip the document does not otherwise speak about.
- The carriers check says the length of the largest foot overlap that still
  lies on the piece, per top, only for tops that carry it (a gap within one
  film). A tilted or lower top keeps its own line: one word, one cause.
- The own-stock pass of `seat_check` keeps only exact unchecked words
  (`seat_check_own.rs`): the small-grip warning joins the two kinds already on
  its list. It names a measured length and holds nothing, so it is said at a
  setup's own stock as at a declared setup.

**Dropped.** A relative limit (a share of the jaw width or the hold length):
a 125 mm vise and a 30 mm chuck differ fourfold, and one share would flag a
sound chuck grip or miss a vise sliver. A larger fixed limit (2 mm): it would
speak over the 1.5 mm stop case above. `Level::Hold`: the issue asks for a
warning, not a refusal, and a hold would change the post result of setups
that run today.

**Cost to change later.** Small: `SMALL_GRIP` and `grip_small` are in
`crates/app/src/seat_check.rs`; the three call sites are one line each
(`seat_check_other.rs`, `seat_check_vise.rs`, `seat_check_carriers.rs`).