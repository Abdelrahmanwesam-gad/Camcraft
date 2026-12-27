## #9035 - the hold law reads the steel of the stock, not the void of a die-opening model

**What was decided.** Two changes in the hold law of a tabbed wire cut
(`crates/sim/src/verify/wire/slug.rs`):

1. Where the model is a die's opening, the main cut is judged two times:
   first with the stock alone as the material, then with the model and the
   stock together, as before. Each reading can refuse the post.
2. The kerf of the hold law grows by `TOUCH` (`1e-5` mm, ten units of the
   grid of `geo2d`). A strip as thin as the rounding of the grid is no steel,
   and it joins nothing.

**Why.** An opening model is a void. The law joined it to the stock and read
the sum as steel. Where the opening is wider than the stock, the model's
edge lies on the outer edge of the kerf, or past it. A strip of the void
then joined the two ends of a bar that the kerf had cut in two, and the post
was not refused.

**Readings** (opening 10 x 10 mm, one tab, 45 turned angles, kerf offset
0.2 mm; "held" means that the post passes the hold law):

| Case | `main` a174771a2b | Now |
|---|---|---|
| Bar 9.4 to 9.98 mm wide, model as drawn | 417 of 1080 held | 0 |
| The same, model clipped to the bar | 0 of 1080 held | 0 |
| Bar 9.8 mm wide, model 0.001, 0.01 and 0.05 mm past the kerf | 135 of 135 held | 0 |
| Die, bar edge exactly at the end of the kerf | 124 of 180 held | 0 |
| Punch, bar edge exactly at the end of the kerf | 18 of 45 held | 0 |

The kerf splits the bar in each row, so each "held" was wrong. An opening
inside a whole plate, and an opening that runs off one edge of a plate that
stays in one piece, hold at all 45 angles.

This replaces the limit "A die-opening model wider than the stock" in
`docs/decisions/8347-wire-tab-plate-edge.md`.

**Considered and dropped.** (1) Refuse an opening model that is wider than
the stock: it also refuses the good cut off one edge of a whole plate.
(2) Read the stock alone and drop the old reading: a cut that is wholly
beside the stock then frees nothing and reads as held. With both readings,
nothing that was refused before can pass by the first change. (3) Grow the
kerf only: it does not remove a void that reaches farther past the kerf.
(4) Clip the model when the operation is created: the stock can change
later, and the clipped edge then lies inside the kerf band, where the kerf
law reads a false gouge.

**Limits.** A steel strip a little wider than `TOUCH` still holds, as
before: a least strip width is the width law of #8356. `cut_stock` moved to
`prior.rs` without a change, because `slug.rs` was past 400 lines. Its kerf
does not grow, and it can miss a split at an exact edge; that is a separate
issue.

**Cost to change later.** Small: one parameter of `scan` and two offsets. The
pins are in `wide_opening_tests.rs`.
