## #9632 - One piece with two materials holds the post

**What was decided:** the post is held if and only if a setup with a cut that is not suppressed takes over the living block of an earlier setup, both have a stated material in force, and the two are not the same. The hold names the setups, the materials and each way out. No command, no reader and no writer of a material changes, so each other program is byte for byte the one of before.

**Why:** a setup that takes over a stock has a stock of its own with its own word for the material. Nothing kept the two words equal, so steel could run at the speed of brass with no message. A first form gave the piece one material and moved the words and the feeds. Each new sequence of commands found a new way in which an old word came back. The program cannot know which word is right. The user can.

- **Nothing is stored.** The check is worked out at each reading of the document (`stock_one_piece::pieces`). It has no component, no key in the project file and no mark in the history. An undo, a save, a proposal that follows a part, or a file by hand cannot go round it.
- **The block is the one of the simulation.** `stock_sim::route::block_setups` follows the way of the program simulation from cut to cut. A copy of a datum that no operation cuts, on the same block, is passed. A setup that starts from its own stock is on its own block.
- **A cut** is each operation that takes material away. A laser, a torch, a wire and a jet count also, although the stock simulation does not judge them. A probe does not count. Only a mill carries a stock from setup to setup, so a laser or a wire setup that takes a stock over gets no path, as before: there the hold stands beside that refusal.
- **The common gate asks** (`posting::verification_report_by`, gate kind `one_piece_two_materials`), so each door of the post has the hold: one file, all setups, one file for each operation, the CLI, a script, MCP, the live session, the window, the preview, `verify` and the native Agie job. The setup sheets and the Agie inspection files are made as before, as they are for each other hold of this gate.
- **One row for each piece** in Issues, not one for each pair: with three setups the answer is for the piece, and two rows with the same buttons say less. The row lists each setup of the piece that states a material.
- **Three answers, each one undo step:** one material for each stock of the piece, by the command of the stock page on each stock by name (`SetPieceMaterial`), or the own stock for the setup (`KeepOwnStock`, the command of the stock source). The third one is for a second loose part in another hold, where nobody picked a source: neither material is true for both there. A button that cannot do its work is not shown: a setup without a stock has no place for a material.
- **An answer names what the user saw.** The live session can change the document between the drawing and the click. Then the command is refused with a sentence, and nothing is written.

**Considered and dropped:**
- One material for the piece, with the words and the feeds moved by the program. It guesses, and each guess had a sequence that made it wrong.
- A mark or a confirmed material beside the document. It gets old itself.
- A warning in the place of the hold. The wrong speed would still go to the machine.
- A look at the speeds of the tools: the hold also comes where both materials give the same S and F. The rule stays short, and one click ends the hold.
- A hold where one of the two setups states no material. Nothing contradicts it, and many good jobs have none.

**Cost to change later:** the conditions are in `stock_one_piece::pieces`, and one line in `posting.rs` asks them.
