## #9632 - A setup that takes over a stock reads the material there

**What was decided:** the material of a setup's operations is the word of the stock that the
setup works on. For a setup with "What the setup before leaves behind" that is the stock of an
earlier setup, found anew at each reading (`stock_material::of_setup`). The speed of the
operations, their seeds, the suggestion and the checks of the post all ask it. Before, such a
setup read its own stock, a second word for one block, and nothing kept the two equal.

- **The page and the simulation both name another block.** A setup whose page says "its own
  stock" reads its own word, as before. For one that takes over a stock, `source_setup` follows
  the way of the program simulation (`stock_sim::route`), from cut to cut. A copy of the datum
  that no operation uses is passed there, so its old word is not read.
- **A pick is the word of the piece.** It is one piece of metal, so the pick writes the stock of
  the block and the own stock of each setup that takes it over, in one command. Undo gives each
  its word back. Before the second review only the block got the word, and the old one of a setup
  came back at the next step: brass speeds in steel after the first setup was deleted. Without a
  pick nothing is written: a setup that takes a stock over and goes back has the word that
  somebody picked for its own stock. A setup without a stock of its own has the material too.
- **A copy of the datum** gets the word of the piece that the setup cuts, not that of its own
  stock.
- **A new own stock** of a setup that takes a block over gets the word of that block, as it is at
  that moment (`SetStock`).
- **Nothing remembers a deleted block.** One that is made again has no word, as before this
  change. The first try kept the word of the deleted one for the session. It came back after a
  later pick, after an undo, and in a new setup with the old name, so it is out in full.
- **A block without a word hides no word.** The setup reads the block, else its own stock, else
  the document. So after a new block a setup on it can run another material than the first one, as
  before. `stock_material_kept` names both materials and the way out: on the stock page, in Issues,
  at the open, at each post and in the answer to an agent, until the next pick. Nobody guesses a
  word for the new block. A pick for the document does not end the word of an own stock.
- **A pick** on the stock page, or by `set_stock_material`, is for the block. The page of a setup
  that takes over a stock says whose stock it is.
- **A start value goes to a start value, only down** (`commands/block_material.rs`, `lower`). A
  start value is the number of the kind, or the one of the tool in any material. When a command
  that is no pick changes the material, it goes to the number that the tool states for the new one,
  and stays where the tool states none. So it is still a start value at the next pick. Before, it
  kept its feed per tooth, F480 for F600: no pick knew that number, and it stayed in steel.
- **Each other feed keeps its feed per tooth** at the new speed and with the edges of now, only
  down, as a whole number: a typed one, and the plunge feed of a mill, which no pick moves. One that
  lands on a start value goes one step under it (F99 for F100).
- **A pick keeps its law** for the operations on the stock of their own setup (`reseeded_params`):
  a start value of the material before goes to the row, also up, and a typed feed stays. That law
  forgets a start value on the way: brass F600, no material, steel left F600 in steel. Now a start
  value of any material goes down to the row there. An operation on a block that its setup takes
  over only goes down.
- **The measure:** in no job is a speed above the one of before, except where the last pick for the
  piece says so, and no feed, except where it is the one that the tool states for the last pick.
- All of it is in the undo step of the command. The status line says how many operations have
  lower feeds, and so does the answer to an agent (`lowered_feeds`).
- **A project of before** in which such a setup ran another material opens with that material and
  posts the same program (`SetupDef::own_material`). The stock page says it, and the next pick,
  also of the material that the page shows already, gives both one. The open, each post and the
  Issues card name such a setup that cuts, both materials and the way out
  (`stock_material_kept`). It is a warning and no refusal: the program is the one of before.
- **Project version 116, in two cases:** a setup has the key `block_material`. `true`: the
  material of the stock that it takes over is not the one that an older build reads for the
  setup, so that build would post another speed and must refuse the file. `false`: the setup
  keeps its own material. The file says that by itself, also when both materials are the same at
  the moment of the save, and an older build would lose the word at its next save.

**The doors** that change the material in force of an operation, each with a test in
`stock_one_block`:

| Door | Who lowers the feeds |
|---|---|
| another stock source | the history, around each command |
| a stock that is deleted, or made again | the history |
| a setup that is deleted | the history |
| a setup that turns, also when that moves the places of the operation | the history |
| another order of the setups (refused where it changes the setup before one that takes over) | the history |
| a cut in a setup between that is made, deleted, or switched off | the history |
| an operation that moves to another setup | the history |
| a paste, also when the setup changed after the copy | the paste, with the speed and the edges at the copy |
| a cut recipe that was saved with no material | the recipe, with the speed of the tool without a material |
| a pick for the stock or the document | the pick (see above) |

There is no command that duplicates an operation other than copy and paste. A cut recipe with a
material is refused on another one, as before.

**Why:** #9632: a block of steel was cut with the speed of brass in the second and third setup.

**Dropped:**
- To give a block that is made again the word of the deleted one. See above.
- To let the document speak over the word of an own stock. The steel that was picked for a setup
  ran with the brass of the document.
- To write the word of the block at each takeover, without a pick. It destroys a word that
  somebody picked for another block.
- To give a setup that stood on the block, and leaves it when another setup is deleted or turned,
  the word of the block. Its own word can be a later pick than that.
- To give each seed the feed of the new row at every door. A typed feed that equals a row is read
  as a seed, so it can go up.
- To read the stock of a setup between with no cut, in the same hold and of the same size. For the
  simulation that is the same block, also when somebody picked another material for it.
- To scale the feeds when somebody edits the speed of the tool or of the operation. He states that
  speed himself, and the material is the same.

**Cost to change later:** one function for the reading, one for the feeds, one key in the file.
