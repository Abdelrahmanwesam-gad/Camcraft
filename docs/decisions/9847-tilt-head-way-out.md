## #9847 - the posted way out of a tilted head holds the post

**What was decided** (the order is in the comment of `sarge-coordinator` on
#9847: hold first, by name)

- After an operation the posts send Z home while the head still has the angle
  of the operation. The law `operation::tilted_retract` moves the whole tool
  straight up from the last position of each operation that leans, against the
  part, the stock that stands and the fixtures. What it meets is a
  `Warning::TiltedRetract`, which holds the post.
- **Each operation is read, not only the last one.** The Fanuc post writes the
  retract between each two operations.
- **The law reads the way up, not the words of one post.** Fanuc and Doosan DNM
  go straight up in Z with `G28` and with `G53`, and so does each other shipped
  post that turns a head back. The one exception is the shipped Heidenhain
  Klartext post, which goes back along the tool. It is known by its digest, as
  the first traverse law knows it.
- **The finding is live.** It is never kept with the path. So an undo, a loaded
  file and a path from before this law are read as a new path is.
- **Only a stated table clears a machine.** A machine whose tilting rotaries all
  turn the part is not read: Z goes along the tool there. A rotary that states
  nothing is read as a head (as in #9702). With a table and a head together, up
  is turned by the last posted angle of the table
  (`fixture_table_head::up_at_end`).
- **The stock is first the uncut stock.** If the way up meets it, the stock grid
  of the program ahead can clear it. A grid that cannot be read clears nothing.
- **A tool that points down or to the side and stands in the uncut stock already**
  is not held for the stock. It stands where the program cut before, and the
  laws of the path judge that place.
- What cannot be read (the pose of the machine, a shape, the tool) holds the
  post as "cannot be judged".

**Why.** The retract is written by the post, so no law of the path saw it. In
the job of the issue the tool goes 4.7 mm into the part, and `verify` said ok.

**Considered and dropped**

- A change of the posts (first out along the tool, then up). It changes posted
  programs, so it is a second step with its own issue.
- A read of the angle alone ("past 90 degrees is refused"). It refuses jobs that
  are clear, for example the job of the issue with a clearance 15 mm over the
  stock.
- A finding that is made at Generate and kept with the path. A saved path would
  then go round it.

**Limits**

- The spindle nose is read against the fixtures only, not against the part.
- A mill-turn machine is not read.
- The cut of the operation itself does not clear its stock, and a member of a
  pattern folder is read against the uncut stock. The two can hold a job that is
  clear. A larger clearance height posts it.
- The way up is read as a straight move of Z only, as the posted words say.

**Cost to change later:** low. The law is one module and one call. A post with a
safe way out needs one more exemption beside the Klartext one.
