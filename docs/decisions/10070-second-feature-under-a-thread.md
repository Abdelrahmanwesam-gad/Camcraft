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
more, or through all of a thinner one, or the feature is the hole that the
thread starts in: the first wall under the mouth, one pitch (a chamfer) under it
at most. The depth of the thread is the bottom of its operation, else the floor
of its hole.
- The run-out past a through hole does not count. It can touch the next ear,
  but it makes no thread there.
- A tap has no upper limit: it cuts all that it goes through. A thread mill
  starts at the top of its hole.
- A blind hole that is drilled deeper than its thread is one feature. That job
  posts as before. So the limit is the end of the wall, and not the end of the
  thread.
- A thread that is less than one pitch deep is a thread of its own hole. The
  test `mcp::thread_shallow` posts a thread that is 1 mm deep at a pitch of
  1.25. Without this rule, 91 of 1,500 random jobs were refused that `main`
  posts and that are correct.
- The first wall under the mouth is searched in all the walls that the drill
  cuts, straight and drafted together. With two lists, a thin drafted ear was
  not seen above a straight one, and its short thread excused the cut in the
  ear under it.
- The point of the drill can go into the hole of the next ear. The ear counts
  only where the drill is wider than the wall.

**A drafted wall is a feature too.** A steep facet that is only partly at the
wall of a thread was read by neither rule: one asks for all its vertices at D1,
the other for none. It is a piece of its own now, where the drill cuts it, and
also when it has no vertex at D1. The pieces that meet are one feature, and a
thread must go into it. A piece needs no thread where the hole only gets wider
from a feature with the thread (a relief, a fillet): the drill cuts less there
than at D1. This counts most where the simulation does not judge the program (a
3+2 operation in the setup): then the verdict of the drill is the only one.

**The depth of the thread is in the stamp of the drill.** A change of that depth
makes the drill Stale. Without it, a shorter tap leaves the old verdict. The
drill is asked again also where the answer stays the same, as for each other
input of a stamp. Two `mcp` tests changed the depth and generated only the
thread again. They generate the drill too now, and each assertion stays.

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
- A thread that ends in a drafted ear must go one pitch into the part of the
  wall that the drill cuts, and not only into the ear.
- A hole that gets narrower than D1 under its thread needs the thread there: the
  drill cuts more than at D1.
- A thread of less than one pitch under a counterbore, or under a countersink
  that is deeper than one pitch, is refused. The entry of a stepped hole is at
  the top of the counterbore, so the wall at D1 is more than one pitch under it.
  The remedy is a thread of one pitch or more.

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
- To stamp the answer (which features have the thread) in place of the depth:
  each read of the status would then scan the model.
- To ask each facet that is partly at D1 for its own thread, with no exception:
  this refuses a steep relief under a thread.

**Cost to change.** Low: one reading in the sim crate, and the depth of the
thread in the pairing file. No file format changes.
