## #9309 - The middle of a full-circle helix that starts at the gauge line

- **Choice:** `settle` in the check lowers the middle point by half of the tool
  length, where only the start of the turn is a place of the spindle nose. The
  middle is then between the two tips.
- **Why:** the reader has the two Z numbers but not the tool length. The check
  has the length, and it already lowers the two ends there.
- **How the pair is found:** two moves of one line, both arcs in XY with one
  centre and one direction, that close the circle. One block makes no other
  such pair.
- **Dropped:** a NOT JUDGED line for the move. The two ends are known, so the
  middle is known too.
- **Not in this change:** a full circle in G18 or G19 that starts at such a
  place. Z is in the plane of that circle, so its two tips are not one point.
