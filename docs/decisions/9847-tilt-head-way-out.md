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
  is not held for the stock by this law. It stands where the program cut before,
  and the laws of the path judge that place. They also hold it where stock stands
  **over** the tool, so that the way up goes through a roof. Two such jobs were
  run, and this law alone lets each of them go:

  | Job | Last position | Held by |
  |---|---|---|
  | 3+2 slot at B90 in the floor of a side slot, stock over it, clearance inside of the first slot | in the slot, 90 degrees | `first_traverse_low` and `rapid_in_stock` |
  | The same, clearance out of the stock | beside the stock, the way up is clear | `rapid_in_stock` |
  | Rotary Parallel over the upper side of a bar in a wide block, clearance in Z and no clearance radius | beside the bar in the block, under its top, 67 degrees | `rapid_in_stock` |

  `first_traverse_low` reads the clearance of a 3+2 plane against the highest
  point of the stock along the tool. `rapid_in_stock` reads the rapids that go to
  and from the clearance. A rotary clearance radius inside of the stock is refused
  when it is set. The tests `stock_over_a_side_slot_is_held_by_the_laws_of_the_path`
  and `a_rotary_pass_that_ends_in_a_wide_block_is_held_by_the_laws_of_the_path` pin
  the laws by name, so a change that takes one of them away is seen.
- What cannot be read holds the post as "cannot be judged". The text does not ask
  for a larger clearance height, which does not help. It has two forms: what the
  rotaries of the machine turn is not known (load the machine again, or correct
  its file), and the tool or a shape cannot be read (check them).

**Why.** The retract is written by the post, so no law of the path saw it. In
the job of the issue the tool goes 4.7 mm into the part, and `verify` said ok.

**Considered and dropped**

- A change of the posts (first out along the tool, then up). It changes posted
  programs, so it is a second step with its own issue.
- A read of the angle alone ("past 90 degrees is refused"). It refuses jobs that
  are clear, for example the job of the issue with a clearance 15 mm over the
  stock.
- The stock grid of the program ahead also for a tool at 90 degrees or less that
  stands in the uncut stock. The grid keeps the stock over a side slot, so it holds
  these jobs too, but no job was found that needs it, and it is one more way to
  hold a job that is clear.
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
