## #8587 - a small grip that remains gives a warning that names its length

**Decided.**

- A grip that is still in the stock but at most `SMALL_GRIP` (1.0 mm) gives one
  warning, `Level::Unchecked`: it names the length that is still in the grip.
  It does not hold the post. The three probes of the issue (0.5 mm in the jaws
  of a chuck, 0.05 mm between the jaws of a vise, 0.8 mm of a block under the
  stock) each get their word, and each was proven silent before the fix.
- Every length is read from the material inside the footprint of the foot or
  the jaw, in the fixture's own frame and its contact Z band, never from the
  outermost faces or the bounds of the section (#9489 review, Class A; review
  2, the class rule: a gap or a groove inside the section is no hold). The law
  is in `crates/app/src/seat_check_grip.rs`: a vise sums the runs of the
  material that stands inside the jaws' band; a chuck sums, per jaw, the
  pieces of the material that stand in the window of the jaws at the wall of
  the bore, and takes the smallest per-jaw grip; a top sums the runs of the
  material inside each foot - the air between two runs on one foot is no hold,
  as the vise (#9489 point A of comment 8151541691, pin
  `two_rails_over_each_edge_of_a_block_sum_their_grip`) - and reports the
  largest single-foot overlap.
  Each scan reads exact point rays on a lattice of 0.25 mm, with one sample
  within one film at each end of the footprint, and each transition is
  bisected to its exact end.
- The limit is an absolute 1.0 mm, the same for all fixtures. The lower bound
  is any positive length that reaches the warning, and no positive grip
  length falls into a silent dead band (#9489 review, Class B). At a chuck a
  rest below one film is not read at all: the film law of the section
  (`held_stock` shrinks its Z band by one TOL per side) lets the sliver drop
  out, and the document then refuses it visibly ("no stock stands in its
  jaws"), so the warning never meets a silent case. At a carrier the older
  touch law of the footprints (`held_stock::overlap` takes one TOL or less of
  overlap as a touch, not a support) says whether an overlap stands at all;
  every overlap that stands as a support says its length up to 1.0 mm.
- **Named limit.** In a **cut** stock world the body is the discretized grid,
  and the grid drops a sliver below one cell: a sub-cell rest between vise
  jaws is not seen, and the vise judge refuses by "holds nothing" instead of
  the small-grip warning. The warning covers uncut stock, where the section is
  exact, for every length from one film to 1.0 mm. A cut world cannot state a
  finer limit without a finer grid.
- **Named limit (review 2).** A scan reads the material on its lattice: a run
  of material narrower than one 0.25 mm step that does not touch an end of the
  footprint is not read. When one of the two scans of a foot reads 0 and the
  other scan sees material, the zero is a miss, not an empty foot: the missed
  scan is read again with the across samples at the 0.25 mm lattice (#9489
  point C of comment 8151541691), and a slice thinner than one eighth of the
  foot is read when the other scan stands on it (pin
  `a_tongue_between_two_across_samples_says_its_length`). When both scans of a
  foot read 0, the two are read again at the 0.25 mm lattice (#9489 point D of
  comment 8153578821): a post at least one lattice step wide is read wherever
  it stands on the foot (pin
  `a_post_between_two_across_samples_is_read_when_both_scans_miss`). What
  still reads 0 is material thinner than one lattice step, or no material at
  all. The re-read runs for a foot whose scans read 0; a foot that holds no
  material skips it, because the heights read says so (#9489 review 2,
  SHOULD-FIX 2). The read is a read of `seat_check::findings`: the Issues
  card recomputes it on every document edit under its frame cost, not only
  at post time. Where an exact point
  ray cannot be read, a chuck falls back to the older heights read, and the
  scans of a vise and a top read no material. Each of these states nothing
  rather than a wrong length.
- A plate that stands on its edge, fully under the stock, can report its own
  thickness as the length that is still on its top (the NIT of #9489 review
  2): the number is then a dimension of the plate, not a rest of the stock.
  Kept: the warning is useful where it stands, and the setup shows the plate.
- A stop that keeps 1.5 mm of the block under it stays silent: the existing
  tests of that case name their own state, and 1.0 mm keeps them true. The
  warning is for a grip the document does not otherwise speak about.
- The carriers check says the length of the largest foot overlap that still
  lies on the piece, per top, only for tops that carry it (a gap within one
  film) and only where no holder exists: a holder carries the piece first, so
  the overlap says nothing then (#9489 review, SHOULD-FIX 2). A foot that
  lies wholly within the stock across reports the overlap along; a stock that
  lies wholly within a foot along reports the overlap across; else the
  smaller of the two (#9489 review, SHOULD-FIX 1). A tilted or lower top keeps
  its own line: one word, one cause. Two blocks at one height: the small one
  says nothing when the other carries more than the small limit (#9489 review
  2, SHOULD-FIX 2): where another block carries the part well, the small
  overlap of one block is a fact of the setup.
- A small grip is said even where the user's word holds the post back
  (#9489 review, SHOULD-FIX 3): the jaws still touch the stock, so the chuck
  says its length at the tail of its own findings, after the word.
- The own-stock pass of `seat_check` keeps only exact unchecked words
  (`seat_check_own.rs`): the small-grip warning joins the two kinds already on
  its list. It names a measured length and holds nothing, so it is said at a
  setup's own stock as at a declared setup.
- **Named limit (rework of #9489).** The seat reads the contact of a foot as
  one projection per direction: a shape that stands on the foot only at a
  0.5 mm rim or a 45-degree ribbon still covers the whole foot in the
  projection and says nothing. The review's probes P4b-1 and P4b-2 read
  `[]` at the reviewed head 932e4ac17d (a tube corner under a 20 x 20 foot,
  a 0.5 mm bar rotated 45 degrees across it). The true 2D contact width is
  out of the scope of the rework and goes to #9505. This PR repairs the jaw
  rays (B1, B2), the vise parity after the word (B3), the jaw-face strips
  (B4) and the foot band and symmetry (B5b, B5c), per the coordinator's
  decision of 2026-12-28 on the rework. Where the review states no
  dimension, the number of a pin is ours and is marked in its comment.
- The lattice of 0.25 mm is wider than the gaps of a comb: six ribs of
  0.15 mm with 0.1 mm air between them stand on every sample of the
  lattice, and the merge of the runs read one run of 1.400 mm for a
  contact of 0.900 mm (#9489 pre-read, comment 8148629951). Every
  merged run is read again at the film scale (`verified` in
  `seat_check_grip.rs`): the interval is tiled with cells of one half
  film (TOL/2), every cell centre is one exact point ray, and every
  transition is bisected as before. A gap wider than the cell always
  holds a centre of one of its cells, so no air is merged into a run;
  the pieces narrower than the cell are below the resolution of the
  film and drop out, as TOL drops a column no taller than the film.
  Reading exact above half the film closes the class: a gap that wide
  is never film.

**Dropped.** A relative limit (a share of the jaw width or the hold length):
a 125 mm vise and a 30 mm chuck differ fourfold, and one share would flag a
sound chuck grip or miss a vise sliver. A larger fixed limit (2 mm): it would
speak over the 1.5 mm stop case above. `Level::Hold`: the issue asks for a
warning, not a refusal, and a hold would change the post result of setups
that run today. Naming the grip unresolved instead (a run that holds air
the lattice cannot see reports nothing): reducing the fixed step only moves
the failure to smaller gaps, as the pre-read says, and a silent word is the
failure this issue removes; the film-scale read keeps the word exact at the
system's own resolution.

**Cost to change later.** Small: `SMALL_GRIP`, the `small` warning and the
three measurement laws are in `crates/app/src/seat_check_grip.rs`; the call
sites are one line each (`seat_check_other.rs` twice, `seat_check_vise.rs`,
`seat_check_carriers.rs`).

**A line contact says its own word (rework of #9489, decision of the worker).**
The `bottom` condition of the foot band (5c above) clips the standing columns
of a tangent cylinder to the widths whose material starts within one film of
the plane. On the line-contact pin of #8305 (`uncut.rs`, a lying bar on a
plate) the reading then moves from about 1.95 to about 0.93, across the
`SMALL_GRIP` limit of 1.0, and the plate says both `fixture_carrier_line`
("touches it in a line only") and `fixture_grip_small` ("only 0.931 mm of
the stock is still on it"). The old reading above the limit was a lattice
artifact: a tangent contact has no width at the point of touch, and the scan
of a round surface reports a chord whose value depends on where the lattice
lands. A line contact is not a grip story: the plate carries nothing, and the
small overlap it reads is the bar's own width at the tangent. The generation
of `seat_check_carriers.rs` now computes the line finding first and says the
small-grip word only where the line finding stands and its word is said: the
part that touches in a line is told to hold the part in a vise or a V-block,
which is the whole counsel (#8305). The own-stock path does not say the line
word: `seat_check_own.rs` keeps only NOT_CHECKED, GRIP_SMALL and LOWER among
the unchecked words (#8329), so there the small word must stand alone. The
first form of this change suppressed the small word in every path, and the
two own-stock pins (the 0.5 mm shelf over the block edge and the 0.9 mm post,
both of which read `[]` in the build of 2026-12-28) then said no word at all:
the line word they yielded to is dropped before the answer leaves that path.
The condition is now `line_finding.is_none() || s.held.is_own()`. This is
robust for any lattice phase: any reading at or below the limit yields to the
line word where that word is said, and stands where it is not. **Dropped.**
Dropping 5c: the floating-shelf pin (P4a, a 0.06 mm
air gap) then reads silent, the failure this rework removes. A height
threshold between the shelf gap (0.06 = 3 films) and the curved surface of
the cylinder near the line (2.35 films): a magic number tied to one geometry
that a slightly different stock or plate moves across. Changing the #8305
expectation: forbidden, it is the word of that issue. A phase-free read of
the tangent contact (a wider analytic band): out of the scope the coordinator
set for this rework.
