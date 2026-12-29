## #9842 - A new version of a body that comes into a casting asks

**Decided.** A new version of a body asks each operation that cuts a stock made from
another model (a casting), when the old shape **or** the new shape is in that stock. A
stock that a turned setup takes from another setup is read in the same way. Before, only
the old shape was read, and the old program posted with no note.

**How.** The laws of `turn_places::castings` read a body before and after a change. The
change was a move only. Now it can also be a new shape (`in_block::Moved::Shape`), so a
move and a new version go through one law.

**One case more than the issue asks.** A body with no tag had the same gap
(`bodies::places_from`). It can be the part in the casting, and its move to that place
asks. So its new version asks too.

**Dropped.** To read the notes after the update is in the world: the command makes its
undo step before that, and the old shape would be lost then.

**Cost.** One more test of a solid against each casting, at the import of a new version.

**Cost to change later.** Small: `placed_on` gives the new shape to three calls.
