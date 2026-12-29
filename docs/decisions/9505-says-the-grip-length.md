## #9505 - The seat check says the length of every grip, and says when the grid cannot read it

**Decided.** One fix per mechanism the issue's table names.

- **The vise reads the height of its grip (row 1).** `jaw_grip` in
  `seat_check_vise` is the least of the width `jaw_left` reads and the height
  `jaw_high` reads: the material the two jaw strips hold in Z, clipped to the
  contact band. A stock that lies over the jaws holds its whole width where
  the jaws touch a sliver of its height; the warning now says the sliver,
  with its length, in the same words as the width.
- **The grid says when it cannot read a grip (row 2).** A top that carries the
  part and reads 0 on a stock without a continuous history gets a warning
  that names the cell: the overlap is smaller than one cell of the grid, so
  the grid cannot read the length of the grip, and the setup is checked by
  hand. A fixture the grid cannot see at all gets the same word from a scan
  of the fixtures under the piece (below). The words
  live in a new module `seat_check_grip_word` (`say` = `small_among` +
  `unread_among`), so the carriers judge swaps one call.
- **A thin contact says its own width (review 5a of #9489, Fix C).** When
  the projected read of a foot passes the small limit, `on_feet` reads the
  foot again line by line (`thinnest` in `seat_check_grip`): one across
  sample at a time, in both frames, and the thinnest line of material is the
  grip of the foot. A block at the corner of a tube says the wall (0.500 mm);
  a diagonal bar says a chord of it.

**Why.** The three readings were silent where the part is not held well. The
width read of the vise never saw the height: a 29 mm stock over the jaws
holds 0.05 mm of its height and the full 64 mm of its width, and the judge
took the width. The grid read of the carriers quantizes at the cell: an
overlap of 0.1 to 0.5 mm on the faced and turned-over stock reads 0, and 0 is
silence in the old word. The 1D sums of `on_feet` project the whole foot: an
L-shaped or a diagonal contact reads the wide sum where the true grip is the
thin chord of one line.

**Why the row-2 word says "cannot read" and not a length.** The first idea
was a clip fallback: take the face the grid reads and clip it to the foot, and
say the clipped overlap. The evidence killed it. `Ray::face` in
`held_stock_faces` returns a cell-quantized face for a stock without a
continuous history (`best.max(from + 0.5 * cell)`): neither the columns nor
the faces can resolve a sub-cell overlap, so a clipped number would be false
precision in a diagnostic, and a false number in a warning is worse than the
warning that names the cell. The Expected of the issue sanctions the other
word: "Where the grid cannot read the length, a warning says so." An exact
stock never reads 0 for a top that carries (the exact raycast reads the true
overlap), so the word is gated on the read inside `unread_among`.

**The module split.** The 400-line law (docs/process/code.md) bound three
files: `seat_check_grip` (399), `seat_check_vise` (395) and
`seat_check_carriers` (400). Four new modules carry the change along the
domain seams: `seat_check_grip_word` (the words of the grip),
`seat_check_grip_chuck` (`chuck_span`, moved verbatim: the chuck jaws read a
window at the bore wall, the foot reads of `grip` read a contact Z band),
`seat_check_vise_steps` (the seat steps, moved verbatim as `steps::build`)
and `seat_check_carriers_unread` (the row-2 scan and the line-contact word,
as the child module `unread` of `seat_check_carriers`). `seat_check_carriers`
swaps `small_among` for `say`, chains the scan into `judge`, and stays under
the law at 398 lines.

**The grip-step vise reads the width only.** The contact band of the vise
judge, `(to, to + reach)`, is the step depth by design: a self-centering vise
with a grip seats the stock on the ledge of the step, `seat = jaw_height −
grip_depth` (`vise/self_centering`), so `jaw_reach = grip_depth`. A `jaw_high`
that read the band read the step itself, not a slipped grip: a 1 mm step
warned "only 1.000 mm", against the law of #8461 (dovetail): jaws that press
their teeth into straight sides are a full grip, also when the step is below
1 mm. So `jaw_grip` skips the height read for a grip-step vise (`has_grip()`)
and reads the width as before. The existing pins (`a_small_step_in_the_jaws_
is_a_grip`, steps down to 0.8 mm) pass unchanged.

**The read that fills the band says nothing.** The band `(to, to + reach)` of
a plain vise spans the whole jaw height (`reach = jaw_height`, seat 0), so a
strip that holds material over the full band reads exactly `reach`. For a low
vise (a 0.8 mm jaw) that read is below `SMALL_GRIP`, and every low jaw that
grips a straight side would warn "only 0.800 mm", against the law of #8461
the skin pin documents: a straight side gripped over the whole height of the
jaws is a full grip, "a straight side is a side". `jaw_grip` therefore drops
a read that fills the band (`h >= reach − tol`): only a read the stock cuts
below the band — the sliver of row 1 (0.050 mm in a 40 mm band) — says a
height. The row-1 pins keep their words; the low-jaw rows of the skin test
stay silent.

**The small grip yields to the thin-floor word.** In the TOUCHED path, where
the thin-floor seat word already says "the jaws hold X mm of steel", the
`jaw_high` read measures that same floor thickness in the jaw strips and
would say the same length a second time ("only X mm ... between its jaws").
The existing pins (skin, dovetail lip) document one finding in that case, and
row 1 of the issue (own stock on parallels) does not mandate a second word
there. The small grip now stands only where no word was said
(`found.is_empty()`); the length is still said, by the thin-floor word, with
its way out.

**The row-2 scan.** The mechanism of row 2: `Held::heights` reads machined
stock through `over()`, which visits the material columns whose centre lies
over the foot. A 0.1 to 0.5 mm sliver at the edge of a 20 mm foot holds no
column centre with material, so `heights` is `None`, `under_the_piece` is
false, and the block is filtered from the carrier candidates before any read:
tops, past and perhaps are all empty and the judge returned `[]` on every
path. The scan `unread::supports` recovers the case without inventing a
length: a fixture whose top stands at the bottom face of the piece (within
`tol`), whose foot lies under the world box of the piece (read in the frame
of the fixture through `Plan::local`), and whose `heights` is `None`, gets an
`Unchecked` finding of the kind `fixture_grip_small` that names the cell size
and says the overlap cannot be read. Gates: no holder (a holder carries the
piece first, #9489), `has_top`, and the fixture not already said by its own
rule. Accepted false-positive limit: the box of the piece is more than its
material where the milling cut it away, so a milled-through corner under the
box, or a block beside a milled edge within the box, can read "cannot be
read" where there is no contact at all; this is rare, `Unchecked`, and says
"check the setup by hand" rather than assert a grip.

**Limits of the chord read.** `thinnest` reads at the lattice samples of
`across_samples` (the eighths of the foot plus the ends). A bar chord
narrower than one step of the lattice can fall between the samples: the
ribbon of the review reads 0.707 mm on the center lines and 0.364 mm at the
foot-edge lines. The pin of the diagonal bar asserts the warning, not one
exact length; the tube pin asserts its 0.500 mm because the wall is one
slice the eighths hit. The read runs only when the projected read passes the
small limit, so a wide grip costs nothing new.

**Dropped.**

- The clip fallback of the row-2 word, above: false precision on a stock the
  grid reads in cells.
- To read the height at the vise from the outermost faces of the section
  (the class the #9489 review ruled out): the height read is the material of
  the jaw strips, as the width read is the runs of the strips.
- To make `thinnest` a full 2D width map of the foot: the lattice reads the
  presence and the chord of the thin contact at the cost of one more pass of
  the scans, only where the projected read is wide. A 2D map would read the
  exact width at every foot, on every job, for a warning that the lattice
  already gives.

**Cost to change.** The three reads and their pins; the words module is one
swap call at each site. The chord limit moves with `STEP` and the eighths of
`across_samples`, both in `seat_check_grip`.