## #10026 - the spindle nose goes up with the tool

**What was decided**

- The law of #9847 (`operation::tilted_retract`) reads the spindle nose against the
  part and the stock on the way up. The nose is one cylinder that stands on the top of
  the assembly, with the size that the fixture laws read
  (`fixture_housing::housing_of`). `verify::WayOut` holds it, so each copy of a way
  (a place of a pattern, a step further out along the tool) has it too.
- **No size is assumed.** A machine that does not state the diameter and the length of
  its spindle body is read as before: the tool, the shank and the holder go up, and the
  nose does not. A job there can still post with the nose in the block.
- **The coverage line names this gap.** `fixture_housing::housing_not_judged` said only
  that the housing was not checked against the workholding. Where one of its operations
  leans, it now adds that a Z retract with the head tilted is read without the nose (or
  without the head above a stated nose) against the part and the stock. A job that does
  not lean keeps its words. The line holds no post.
- **The nose is read also where the tool stands in the uncut stock.** For a tool at 90
  degrees or less that stands in the uncut stock, the law leaves the tool to the laws of
  the path. No law of the path reads the nose against the stock, so this way round is
  not open to the nose. The cuts ahead can clear it, as they clear the tool.
- **The rise is as long as the nose needs.** `WayOut::over` counted the holder as the
  end of the assembly. With the head far past upright the end of the nose is the lowest
  point, so the sweep against the fixtures, which had the nose already, could stop
  before the nose passed a high clamp. The rise is longer now.
- The text of the finding does not change: it names the part or the stock. The way
  round is read with the nose, so "raise the clearance height" shows only where it
  clears the nose too.

**Why.** At B160 and B170 with a short tool the nose went 1.7 to 20.8 mm through the
block, and the job posted with no finding.

**Considered and dropped**

- A text of its own for the nose. The way round is the same as for the tool, and one
  more kind changes the fold keys and the issue card.
- A nose of a usual size for a machine that states none. The fixture laws do not assume
  one (#5775), and it holds jobs that are right.

**Limits**

- A machine that states the nose only (`spindle.body_nose_only`, #7251) has a wider head
  over it. That head is not read here. The coverage line names it as not checked.
- The coverage line is the one of the fixture check. A setup with no workholding, on a
  machine whose table is not known, has no such line.
- The nose is read against the part and the stock on the way up only, and not on the
  cuts, the rapids and the turns of the operation. The law of #9846 (a turn that the
  machine makes on its own way) reads the tool, the shank and the holder.
- A leaning operation ahead in the same setup makes the stock grid unreadable. Then
  nothing clears the uncut stock for the nose, and a job that is right can be held.

**With #9841 and #9846.** The way up has one reader, `tilted_retract::judge`, and it puts
the nose on the way one time. The part, the uncut stock, the stock grids and the length
of the rise take it from there. The fixture law has the nose by its own reading (#5775),
on each way round of a table (#9841), and `judge` makes at most one finding of it.

**Cost to change later:** low. One field of `WayOut`, and one call that fills it.
