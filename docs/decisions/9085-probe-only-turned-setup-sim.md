## #9085 - Align `part_facets` setup selection with `carry::step_setups`

### What was decided
`crates/app/src/stock_sim.rs::part_facets` now collects two setup lists across
unsuppressed operations: the setups of cutting operations (`cut_of != Cut::Nothing`,
covering both `Cut::Counted` and `Cut::NotCounted`) and the setups of all
unsuppressed operations, plus whether any unsuppressed operation is `Cut::Counted`.
When at least one `Cut::Counted` operation exists (matching `plan_ops` being
non-empty), `part_facets` inspects only `cutting_setups`; when no `Cut::Counted`
operation exists (for example, probe-only or probe plus turned plasma torch), it
falls back to all unsuppressed operation setups.

### Why
When `Setup1` cuts and a differently aligned `Setup2` contains only a touch probe
(`Cut::Nothing`), `carry::walk` enters only `Setup1` (`walked.spanned == false`)
and `simulate_program` delegates to `part_facets`. Previously, `part_facets` counted
`Setup2`'s probe, saw two differently aligned setups, and refused to judge `Setup1`'s
cuts against the part—turning a potential `Setup1` gouge into a non-blocking
`"did not judge"` post note. The same refusal also affected `stock_play::PlaySeed::gather`
(`judged = true`) and `stock_view::display_target` (making the field view unjudged).
Keeping `Cut::NotCounted` (such as a plasma torch, wire, or waterjet) in
`cutting_setups` ensures no `"not judged"` line is lost against `main` on the setup
sheet, Checks card, or field view when a turned setup holds an unsimulated cut,
and gating `cutting_setups` on `Cut::Counted` preserves the same `"spans setups"`
refusal in `field_view` and judged `PlaySeed` when an empty-plan program combines
a probe with a turned unsimulated cut.

### What was considered and dropped
- Changing `simulate_program` alone (calling `parts_facets_in(world, walked.frame.as_deref())`
  when `!walked.spanned`): dropped because `stock_play::PlaySeed::gather` and
  `stock_view::display_target` both call `part_facets` directly and would remain
  broken for this document.
- Unconditionally ignoring `Cut::Nothing` in `part_facets`: dropped because a
  probe-only program across two differently aligned setups (`planned.is_empty()`)
  is walked across both setups by `step_setups`, while `stock_view` and `stock_play`
  draw only one setup's block and still need `part_facets` to detect the frame mismatch.

### Cost to change later
Localized to `part_facets` in `crates/app/src/stock_sim.rs`; reversing or extending
it affects only `part_facets` and its three callers (`stock_sim.rs`, `stock_play.rs`,
`stock_view.rs`).
