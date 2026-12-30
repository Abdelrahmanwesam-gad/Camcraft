## #10184 - 3D Pocket: entry Ramp with no ramp angle holds the default 3 deg

**What was decided.** The 3D ladder (each strategy of 3D Pocket and 3D
Adaptive, rest roughing after an earlier operation, offset shells, Multi-Axis
Rough) takes the law that 2D Pocket has since #5612 for an entry Ramp with no
ramp angle:

1. The one chord from where the tool stands is kept only where it is proved
   and no steeper than `links::DEFAULT_RAMP_ANGLE`.
2. Else the ramp zig-zags along the first cut at that angle, at the entry's
   ramp feed.
3. Else a helix stands in, named in the path note.
4. Else the operation is refused by name with `approach::RAMP_ENTRY_REFUSAL`.
   A straight dive stands in only down a column that is proved clear.

The same holds where a pass starts again inside a level (`reentry`). The two
ladders share the angle test (`links::gentle_ramp`) and the angle
(`Approach::ramp_angle_or_default`), so there is one law and not two.

Paths saved before this change read Stale one time (`stamp_10184`, only for
3D Pocket and Multi-Axis Rough with this entry). Else a saved project would
post the steep feed without a new generation.

**Why.** The chord went down at the angle that its length gave: 72 deg in the
report, at the cutting feed, with Verify silent. A blocked chord became a
straight dive into the stock with a note only.

**Consequence.** Some jobs that posted before are now refused by name: a pass
start in the stock where no ramp and no helix fits. The tests show five: a
rest rough in a thin corner, and offset shells over a slab, over a dome, over
the floor of a blind hole, and beside a protected pad. A lifted shell has no proof for a zig-zag ramp, so there the
helix or the refusal is the usual result. 2D Pocket refuses the same restarts.

**What was considered and dropped.**
- To keep the named dive for a centre-cutting tool: that is the plunge into
  solid that #5612 removed from 2D Pocket.
- To always zig-zag: it changes each gentle chord too.
- To use the level link's ramp angle for an entry that sets none: that number
  is for another motion, and it can be steep.
- To prove a zig-zag ramp onto a lifted shell: new motion, a wider change.
- To refuse where the tool's stated maximum ramp angle is under 3 deg: 2D
  Pocket does not do it either. Verify names such an entry (#5447).

**Not changed.** A ramp with its angle set. A level link with its own Ramp.
Rotary Offset, which states an angle for each level itself. The closing
levels of the operation's own rest passes, which dive through at most one
stepdown whatever the entry is (#8610). A pass that starts again inside such a
level takes the 3 deg ramp where it fits, else that same dive, named. A deeper
one is refused. The first form of this change refused each such restart: that
stopped a rest rough of a stepped cube for a dive of at most 0.75 mm.

**Cost to change later.** Small: `machining3d::descent_ramp` holds the rule,
`descent::fallback_no_angle` the stand-ins, and `reentry` one refusal. A
change of the angle also changes 2D Pocket.
