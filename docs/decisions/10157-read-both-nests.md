## #10157 - A pair of rotaries with no stated nest is read on both ways

**Decided.** Where a machine has an A and a B pair and states no nest (no
parent on either rotary), a turn between two poses with different letters is
read on both ways: the chain with A outside, and the letters. A wall on
either way holds the post. A turn that is clear on both ways posts as before.

- `JointTrack::both_nests` gives the two forced tracks. A forced nest is a
  reading, not a statement: each track keeps the machine's own rotaries
  (name, direction, travel, table_rh, multi_turn) and sets only the nest
  fields, so that `tilt_nest` reads the way that track names.
- The letters track reproduces today's unstated reading exactly: each pose
  solves to the letters, and `axis_at` gives `letters_axis`. The chain track
  emits the piece on the chain way (`chain_axis`), and the laws read the
  piece where the old check dropped the move silently.
- The silent drop is gone: a mid-turn pose with two letters solves under
  each forced track, so both ways reach every pose of the turn.
- A trunnion mirror that states no `turnsPart` is refused by name through
  the engine door (`states no turnsPart`). The pass cannot read whether a
  rotary turns the part or the head, and a silent guess would post the
  program on the wrong way. Machines from `parse_mch` always state it, so
  the shipped machines and raw `.mch` files never reach the refusal.
- The pins: a pair with no stated nest and a wall on the chain way is held;
  the same pair with no wall near either way posts as before; a job with one
  rotary or a stated nest asks nothing new; and every shipped machine file
  with an A and B pair states the nest, with a row that names the files that
  do not.

**Why both ways and not one finding.** The gate holds the post when its
`problems` list is not empty. A named finding "cannot be checked: the
machine does not state which rotary carries the other" would then hold every
job on such a machine, also the turns that are clear on both ways. The issue
test "the same pair, no wall near one of the two ways -> posts as before"
then fails. Reading both ways satisfies both tests: a wall on either way is
held (the safe reading, and the stricter of the two), and a clear turn is
not held. The issue allows either course ("the two ways are read, or the
finding says ..."), and this is the one that does not block right jobs.

**Considered and dropped.**

- The named-finding route (route b): `pole_swing::of` returns a
  `Result` and the finding names the missing statement. Dropped because the
  gate semantics above hold every unstated-nest job, and because the
  signature change touches four caller files
  (`fixture_pole_b.rs`, `part_pole_b.rs`, `fixture_clearance_gate.rs`,
  `posting.rs`). Route (a) keeps the `Option` signature and all four callers.
- A change to the solver (`cl/tilt_chain.rs`): the `Unstated` arm that
  refuses a two-letter pose stays as it is. A forced track never reads as
  `Unstated`, so the solver sees only stated nests, as before.

**The refusal text and the old post-script test.** The config-layer refusal
preempts the old post-script refusal (`head_tilt`'s `turnUnstated`) on the
simultaneous 5-axis path, so its text carries the field name
(`states no turnsPart`, the #10157 pin) and the plain meaning the post
script gave in #9864 (`does not state whether its rotary X turns the part
or tilts the head`). The #10157 pin and the older `head_a_refused`
sim-path test stay green with no test edited. **Dropped:** editing
`head_a_refused.rs` to expect only the new text, which would change a pin
of an older #9864-era test. The index/turned path never calls `ac_trunnion`,
so its ask (the JS `turnUnstated` text) and the `mach4_trunnion`
unstated-rotary warning (a different machine path) are unchanged.

**Cost to change later.** Small: `both_nests` in
`crates/post/src/machine/tilt_chain.rs`, the read loop in
`crates/app/src/pole_swing.rs`, and the `turnsPart` refusal in
`crates/post/src/post/trunnion_config.rs`. The pins are the three tests in
`fixture_pole_b_joints_tests.rs` and the two trunnion tests in
`script_rotary`.