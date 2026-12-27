## #9470 - A pair of parallels in a soft jaw holds the post

- **Decided:** In a vise with soft jaws at the stock, each pair of parallels
  is read against the clamping faces. The post is held when the pair
  - reaches more than 0.02 mm past the face of a soft jaw that it meets in
    height and along the jaws;
  - reaches more than 0.02 mm past a jaw of the vise;
  - runs across the jaws.

  The text names the pair, the depth and the soft jaw.
- **Why:** The real bar cannot stand in steel. It stands at a different place
  than the drawn one, and a hole that clears the drawn bar goes into the real
  one. Without soft jaws the check of the vise covers this. With them, only
  the height of the pair was read.
- **The person moves the pair.** The seat of the vise is refused with "stand
  the parallels between the jaws, along them". The word that the part hangs
  does not cover the finding.
- **A nest gives no room.** The soft jaw counts as a full block. A nest is cut
  from the top, and a pair on the floor of the vise meets the steel under it.
  A pair in a nest that is cut through the full height is held also. That is
  the safe side.
- **Considered and dropped:** An automatic move of the pair between the soft
  jaws. It changes where a bar stands without a person who looks at it, and
  #9461 changes the seat of a pair at this time.
- **Considered and dropped:** To wait for #9461. This repair changes only
  `seat_check_soft.rs`, which #9461 does not change.
- **Limits:** A block under the part is not read against the soft jaws. A pair
  counts only while its middle is between the faces of the vise's own jaws
  (`shims::between`).
- **Cost to change later:** Low. It is one function, `out_of_place`, and one
  test file, `parallels_in_soft_jaw.rs`.
