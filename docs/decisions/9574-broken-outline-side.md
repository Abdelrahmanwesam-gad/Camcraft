## #9574, #9580 - A broken outline refuses in each cut, and gives no Auto side

**What was decided.** The refusal of #9556 (Plasma Profile) now also holds for
2D Contour, 2D Chamfer and Laser Profile. A closed chain that can stand inside
a broken outline has no sure `Side::Auto`, so it is refused too.

- **The outline (#9574).** A whole DXF profile, or a picked layer, is refused
  when it has an open chain, or geometry that the chainer could not chain. The
  text names the operation, the profile, the layer, the place and the gap.
- **The statement of an open run.** 2D Contour still cuts an open chain that is
  picked by itself, or that has a row with the side Left or Right. 2D Chamfer
  refuses each open chain as before; its text now also names the gap. Laser
  Profile takes the whole drawing only, so it has no such statement: a DXF with
  an open line has no laser program until the line is out of the drawing.
- **The side (#9580).** The nesting counts closed chains only. Now
  `unsure_roles` in `camcraft-geometry` reads the broken pieces too: a closed
  chain is unsure when, from most of its points, they cover more than half of
  all directions. A plasma cut, a 2D Contour and a 2D Chamfer then refuse the
  Auto side. The way out is a repair of the drawing or an explicit side.
- **One rule for a run of short pieces** (reviews of #9572). A run between two
  free ends holds the outline open: refused, with its own place and count. A
  run at one free end, or at a joint of a kept chain, that stays within two
  join tolerances (0.020 mm) is a lost detail and no fault. A longer one is
  refused as a lost part, with its two ends.
- **The gap in the text** is the nearest free end on the same layer, not the
  other end of the same chain. With two gaps in an outline, the two differ.
- An operation that is now refused gets one more entry in its stamp, so its old
  program reads Stale and does not post. Each other stamp stays the same.

**Why.** On an open outline the tool goes along the line, half its width into
the part. An outline that branches was left out of the program. A hole of such
an outline was cut on its outside: at radius 12 for a hole of radius 10, where
8 is correct. Each of the three posted without a word.

**Considered and dropped.**

- The box of the broken outline as the test for "inside". It also holds holes
  that stand beside the outline.
- A closed line made from the open ends. It holds geometry that nobody drew,
  and four sides with four open corners do not say which ends belong together.
- All broken pieces together for each chain. The bend lines of a good sheet
  would then make its holes unsure. A chain that has a closed loop round it is
  thus tested against one linked outline at a time (free ends within 1 mm).
- A warning in place of the refusal. The program would still post.
- Each short run as a fault. It refused a good loop with a bump of 0.01 mm.

**What it changes for the user.**

- A 2D Contour of a whole drawing, or of a layer, that has an open line on
  purpose generated before. Now the user picks the line by itself. A drawing
  that has open lines only is refused in the same way.
- A good part inside a drawing frame that is open, or with dimension lines on
  three or four sides, needs an explicit side.
- A drawing that is too large for the test has no Auto side when it has a
  broken outline. The text says so.

**Known limit.** A chain that stands where the broken pieces cover half of the
directions or less still reads as sure, for example a hole beside two sides of
an outline that lost its other two.

**Cost to change later.** Small. The refusal is one call in each operation
(`operation/dxf_outline.rs`), the side is one question in `collect_chains`, and
the two tests are in `sketch_chains/faults.rs` and `sketch_chains/surround.rs`.
