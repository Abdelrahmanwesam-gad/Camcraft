## #9632 - A setup that takes over a stock reads the material there

**What was decided:** the material of a setup's operations is the word of the stock that the
setup works on. For a setup with "What the setup before leaves behind" that is the stock of the
earlier setup, found anew at each reading (`stock_material::of_setup`). The speed of the
operations, their seeds, the suggestion and the checks of the post all ask it. Before, such a
setup read its own stock, a second word for one block, and nothing kept the two equal.

- **Nothing is copied.** A stock of its own keeps its word for the day that the setup goes back
  to it. A setup without a stock of its own has the material too.
- **The document's material** speaks where the stock of the block states none, as before.
- **A pick** on the stock page, or by `set_stock_material`, is for the block. The page of a setup
  that takes over a stock says whose stock it is.
- **The feed goes with the speed.** The speed is read from the row of the material each time.
  So a command that changes the material in force without naming it (another stock source, a
  stock that is deleted or made again, another order of the setups) moves the seeds of the
  operations by the law of a material pick (`reseeded_params`), in the same undo step
  (`commands/block_material.rs`). A typed number stays, as with a pick.
- **A project of before** in which such a setup ran another material opens with that material,
  posts the same program and keeps its version (`SetupDef::own_material`). The stock page says
  it, and the next pick, also of the same material, gives both one.
- **Project version 115, in one case:** a setup takes over a stock, and the material there is
  not the one that an older build reads for the setup. The setup has the key `block_material`
  then. An older build would post another speed, so it must refuse the file.

**Why:** #9632: a block of steel was cut with the speed of brass in the second and third setup.

**Dropped:** to copy the material to each stock of the block. It destroys the setup's own word,
a setup without a stock has no place for it, and a stock that is made again has lost it.
A new version for each file with two setups: most files read the same in both builds.

**Cost to change later:** one function for the reading, one key in the file.
