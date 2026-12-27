## #9360 - The cutter's rapid law reads the metal that the sliced stock outline misses

**Decided.** The outline of the raw stock is joined from 16 slices. The widest
line of a block that leans, or of a round that lies, is between two slices, so
the outline ends inside the metal (2.65 mm for a block of 60 x 60 on its edge).
Law (d) (`verify/rapids.rs`) read the outline only. Where the outline has no
stock at a sample, the law now reads the facets of the raw stock
(`verify/sliced_stock.rs`): the metal on the vertical line through the sample,
from the tool's surface up to what the cuts before the move left.

- The two rapids of law (d) read it: the lateral one and the one down.
- A stock with one section at each height (`outline_is_exact`: an upright block,
  round or extrusion) has an exact outline. It is not read a second time, and
  its verdicts do not change.
- A stock with a number that is not finite reads as metal.
- A rapid that law (d) names is not named again by law (d4).
- One stamp word (`stamp_9360.rs`): a stored path on a stock that slices can
  miss reads Stale one time.

**Why.** The metal on the line is exact for the facets. A hop over the widest
line, or under it, stays clear, although the block is higher elsewhere.

**Dropped.**

- More slices: the error gets smaller and does not go away.
- The union of the slices with the shadow of the whole stock: a hop over the
  widest line is then refused, although it is clear.
- The raster shadow that #9358 adds for the holder: the same refusal, and a cell
  size. This change does not depend on #9358.

**Cost to change later.** Small: one field of `VerifyContext`, one file and one
stamp word. The stamps of three catalog operations are made new for the salt:
"Tilted pocket" of `multiaxis/indexed`, "Bore finish" of `turning/bushing` and
"Taper finish" of `turning/taper-finish`. Their paths and programs do not
change. #9358 has its own test for a stock with one section
(`prism_stock.rs`). When the two are on `main`, one of the two can go.

**Known limits.**

- The distance between two samples of law (d) is as before.
- This reading takes a lying round to its mesh. A declared bar is read to its true
  round by #9335, beside this reading: a rapid that one of the two holds is held.
- A rapid with a leaning tool that this law holds can be cleared by the second
  read in `rapids_posed`, which reads the axis of the tool only (#9395).
- A lateral rapid of a kind that is not read again against the program before
  it can be refused in this metal, although an earlier operation cut it. It is
  so inside the outline already.
- On a box that leans, this is so for each kind, an upright Drill too: such a
  box has no simulation grid, so no operation ahead can clear this metal. The
  refusal is visible and on the safe side.
