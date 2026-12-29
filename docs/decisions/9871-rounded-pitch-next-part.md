## #9871 - Two finished parts that share only the rounding of the pitch are two parts

**Decided:** The check of each copy against the finished parts at the other copies (`operation/copy_parts.rs`, #9434) takes two parts as one plate only when they still share metal with each pitch 0.0127 mm longer. That is the tolerance of #9402, from the same code (`rest::plate::stretch_of`), and no second number. So 1.5748 in for a part of 40 mm is two parts, and 39.9 mm is one plate as before.

- **The two shifts count.** The parts are one plate when they share metal with the shift as it is, and with the longer one. A longer shift alone could bring two different parts together, and that would hold less.
- **The factor is the one of the folder that makes the copies.** The two places are copies of one folder, so only its own pitch can be rounded. A short pitch of another folder decides nothing here.
- **The two readings of #9434 have it:** the model at another copy, and the model where it is drawn. The drawn part gets the words of 40 mm too: the depth of the cut, and not "metal that is not there at copy 1".
- **With copy 1 off** the drawn model keeps the shift as it is. At 40 mm nothing is read there, because no part stands at copy 1. The longer shift would thus end a hold that `main` has at 1.5748 in.

**Stamp:** an operation gets one word where the factor decides about two finished parts (`stamp_9871.rs`). The law and the stamp ask the same function. So a saved path at 1.5748 in reads Stale one time, and at 39.9, 40 or 50 mm each path keeps its stamp. The verdict itself is read at each post from the folder and the parts, so undo and a loaded file cannot keep an old one.

**Why:** the Prime Directive. A slot went 1.69 mm or more into the next part, and the program posted.

**Considered and dropped:**

- `APART` = 0.0127 mm. The loss of each pitch adds up, so two pitches of 0.787 in would still be one plate.
- The factor of the shortest pitch of all the folders (`rest::pitch_stretch`), as the readers of the stock have it. There the blocks of different folders are compared. Here a folder that has nothing to do with the two parts would change the answer.
- No word in the stamp, because the post reads the parts each time. The operation list would then show a path as good that the post holds.

**Points of the review of #9416 that come with this change:**

- *A short pitch of another folder.* The readers of the stock keep the factor of the shortest pitch of all the folders. The numbers of that limit, for a block of 40 mm: with a second folder of 5 mm a pitch from 39.899 mm on is two blocks, so 39.9 mm is held. With a second folder of 1 mm it is from 39.499 mm on, so 39.5 mm is held. The text of that refusal does not name the other folder. This is on the safe side. The way round is a pitch that is not so near the width of the block.
- *One more reader keeps the shift as it is*: `first_part_only` in `rest/copies.rs`. A yes there gives a copy no credit for what an earlier setup cut beside it, so the longer shift would hold less. A test holds it now.

**Limits:**

- One plate with copies that are nearer than the plate is wide by a step for each pitch, or less, is read as two parts. A cut past its edge is then held. This is on the safe side.
- A pitch that is short by more than that is one plate, also when the user means two parts. The program cannot know it.

**Cost to change later:** one function and one word of the stamp. No stored field and no file format changes.
