## #8648 - Lift the traverse after a dropped tab lead over the carried stock

**What was decided:** A tabbed level of a 2D Contour can drop its lead-in and its lead-out (#8369). The tool then leaves the wall where no level opened a way. The traverse that follows runs at the **higher** of two planes: the plane that the level link gives, and the plunge height over the top of the stock (or a stated feed start, where that is higher), never over the clearance plane. One rule holds in the two emitters and for each way to the next cut: a dive, a ramp, the wall arc, a ring link, the passes of a later depth band, and an open piece beside a "Do not touch" item. The hop between two tab windows obeys it too, also with no lead at all, because no lead of these windows stands there.

- `tab_leads::CutLeads::leads` and `piece_leads` say which lead they dropped. `carried_safe_z` and `carried_link_hop` make the plane. `Step::carried_lift` only raises the plane of `engage_level`, thus the level links Clearance, Auto and Keep down stay at clearance.
- The lift moves the traverse only. The top of a wall arc, thus the shape of the arc, is the one of a level that dropped no lead.
- The keep-out region of a "Do not touch" item is read up to the lifted plane (`drop_hi`).
- The saved path of each 2D Contour with tabs reads Stale once (`stamp_8648`). The top of the carried stock is not a parameter: it comes from the setup and the operations before this one. Thus the stamp cannot say which of these paths moved. A contour without tabs and each other kind keep their stamp.

**Why:** Before #8369 the lead-out cut a way out of the wall. Without it, a rapid at the retract plane went up to 5.806 mm deep through carried stock (the input of the issue).

**What `main` does now, and what this adds:** #8810 and #9115 lift the dive, the ring link and the wall arc where the stock stands over the retract plane. This change adds the hop between two tab windows, and it holds the plunge height over the stock after a dropped lead also where the stock is lower than the retract plane.

**The flags of an open piece** (`contour_avoid_piece_emit.rs`): with stock over the retract plane, #8810 lifts those traverses by itself, so without the flags no rapid goes into the stock. The flags stay, because without them the traverse after a trimmed piece is lower than the rule where the stock is lower than the retract plane. `contour_tab_rule_plane` pins that.

**Considered and dropped:**
- Raise each traverse at the retract plane when stock is carried: #8810 does it where it is necessary. It would move paths that drop no lead.
- Set `Step::traverse` after a dropped lead: it replaced the clearance plane of the other level links by a lower one.
- Bump `GENERATOR_OUTPUT_VERSION`: each saved operation of each kind would read Stale.

**Cost to change:** Low. The rule stands in two functions of `tab_leads.rs`.
