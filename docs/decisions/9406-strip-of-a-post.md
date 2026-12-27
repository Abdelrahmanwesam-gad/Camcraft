## #9406, #9415 - A facet of a carried model is halved until air is proved

**What was decided.** The read of #9373 asked one or a few points in each grid cell
of a facet. A strip that a cut leaves (#9406) and a post with a sloped top (#9415)
could stand between those points, and a low rapid through them posted. Now a facet
that stands out of the box is halved until each part

- is proved empty by the record of the stock (`Body::classify_region`), or
- has a point that stands, which puts it in the box, or
- is 1/16 of a grid cell wide.

One path does this for level and sloped facets, with and without a turn, and in a
pattern folder. No part is left out because a column covers it.

**What was dropped.**

- To ask the corners also when the middle was cut away (the repair in #9406), and to
  leave a cell out only below a level facet (the repair in #9415). They close the jobs
  of the two issues. A strip between two slots touches no corner and no middle, so it
  would still post.
- To count a part as metal when no proof is found. Two slots that end on one line, and
  each cutter that is not flat, give no proof where all metal is gone. A clear job
  would be refused.

**Limits.**

- A strip under about 1/32 of a grid cell (0.02 mm for a 12 mm cutter) can be missed.
- One read asks at most 20,000 parts that are smaller than a cell. After that it asks
  whole cells only: the corners and the middle of each. That can occur where many
  parts have no proof, for example a large top that a ball mill cut away. A thin strip
  there can be missed.
- The limits of #9373 on a turn that is no quarter turn and on an open mesh stay.

**What it costs.** Debug build, one read: 0.3 s for a flat top of 108,536 facets that
was faced away, 1.2 s for the same top with the proof switched off, and 0.6 s for an
80 x 80 mm top after a turn of 30 degrees. The answer is kept, as before. Each stored
path that takes a model from an earlier setup reads out of date one time.

**To change it later.** `LEAST` and `FINE` in `rest::across::round_rim::unseen` set
the two limits.
