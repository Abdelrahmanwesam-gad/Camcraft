## #9881 - A jaw that took the place of a vise is no vise

**Decided.** The review laws of `turn_places` read a body as a vise of CamCraft only while
its mesh is the one that its sizes make (`vise_print::built_in`). `UpdateModel` over a
built-in vise leaves the sizes on the body, and so does a project that was saved after it.
Before, the next move of such a jaw into a casting or out of it was silent, and the old
program posted.

**How.** One check, in `bodies::is_workholding`. Each law that asks "is this a vise or a
plate that CamCraft made" goes through it: the casting, the box stock, the paste, the
pattern folders and the new version.

**Why there, and not in `UpdateModel` only.** A command that drops the sizes (the open PR
#9657 for #9604) helps a new import. A saved project keeps the old sizes, and only a check
of the mesh finds them.

**A plate is read as before.** `UpdateModel` and `ImportFixture` take the grid of a plate
away with its mesh, so no old marker stays.

**One question too many is possible.** `SetVise` on such a jaw puts a real vise in its
place. The old jaw was steel of the user, so the step can ask for a review in a casting.

**Dropped.** To repair the sizes at the load of a project: that changes the file of the
user for a mark that other readers check already.

**Cost.** The mesh of a vise is made again at each check.

**Cost to change later.** Small: one function.
