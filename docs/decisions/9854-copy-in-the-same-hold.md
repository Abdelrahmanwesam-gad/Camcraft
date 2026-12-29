## #9854 - A setup is on the piece of the metal that the simulation brings into it

**What was decided:** the piece of #9632 is wider. Beside the setup that the page names, a setup is on the piece of the metal that comes into it: the body that the last cut before it was made in, or a new block that came in after that cut. Only a setup whose "Its own stock" somebody picked is another piece. Two stated materials on one piece hold the post with the same words and the same answers. No command, no reader and no writer of a material or a number changes: each other program is byte for byte the one of before.

**Why:** with no pick and the same hold, the program says "Its own stock", but the simulation keeps the body that the earlier setup cut. A copy of Setup1 kept its brass while Setup1 got steel, and the two materials went to the machine on one block with no message.

- **The way of the simulation answers** (`stock_sim::route::new_block_on_the_way`): from the last cut to the setup, clips and carries keep the body, and an own stock in another hold is a new block. The check has no rule of its own beside that.
- **An empty setup does not stop the body.** Setup1 steel with a cut, Setup2 with its own stock picked and no cut, Setup3 brass: the simulation gives Setup3 the body of Setup1, 68,400 mm3. So it is held. It is the same when Setup2 has only a probe, or a cut that is off, or a block of another size. The picked Setup2 itself is not on that piece: steel, an empty brass, steel is not held.
- **Before the first cut of the program no body comes in.** A setup in the same hold starts on its own block then. So a first blank that nothing cuts is not on the piece of the next setup. After the first cut a body always comes in.
- **"What Setup2 leaves behind" that somebody picked** behind such an empty setup: the page names the block of Setup2, and the simulation brings the body of Setup1. Each of the two can be the one, so all three are one piece. #9632 took the word of the page alone. This holds steel, an empty brass with its own stock, brass that takes it over, which posted before. The own stock of Setup3 ends it.
- **Where the simulation gives no answer**, the last cut counts, and the post is held for two materials: two setups on two machines, a laser or a wire, a carry that is refused, and a setup without a stock.
- **A first setup with a cut and no stock counts.** A contour at stated heights needs no stock. The document speaks for it. Only a setup with no stock and no cut is left out.
- **Each hold of #9632 stays.** A cut is compared with two references: the one of the piece, and the one of the block that the page names for its setup. One exception: a probe whose tool is gone is no cut. The missing tool stops that post by itself.
- **The pick of the own stock says that another part lies there.** `SetSetupStockSource` refused it where it was in force ("already uses that stock"), so nobody could say it. Now the answer of the row, a click on the line of the stock page and the MCP tool write it. The page asks for the click only where a piece with a hold or a warning is about that setup. Elsewhere the click does nothing, as before: no undo step, and nothing is out of date.
- **The own stock is offered for the setup where the pick ends the hold.** Where one pick is not enough, the closed row says to pick it for each setup that is another piece.

**What the pick changes, and what stays.** The simulation still clips in the same hold: it shows the body that the setup before cut, picked or not. #8770 decided that, because without a pick the part was not moved. That answer stays for each setup without a pick: the setup probe expects the height that the cut left, and nothing is held. With a pick another part lies there, with its whole height. Each reader of the own stock was asked if it is on the safe side for that part, and for the same cut part:

| Reader | Another part, whole | The same cut part | How |
|---|---|---|---|
| Path of a Face, heights that the user types, the R plane of a drill | as in a first setup | safe | run |
| First rapid of a contour and a pocket | held as in a first setup | safe | run |
| Rest operation | reads the whole own stock, cuts more | safe | run |
| First rapid between copies (#9377), a block behind a clip (#9445) | the own block and the part that stands must both give the proof | safe | by reading, not run |
| Clearance of the setup probe (#8908, open) | 25 mm over the own stock | that issue is about stock beside the block | by reading, not run |
| Seat of a vise | not asked for an own stock | not asked | by reading, not run |
| **Touch of the setup probe** | **expected the cut height: a wrong Z** | right | run; held now |
| **Steel inside the work (#9034)** | **only "not judged"** | right | run; held now |

- **The setup probe holds the post** where the own stock was picked and the probe expects another height than its top (`probe_on_own_stock`). On the new part the posted cycle moved the work offset by the difference while that was inside the tolerance, and alarmed over it. Each post of the program with a probe cycle stops over the tolerance. But a user can load a script of his own, and the check cannot know it, so each difference is held.
- **Steel inside the work** is read against the whole own stock after a pick, as in a first setup.
- **A right job that is held now:** the same part, with the own stock picked by hand, and a probe or a clamp on a face that Setup1 cut. "What Setup1 leaves behind" ends it, one click, and both lines say so. For the probe a block that the user set in that setup must be deleted first: it stands over the part that Setup1 cut, and `main` refuses a probe that goes into it.
- **Old files** have no word for the source where nobody picked. They read as such a setup, and nothing in them changes. A copy of a setup has no pick either.

**Considered and dropped:**
- "The program has a cut before this setup" as the rule. It also holds steel, an empty brass, steel, where all cuts are in one metal.
- The copy follows the pick of Setup1. A program that writes a material also moves the numbers of the tools, and #9632 dropped that.
- Another size or another place of the block counts as another part. The simulation does not see it so, and a block that is set again for the next clamping is common.
- The simulation takes a new block in the same hold after a pick. It would change programs, paths and stamps of `main`.
- The probe expects the own stock after a pick. The same part with a pick would then get a wrong Z.

**Cost to change later:** the metal is in `new_block_on_the_way` and `roots`, the two references are in `against`, the probe in `setup_stock_probe.rs`.
