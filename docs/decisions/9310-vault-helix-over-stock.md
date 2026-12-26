## #9310 - Circular: a vault helix under stock over Top Z drops one stepdown for each turn

**What was decided.** For a Circular vault with Pass start Outside and stock over
its Top Z, each turn of a helix drops at most one stepdown. A pitch under that
stays as it is. A typed pitch or helix angle over it is held, and a note on the
operation says so. Each other Circular job keeps its helix.

**Why.** Without a typed pitch, a helix drops one helix diameter for each turn.
The levels of the stock over Top Z and the levels of the bowl are two ladders
with different steps. So two helixes on the same circle have different slopes,
and a steep turn over a flat one cuts its own drop. With a 3 mm stepdown, 3 mm
of stock over Top Z and helix radius 4, the cut was 4.23 mm deep, and the job
posted with status Ok.

**What was measured.** 3200 random vault jobs in a solid block, 2000 of them with
stock over Top Z, on a height map of 0.25 mm. "Deep" is more than one stepdown.

| Jobs | Deep before | Deep after | Good, now refused | Refused, now good |
|---|---|---|---|---|
| Outside, stock over Top Z | 87 (up to 1.76 stepdowns) | 0 (72 good, 15 refused) | 75 | 28 |
| Inside, stock over Top Z | 0 | not changed | - | - |
| 240 Outside jobs with round numbers | 84 | 0 (70 good, 14 refused) | 22 | 3 |

**The cost.** Some correct jobs are refused now. A helix with more turns shares
more depth with the helix of the ring around it, and the crossing check refuses
that by name ("crosses the descent of an earlier ring"). A refusal is visible,
and a smaller helix radius or a Plunge entry gives a path. The deep cut was not
visible.

**The measure.** The table of the issue removed material 0.07 mm inside the tool
radius. A cell that only the edge of the tool touched then kept its full height,
and the next ring counted it as one deep bite. The pins remove material with the
full tool radius, and count a bite only 0.07 mm inside it.

**The jobs of the issue, in the application.**

| Radius | Stepdown | Before | After |
|---|---|---|---|
| 11.061 | 0.980 | 1.504 mm, posts | refused by name |
| 18.409, Clearance and Retract | 1.654 | one stepdown, posts | one stepdown, posts |
| 12.821 | 2.244 | refused by name | one stepdown, posts |

The fourth job of the issue has no recorded inputs.

**Dropped.**

- The limit for Pass start Inside too. No job there was deep, and the limit
  refused 69 correct jobs (57 refused jobs became good).
- The limit for jobs without stock over Top Z. 30 such Outside jobs are deep, and
  the limit repairs them (24 good, 6 refused). They are issue #9269, which has
  its own claim.
- One common ladder for the stock and the bowl. It moves the levels of each vault
  under such stock, also with a Plunge entry.
- To refuse each job with a deep turn. Most of them have a correct path.

**Saved projects.** The scoped salt `stamp_9310` takes each vault with Pass start
Outside that can fly a helix. The stock over Top Z is not in the parameters, so a
job without such stock reads Stale once too, and its new path is the same.

**Cost to change later.** Low: `helix_drop` in `circular_levels.rs` is the scope.
