## #9854 - A setup in the same hold that nobody gave a source is on the same piece

**What was decided:** the piece of #9632 is wider. A setup is on the piece of the setup before it when it takes over what that one leaves behind, and also when nobody picked a stock source for it and it holds the part in the same way. "Its own stock" starts a new piece only where somebody picked it. Two stated materials on the wider piece hold the post with the same words and the same answers. No command, no reader and no writer of a material or a number changes: each other program is byte for byte the one of before.

**Why:** with no pick and the same hold, the program says "Its own stock", but the simulation keeps the body that the earlier setup cut. A copy of Setup1 kept its brass while Setup1 got steel, and the two materials went to the machine on one block with no message.

- **The route of the simulation answers** (`stock_sim::route::is_one_piece`), from the same kind of entry that the simulation walks: a carry is the same piece, a clip is it while nobody picked, a new block is not.
- **Each hold of #9632 stays.** The wider piece has another reference: the first setup of it. Alone, that would let a job go that was held: Setup1 brass with a cut, Setup2 empty with its own stock of steel in force, and Setup3, which takes what Setup2 leaves behind, cuts in brass. The page of Setup3 names the steel. So a cut is compared with two references: the one of the piece, and the one of the block that the pages name for its setup. The same holds for the warning of an empty setup that has no word.
- **In doubt the post is held.** The simulation keeps the body in the same hold for each size and each place of the second block, so a higher block or a block beside the first one is no proof of another part. The hold names both setups and both materials, and one click ends it. The same holds for two setups on two machines and for sheets on a laser.
- **The own stock can be picked where it is in force.** `SetSetupStockSource` refused that before ("already uses that stock"), so nobody could say it. The answer of the row, the line on the stock page and the MCP tool now write the pick. The stock and the program stay. The operations of the setup must be generated again, because the pick is in their stamp, as before. A pick of "what the setup before leaves behind" where that is in force stays refused.
- **Old files** have no word for the source where nobody picked. They read as such a setup, and nothing in them changes.
- **A copy of a setup has no pick**, also when the setup that it is made from has one.
- **More than one part with its own material:** one pick is not enough, so the row has no button for it. The line says to pick "Its own stock" for each setup that is another piece.
- **Smaller points of the check:** the own stock is no answer to a warning when a warning stays; a probe whose tool is gone is no cut; the line on the page says "(document)" as the row does; a setup with no stock and no cut is left out of the materials, the answers and the count of "both" or "all", and a way out names each setup that must change.

**Considered and dropped:**
- The copy follows the pick of Setup1. A program that writes a material also moves the numbers of the tools, and #9632 dropped that.
- Another size or another place of the block counts as another part. The simulation does not see it so, and a block that is set again for the next clamping is common.
- A new line on the stock page that nobody picked the source. The row and its button say what to do.

**Cost to change later:** the piece is in `is_one_piece`, and the two references are in `against`.
