## #9864 - The posts for a rotary table refuse a tilt that the head makes

**What was decided.**

- One rule and one text, `headTilt` in `crates/post/src/post/head_tilt.rs`, in the prelude of each script. It refuses a tilted move when the machine says that the rotary of the tilt is in the head (`machine.rotaries[i].turnsPart === false`). The text names the angles, the operation, the machine, the axis and the post, and the posts for a tilting head (Fanuc, Doosan DNM).
- Seven posts call it. Haas, Tormach PathPilot and LinuxCNC wrote the program of a table (LinuxCNC only on a machine whose one rotary is an A in the head). Grbl 1.1, FluidNC, grblHAL and Mach4 refused already, for a different reason; they now refuse by this rule also. The coordinator asked for this in the issue.
- A B in the head refuses only a tilt that no A about X reaches. So a machine with a table A and a head B still posts its A tilts, which are correct.
- On their own 4-axis model, Grbl 1.1 and FluidNC keep their text "it does not turn the part": it is the same rule, and tests pin it.
- An unstated `turnsPart` (a job from before #804) keeps the behaviour that it had.
- The tests of the app are in `crates/app/tests/posting_rotaries_first.rs`, with a tilted Slot, and not in `first_traverse_posed.rs` with a 2D Pocket as the issue says.

**Why.**

- These posts turn the positions with the part. When the head tilts, the part stands still, so each X, Y and Z is in the wrong place, and the program posted with no warning.
- One helper keeps the rule and the words the same in seven scripts.
- `posting_rotaries_first.rs` has the order tests of the same two posts on their table machines, which are the controls that the issue names. `first_traverse_posed.rs` is near the 400-line limit. The defect is in the pose of the section, so the kind of the operation does not change it.

**Dropped.**

- To write the positions of a part that stands still. These posts have no output for a tilting head (tool length along the tilted axis, pivot distance), so it is a new function and not a repair.
- A refusal for `turnsPart !== true`. It also refuses each old job that does not state the value, on a table machine that posts correctly.
- A refusal of each tilt on a machine that has any rotary in the head. It refuses the correct A tilts of a table A beside a head B.
- A clause in the program gate of the app, where #9849 asks if the work zero is on the rotary line. The gate does not know which positions a script writes, and a user script can support a tilting head. The two changes have no file in common.

**Cost to change.**

- Small and local: one helper, and one call in each of the seven scripts.
