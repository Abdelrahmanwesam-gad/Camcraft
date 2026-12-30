## #10211 - A fixture that rides the part, on a record that leaves open which rotary turns the part

**What was decided.** A machine has an A and a B rotary, and its record does not
state for one of them, or for the two, whether it turns the part (`turnsPart`).
A job with a fixture that rides the part is then refused by name when the
reading of the fixture depends on what is missing:

- **A move uses the two letters**, at one end or from one end to the other. The
  letters have B outside. If the real machine has A outside, the turn goes a
  different way.
- **A rotary that can be a table turns 180 degrees or more**, and its control
  can take it round the other way (the rule of #9841 and #9929).

The text is that of a fixture that stands still: "states for one rotary of its
A/B pair whether it turns the part, and not for A - load the machine again".

**A turn of one rotary alone keeps its verdict.** This is the second test of the
issue. The tool goes the same way round the part on each chain that the record can
be, so the letters are right. A jaw on that way is found, and a job with a jaw
beside it posts, as before. A fixture that stands still is refused for each lean:
its place does depend on what the rotary turns. So the two refusals are not
equal, and the reason is not the same.

**A record that states nothing for the two** (a project saved before #804) gets
the same rule. A 3+2 job that holds one tilt of one letter posts as before.

**The rule for the class.** Each law for riding steel that gets nothing from
`table_and_head`, and what it does now:

| Law | Before | Now |
|---|---|---|
| `fixture_posted_turn::readable`, the pose and the turn of the two rotaries | asked only for an A table under a B head | asked for each A/B pair: an open record as above |
| the same, for two tables or two heads whose lines the solver cannot read | the letters, no message | refused where the two letters are used and the record does not state B outside. For a post that writes A alone, each pair, with the test of #9934 |
| `fixture_table_head::riding_hits`, the other way round of a table (#9929) | nothing read, no message | the same function. `readable` refuses an open record before it |
| `pole_swing::of`, the way of the joints | the letters where the nest is not stated | no change. An open record is refused before the reading counts. Two tables or two heads with their lines and no stated order are #10157 (PR #10204) |
| the clearance report | a distance along the letters, and it can pass | the row says that the jaw is not judged, with the text of the gate. This is so for the refusals of #9934 too |
| `other_way_note` | no note | no change: an open record has no strike of the other way to explain |
| `up_at_end`, the way out of a tilt | refuses a half stated pair; reads a pair that states nothing as a head (#9847) | no change |
| `a_head_over_b_table` | steel that stands still only | no change |
| the warnings at generation | the letters, for each machine | no change: the post gate decides |

**No stamp changes.** The post gate, the pattern copies, the clearance report and
`get_fixture_findings` calculate this verdict each time from the machine and the
path. No saved verdict has it. An operation that is saved with no warning is
refused at the next post.

**Random run.** A judge with its own kinematics, 60,000 open records (full
records with fields taken out): 18,318 strikes named, 38,575 jobs refused by
name (7,235 of them have no strike), 3,107 clear, and 0 strikes that pass with
no message. 60,000 full records and 60,000 records with one rotary: 0 refused, 0
strikes that pass. The tests keep 3,000 jobs of each kind. With the laws before
this change, those 3,000 open records let 98 strikes pass.

**Considered and dropped.**

- To refuse each lean, as for a fixture that stands still. It is one line, and it
  holds right jobs: each 3+2 job on an old record with a vice on the table.
- To judge the job on each chain that the record can be, and to refuse only when
  the verdicts differ (as #9833 does for a lone rotary). With a rotary that states
  no line, the program itself is wrong on one of the chains (#10196). A clear jaw
  would let it pass.
- To take the chain from `parent` when `turnsPart` is missing. The solver of the
  post does not do it, and to load the machine again gives the two.

**Limits that stay.**

- Two tables that turn the part and can wrap are not read on their other way, also
  with a full record (#9929 reads a table under a head only).
- A turn of one rotary about a line that is not X or Y is not refused here (#9934).
- The index swing law does not judge a rotary that does not state `turnsPart`. The
  note at the load of the project says so (#813).
- The laws of the part itself (`part_pole_b`) read an open record by the letters.

**Cost to change later.** Low: `fixture_posted_turn` (app), and one call in
`fixture_clearance_gate`. No stored field and no file format changes.
