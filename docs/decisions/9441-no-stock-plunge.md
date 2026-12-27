## #9441 - 2D Pocket and 2D Offset with no declared stock: the feed plunge into part metal above Top of Part

**What was decided.**

- The refusal lives on the verify side: law (d4) (`sim::verify::thin_stock`)
  reads the part's own facets when the setup declares no stock and the
  model is the source. The issue accepts each of "refused by name" and
  "not made"; the verify-side refusal is the smaller change and reuses
  the #7469 / #5681 machinery - `Warning::CenterCutPlunge` names the
  move and holds the post.
- What the tree does today (measured on this branch, 2026-12-27): for
  the issue's own world - no stock, a tool that is not centre-cutting,
  the model as the source, a whole-model pocket, entry Plunge -
  generation succeeds with empty warnings, because the planner never
  makes the raw feed descent: with no stock the footprint is None,
  `over_stock` is true everywhere, and `plan_core` substitutes the
  axial entry descent with a helix (arcs) or a ramp (diagonal), and
  the law reads neither. The issue's requirement "refused by name, or
  not made" is therefore met on this tree by "not made". The (d4)
  reading is the backstop for the paths that do emit a raw axial
  descent: the second dive (`link_at_depth`, `descent_dive.rs`), a
  planner that lets the entry through (the open #9244 changes
  `levels.rs`, which holds the `over_stock` computation), and future
  trees. There the reading refuses by name.
- Upright arm (generate.rs): `thin_stock` is
  `judged_stock.or_else(stock source -> material facets)` and now also
  `.or_else(no declared stock && the source is not the stock -> the
  part's facets, missed: None)`. With `missed: None` a rapid reads
  nothing and only a feed descent reads the whole footprint: the
  band-transition rapids stay unread, which matches the regenerated
  pocket #7469 posted. The upright arm keeps its existing acquittal
  machinery (`acquit_dives`, `acquit_plunges_in_proved_holes`), so a
  job with a cutting program ahead is judged against what that program
  left standing, as before.
- Tilted arm: the plane's verify runs no prior grid and no acquittal -
  the `prior_reread` acquittals walk the upright branch only - so the
  part mesh still shows metal an operation ahead cut away. Reading it
  would refuse a correct job, the worst failure. The reading therefore
  runs only when nothing is staged ahead:
  `judged_stock.is_none() && src != Stock && !verify_prior.has_ahead()
  && proved_plunge_holes.is_empty()`. A multi-operation job, a job with
  proved holes ahead, or a job with declared stock on a tilted plane
  stays uncovered - the status quo.
- "It is not silent": a tilted job whose check is scoped out (a cutting
  program or a proved hole stands ahead) carries a path note saying the
  thin-stock plunge check did not run on this plane and why, instead of
  passing without a verdict. The note's condition is the reading's
  condition negated inside the same guard.
- Salt: `stamp_9441` salts the stamp of the seven area kinds under a
  tool that is not centre-cutting when no stock is declared
  (`effective_stock_entity` without the `CopiedStock` mark - exact for
  the fix's firing condition, and it does not churn a carried-stock
  setup whose origin declares stock). A pocket cache saved before this
  fix loads Stale and refuses to post until it regenerates.

**Why.** The issue's own reading of main: `plunge_law::into_solid`
reads solid only below the given material top, and with no stock the
material top is Top of Part, so the metal above Top of Part is
invisible to the generator's plunge law; `thin_stock`'s law (d4)
returned when the context had no stock; and generate.rs gave a stock
only if the setup had one. The job fed straight through the metal and
posted with no warning - a silent wrong answer under the Prime
Directive. The part's own facets are the metal the tool actually meets,
so the law reads them and refuses by name.

**Considered and dropped.**

- Generator-side avoidance (the entry not feeding into the metal): a
  larger change to the planner and the entry ladder, and the issue
  accepts the verify-side refusal. Dropped.
- Reading the part facets on the tilted arm unconditionally: the plane
  cannot acquit a conviction against an operation ahead, so a second
  operation's plunge into metal the first cut away would be refused by
  name. A false refusal of a correct job is the worst failure; the
  scoping above is the price of running the check at all on a tilted
  plane. Dropped.
- `has_declared_stock` as the salt predicate: it reads only the setup's
  own stock entity, so a carried-stock setup whose origin declares
  stock would churn its stamps without the fix firing. Dropped for
  `effective_stock_entity` plus the `CopiedStock` check.
- Pinning a `CenterCutPlunge` conviction in the app tests: on this tree
  the planner does not make the feed descent for the issue's world, so
  no conviction arises end to end and a presence assertion would pin a
  move the tree never emits. The app pins hold the tree's end-to-end
  guarantee instead - the straight feed into the band above Top of
  Part is not made, and the post carries no refusal
  (`a_feed_plunge_into_part_metal_above_top_of_part_is_not_made`) -
  and the sim test
  (`a_feed_plunge_over_a_hole_reads_air_and_over_metal_convicts`)
  pins the conviction mechanism directly on hand-built moves: over
  the hole the feed reads air and passes, over the metal it convicts
  `CenterCutPlunge` and blocks the post.

**Limits and follow-ups.**

- The declared-stock twin uses the issue's exact fixture: the part is
  a 30 x 22 x 15 block with a 7 x 8 through-hole (a closed tube mesh
  built from a `Region`, wound as `nest.rs`'s extrude), and the stock
  is the issue's 30 x 22 x 15 block of the same outline. The pocket
  region is then the stock minus the part section: the 7 x 8 hole
  column, which the 6 mm tool fits, and the issue measured that job
  posts. The no-stock pins stay on the solid block: the (d4) reading
  and the planner substitution do not depend on the fixture, and the
  solid block is the simplest world that shows the no-stock plunge. A
  solid part cannot carry the issue's same-outline stock (the
  whole-model validator refuses: the part fills the whole stock
  outline), and a larger stock (60 x 50) leaves a 15 mm frame whose
  innermost ring does not reach the part wall - the uncut sliver there
  is stock metal, and the thin-stock law (#7469's, which #9441 leaves
  as it was) correctly convicts a raw second plunge into it, so that
  job must not post and is not the twin.
- The tilted pin runs at the generate level: no machine is loaded (the
  issue's tilted plane names `tilthead.mch`). The pin asserts the
  tilted job generates, makes moves, and carries no `CenterCutPlunge`
  refusal.
- Tilted with declared stock stays uncovered (the second effect of the
  issue, with a stock, is #9159's ground and posts there). A tilted
  multi-operation or proved-hole job gets the note, not a verdict;
  covering it needs the plane's verify to read a prior grid.
- The issue's second effect (centre-cutting tool, Blend on, Ramp: a
  straight feed through metal above Top of Part with no note) is not a
  requirement and is not pinned here.
- #9244 overlap: this issue was found while pre-reading #9244. #9244
  is open (conflicts, needs-rework) and changes generate.rs,
  descent_dive.rs and levels.rs. The overlap is small - the thin-stock
  wiring lines of generate.rs - but the two branches must not both
  move them without reading each other.

**Cost to change later.** Low to medium: the reading stands in two
places (the upright context's `thin_stock` expression and the tilted
arm's conditional plus the note). Widening the tilted reading to
multi-operation jobs means giving the plane's verify a prior grid to
acquit against, and the note's condition must move with the reading's
condition.