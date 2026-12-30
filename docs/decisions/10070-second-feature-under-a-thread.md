## #10070 - The thread of one feature does not excuse the cut in a second one

**Decided.** The wall that a paired tap drill may cut is read as features. The
pieces of the wall that meet in Z are one feature. A gap between two pieces
makes two. Each feature that the drill cuts must have the thread. If one has
no thread, the simulation gives no credit on that axis, and the generation
verdict of the drill gives no allowance. The post is then refused.

**Why.** The pair had the axis and the walls of a hole, but no depth. Two ears
on one axis read as one hole. The drill cut the lower ear too wide, and the
program posted with 0 gouge cells.

**What is a feature with the thread.** The thread goes into it by one pitch or
more, or through all of a thinner one. The depth of the thread is the bottom of
its operation, else the floor of its hole.
- The run-out past a through hole does not count. It can touch the next ear,
  but it makes no thread there.
- A tap has no upper limit: it cuts all that it goes through. A thread mill
  starts at the top of its hole.
- A blind hole that is drilled deeper than its thread is one feature. That job
  posts as before. So the limit is the end of the wall, and not the end of the
  thread.
- The point of the drill can go into the hole of the next ear. The ear counts
  only where the drill is wider than the wall.

**The depth of the thread is in the stamp of the drill.** A change of that depth
makes the drill Stale. Without it, a shorter tap leaves the old verdict.

**Costs.**
- A hole at D1 that a larger room or a cross bore cuts in two is two features.
  If the thread ends above the room, and the drill goes on into the lower part,
  the job is refused. The remedy: draw the lower part at the size of the drill,
  or cut the thread in it.
- The pair reads the threads of the setup of the drill, as before. If the lower
  ear gets its thread in a different setup, the drill of the first setup is
  refused. The remedy is a drill operation for each ear.
- A break-through that the operation of the thread states is not in the depth of
  the thread, also where it goes into the next ear. That drill is refused. The
  remedy is a bottom in the lower ear.

**Limit that stays.** Two plates of one body that touch, with holes at D1 on one
axis, are one feature: no gap shows that the second plate has no thread. The
verdict of the drill reads the bodies of the part, the kept parts and the parts
beside it as separate sets. Two plates in different sets are two features there,
which is the stricter reading.

**Dropped.**
- To end the credit at the end of the thread: this refuses each blind hole that
  is drilled deeper than its thread.
- To give each feature its own credit in the column verdict: a column has one
  height, and the upper ear hides the lower one. The refusal of the credit on
  the axis needs no second model.

**Cost to change.** Low: one reading in the sim crate, and the depth of the
thread in the pairing file. No file format changes.
