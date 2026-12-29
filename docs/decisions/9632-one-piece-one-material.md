## #9632 - One piece with two materials holds the post

**What was decided:** the post is held if and only if a setup with a cut that is not suppressed takes over the living block of an earlier setup, both have a stated material in force, and the two are not the same. The hold names the setups, the materials and each way out. No command, no reader and no writer of a material changes, so each other program is byte for byte the one of before.

**Why:** a setup that takes over a stock has a stock of its own with its own word for the material. Nothing kept the two words equal, so steel could run at the speed of brass with no message. A first form gave the piece one material and moved the words and the feeds. Each new sequence of commands found a new way in which an old word came back. The program cannot know which word is right. The user can.

- **Nothing is stored.** The check is worked out at each reading of the document (`stock_one_piece::pieces`). It has no component, no key in the project file and no mark in the history. An undo, a save, a proposal that follows a part, or a file by hand cannot go round it.
- **The block is the one that the pages name.** From "What Setup1 leaves behind" the check goes back to the first setup with "Its own stock" (`setup_stock_copy::stands_on`). It does not follow the way of the simulation (`stock_sim::route`). That one goes from cut to cut, and it passes a setup that has its own stock and no cut when the block has the same size. The size is not the metal: when the user says that Setup2 has its own stock of brass, and Setup3 takes what Setup2 leaves behind, brass is in the machine. So the answer does not change when a cut is added to Setup2.
- **A cut** is each operation that takes material away. A laser, a torch, a wire and a jet count also, although the stock simulation does not judge them. A probe does not count. Only a mill carries a stock from setup to setup, so a laser or a wire setup that takes a stock over gets no path, as before: there the hold stands beside that refusal.
- **Only one of the two states a material:** no hold. A job with the material on the first stock alone is very common. A review row and a warning (`one_piece_no_material`) say that the other setup runs the general speeds and feeds of its tools.
- **The common gate asks** (`posting::verification_report_by`, gate kind `one_piece_two_materials`), so each door of the post has the hold: one file, all setups, one file for each operation, the CLI, a script, MCP, the live session, the window, the preview, `verify` and the native Agie job. The setup sheets and the Agie inspection files are made as before, as they are for each other hold of this gate.
- **One row for each piece** in Issues, not one for each pair: with three setups the answer is for the piece, and two rows with the same buttons say less. The row lists each setup of the piece that states a material.
- **The answers are commands that exist**, one undo step each (`commands::piece_material`): the pick of the stock page on each stock of the piece by name, or the own stock for a setup. The last one is for a second loose part in another hold, where nobody picked a source: neither material is true for both there.
- **A setup with no stock of its own** reads the document, and a pick in it is refused. So an answer states the material for the document, but only when no other setup cuts in the material of the document. Else the button is not there, and the text says to set a stock first.
- **An answer names what the user saw.** The live session can change the document between the drawing and the click. Then the command is refused with a sentence, and nothing is written.

**Considered and dropped:**
- One material for the piece, with the words and the feeds moved by the program. It guesses, and each guess had a sequence that made it wrong.
- A mark or a confirmed material beside the document. It gets old itself.
- A warning in the place of the hold. The wrong speed would still go to the machine.
- A look at the speeds of the tools: the hold also comes where both materials give the same S and F. The rule stays short, and one click ends the hold.

**Cost to change later:** the conditions are in `Piece::differing` and `Piece::silent`, and one line in `posting.rs` asks for each.
