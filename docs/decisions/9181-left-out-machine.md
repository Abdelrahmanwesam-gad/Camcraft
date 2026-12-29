## #9181 - A setup that cuts nothing is not a stop

**Decided:** A setup that cuts nothing is not a stop of the rest chain. The chain leaves it out before it asks any boundary (`chain_of_with`). The stock walk (`setup_stock::carry_refusal`, `walk_carried_origin`) skips that setup only when its machine differs from the setup that takes the stock, so the next setup takes the block from the earlier setup that did cut and the other machine is not named. A same-machine setup that cuts nothing still stops the walk, so a turn and an old copy stay as they are. A setup with a cut on record, or a step of the program sim, still refuses a carry onto a different machine. This lifts the refusal that #9143 kept by asking every boundary first.

**Why:** Setup2 on a Tormach 770M holds only a suppressed Face. Setup1, on the first machine, faces the 40 mm block to 39.5. Setup4, back on the first machine, faces to 38.5. On `main` (`5290527ab8`) generation refuses: the stock cannot be carried from Setup2 into Setup4 because the machines differ. The program never runs on the Tormach. The same job with the refusal lifted posts, and the block that Last meets is 39.5 mm. Last to Z 19 from clearance 24 still refuses the post, because it meets the uncut stock. A path on record for the suppressed Face still refuses generation.

**Dropped:**
- Keep the refusal and tell the user to delete the setup or give it the same machine (option 2 on #9181). The end rule on the issue is option 1: only a setup that cuts nothing stops counting.

**Not covered:**
- A probe in Setup2 in place of the suppressed Face. The issue records that the file for each mount refuses a probe that has no toolpath, so that job was not run.
- The way around: give Setup2 the machine of the other setups, or delete Setup2.

**Cost / Change later:** The early `reached` before `steps_of` is gone. `steps_of` is unchanged (`a.step || a.cut`). The stock walk asks `stop::before` instead of `previous`, so a setup that cuts nothing is not a stop there either. Putting the early ask back, or walking with `previous` again, restores the refusal for a left-out setup on another machine.
