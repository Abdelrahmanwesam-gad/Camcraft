## #9909 - The stock simulation sweeps a paired tap drill at its true radius

**Decided.** The simulation no longer makes a paired tap drill smaller. It
sweeps the drill at its true radius. The thread's minor band (#6125) is a
credit of the verdict (`credit_tap_bores`). The credit applies only on the
axis of the hole, only between the drawn wall and the drill, and only where
the part draws the wall at the thread's D1 (or at the nominal diameter of a
declared insert). The generation verdict and the re-judge of a kept path
withhold their allowance too, when the part draws a wider wall that the
drill cuts.

**Why.** The smaller sweep left stock that the drill removes. It also hid a
drill that is wider than a pilot hole drawn at its real size. The two faults
have one cause: the sweep, and not the verdict, had the allowance. The
simulation and the generation verdict must agree, or a program that one of
them refuses can post through the other.

The credit of the drill comes before the credit of a declared insert bore. A
credit answers only a column that still has the verdict of the model, and the
drill goes deeper than the thread. In the other order, the verdict convicts the
drill below the floor of the thread.

**This replaces two parts of #6125.**
- "The simulation sweeps the drill at d/2 - TD1/2" is replaced by the credit.
- A thread mill has no nominal size of its own: its hole gives the minor
  diameter. A hole inside the 6H band of a table size (ISO metric, UN) is now
  read as that size, thus its wall must be at D1. A hole in no table band is
  its own D1, as before.

**Costs.**
- A hole drawn between D1 and the drill (for example 6.7 for a 6.8 drill) is
  now refused. The drill does cut that drawn wall.
- A thread mill of a custom size inside a table band is read as the table
  size.
- The depth of the credit ends at the foot of the drawn wall. This is
  stricter than before.
- The sub-cell wall check (`refine_walls`) does not read paired tap drills,
  as it does not read twist drills.
- The stock key hashes the radius. In an old project, an operation after a
  paired drill can read Stale one time.

**Dropped.**
- To keep the smaller sweep and add the missing stock removal by hand: two
  models of one cut, and the hidden gouge stays.
- To credit each wall inside the band: this hides the 6.9 drill in the 6.8
  hole, which is the defect of the issue.

**Cost to change.** Low: one credit in the sim crate, one pairing file in the
app crate. No file format changes.
