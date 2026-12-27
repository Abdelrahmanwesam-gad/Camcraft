## #9418 - a leaned contour leaves along the tool axis before it rises

**Chosen.** After a Multi-Axis Contour chain, and at the final exit, a
leaned pose slides the tip back along the tool axis until it stands
0.01 mm past every vertex of the part and of the stock the caller
passes. The ball ends at the tip, so the tool is then on the far side
of a plane the work does not cross. The rise after that slide is
straight up in Z, to the hop or to the slide, whichever is higher, and
the link across and the rotary swing stay at that height. An upright
pose still rises in Z only. A pose that is already past the work does
not slide.

The application passes the stock facets. Callers with no stock pass an
empty list, and then only the part vertices count.

**Why.** The old leave was a rapid straight up in Z while the pose
stayed the lean of the cut. On the two chamfer edges of the issue the
axis is about (-0.863, 0, 0.505). The tip went from Z 20.5 to Z 45 at
the same X and Y, and a 3 mm ball entered the 40 x 40 x 30 stock box
by 0.410 mm. The link audit sweeps the ball centre against the part
only, so that rapid posted. Part vertices alone are not enough: the
stock is taller than the part (Z 30 against a part top of Z 25) and it
fills the chamfer the part mesh has already removed.

**Dropped.**
- To keep the straight rise and teach the link audit about stock. That
  sweep is the part law. The stock check already exists on the posted
  path, and it cannot see a move that was never generated clear.
- To change the verifier's own-axis exemption. A move along the tool
  axis is already excused. The later pure-Z rise is judged, so it has
  to start outside the stock.
- To slide past the part only. The fixture still entered the raw box.
- To drop the hop when the slide climbs above it. The link would
  descend back into the work.

**Not covered.** The plunge into the cut is a different finding. Swarf
and flowline generation are unchanged.

**Cost to change later.** Low: `slide_clear` and `lift_out` in
`crates/motion/src/multiaxis/curve.rs`, the stock argument of
`contour_curve`, and the one call in `operation/generate.rs`.
