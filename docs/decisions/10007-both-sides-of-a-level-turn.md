## #10007 - A half turn between two Y walls is read past each side in X

**What was decided.**

- A rapid that turns the tool from A -90 to A 90 is read on three more ways (`rapid_stack_lean_turn::ways_about_x`): B held at 90 (past each side in X), and the letters of the poses themselves with A the other way round. The canonical way and the two with B held at 0 (over the tip and under it, #9729) are read as before.
- Where the rounding of the two axes has opposite signs, B makes a half turn together with A, and each letter can go either way round. Then a fourth way is read too: A and B both the other way round. So all four combinations are read.
- The ways past the sides are read for each such turn, also where the X of the axis is exactly 0. There a program has B0, and on a machine with an A and a B the tool goes over the tip or under it only.
- The condition is the A of the two poses: 90 or -90, to 0.001 degrees. Off A 90 the letter B says where the axis is, and the ways of #9729 are complete.
- No new salt: the bytes that #9823 put into `stamp_9729.rs` are not on `main` before this change, so one salt covers the two. A saved path reads `Stale` one time.
- The limit of `IN_PLANE` is for each pose, and `HALF_TURN` is for the sum of the two. So a pair with an X of 0 and of 9e-6 is read one way only, although its A turns by 179.9995 degrees. This stays.

**Why.**

- At A 90 the letter B does not move the axis. The sign of a rounding error in X makes it 90, -90 or 0, and the canonical turn then went past one side in X, past the other one, or past none. A wall was named or not named by that sign.
- An X of 0 is one more value of the same rounding, and a machine that turns the part or the head about Z goes from wall to wall past a side at each X. The issue asks for the two walls at 0 too.

- With a Z of 1e-9 on one wall and -1e-9 on the other, B goes from 0 to 180. Without the fourth way, the sign of Z decided which one of four columns of stock beside the turn was not named.

**Dropped.**

- Only the letters of the poses with A the other way round (the trial of the pre-read): with X at 0 or with a Z of the same size as X, a wall at one side stays silent.
- The same for a turn between two X walls (B 90 to B -90): there B turns the axis, and the letters say which ways there are.

**What the tests can not show.**

- The issue asks for a job that posts with the wall out of reach. No job that turns from wall to wall posts today: law (c3) reads the turn on the plunge after the rapid (pinned since #9056). The test shows that this one finding is left and that the turn is not named.

**Cost to change.**

- Small: one function. A turn of this kind takes about twice the time to read.
