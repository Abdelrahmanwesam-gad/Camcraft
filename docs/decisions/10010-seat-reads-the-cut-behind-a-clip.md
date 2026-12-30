## #10010 - A fit reads the cuts that stand behind an own stock in the same hold

**Decided**

- Setup2 can have its own stock in the same hold as Setup1, with nobody who picked it. It does not move the
  part, so a cut of Setup1 is in the part that Setup3 takes over. The fit of a vise and the seat check read
  that cut now. Before, they read the uncut block of Setup2, and the vise stood too low by what Setup1 took
  off.
- The way back to the first cut is the way of the simulation: `stock_sim::route` gives the setups, and
  `stock_sim::carry::entry` says how the stock enters each one. There is one function for it
  (`held_stock_begins`), and the walk of the simulation makes the body.
- An own stock that somebody picked stays a whole block, also when its setup is empty (#9854). The walk starts
  on that block, also when its first cut is in a later setup.
- No cut goes with the part to another machine (#404): an own stock starts there, where that setup cuts and no
  setup before it cut on that machine. Back on a machine that cut before, the stock is not known: the same part
  can still be in the vise.
- **No hold for steel in the stock ends.** The gate of the taken-over stock asks the rest chain first, and its
  hold stands. Where the chain is clear, the body of the simulation is asked too, unless the block of the chain
  holds all of it. A body that cannot be read holds the post by name. The check of the uncut block stays for each
  fixture that no fit seats.
- A vise, a plate, a block and a chuck are not judged against the uncut block when a cut before it is in the
  part. The seat check puts them at the real stock, and that is inside the uncut block.
- A right vise can be held by the chain, where Setup2 cuts or states another block. The line names the way
  out: let Setup2 take what Setup1 leaves behind, and set its stock to the one of Setup1 where it is larger.
- A new hole pattern, a stock corner and the floor of a V-Carve read the same body. What is saved does not move.
- A saved vise at the old height does not move. The seat check holds the post, says the distance, and "Seat
  on the stock" sets it right in one undo step.

**Why**

A cut 1 mm into the jaws posted without a word. The simulation had the right body all the time, so the
reader was wrong and not the model of the stock.

**Considered and dropped**

- To let the real body end a hold of the chain or of the uncut block. A strap in the air of a cut is held
  without need then. But each of these readers also holds steel that the other one misses, so the proof is a
  change of its own.
- A change of the rest chain, so that it goes through the clip. Each path and each stamp of such a job
  changes then, and the chain is on the safe side for a path: it reads more material, never less.
- To step over an unedited copy in `setup_stock::carried_origin_stock` only. A block that was set by hand, a
  probe or a cut in Setup2 gives the same fault, and the picked stock of #9854 would lose its own block.

**Cost to change later**

Small: the way is in one function with three stops. A new kind of setup change needs its line there.
