## #9631 - a new turning operation takes the feed per turn of its insert

**Decided.** The start feeds of a new turning operation are (feed per turn of
the insert) x (the speed that the operation commands), and half of it for the
plunge, the share that "Suggested" has. The lathe posts divide by that same
speed, so F is the number that the insert states, with G96 and with G97. The
kinds: Facing, Profile Rough, Profile Finish, Groove Rough, Groove Finish, Part,
Threading, Chamfer, Taper, Multi-Pass, Form and Bore. The passes of a thread run
at its lead; only its infeed has the plunge feed.

- **What an insert states.** Its turning data (feed per revolution). A tool
  without them states a feed in mm/min and a speed: the pair of the row in force
  gives the feed per turn. A row that names the material can lower the turning
  data, and it cannot raise it.
- **The speed is the one that is commanded**, not the one that a maximum of the
  machine, the chuck or the tool leaves. With a lower one the F would go up.
- **An insert that states no usable feed** leaves the fixed start values, and the
  operation says that its feed is a start value.
- **A blade and a form gauge** have only the plunge feed in their program, so a new
  one cuts at half of the feed that it states. "Suggested" gives the same. It is
  the safe side; a full feed there is a change of "Suggested" too.
- **Another insert, another material** moves a feed that is still a start value
  (that of the kind, or that of the insert before). This is the rule of #8143 for
  the milling feeds. A typed number stays.
- **An operation that feeds above its insert gets a warning** and never a
  refusal. It uses the chip load warning (`chip_pair`), so the gate, each post,
  the operation row and MCP show it. Its factor is held to the limit of that
  check, because above the limit the check refuses. Less than half of the last
  digit of a posted F (0.00005 mm) is no difference.

**Why.** The fixed 1200 mm/min gave F0.6 for an insert that states S2000 and
F0.15, and no check named it.

**Dropped.** A feed per turn as a stored parameter: a change of the project
file. A refusal above the insert: the maker of a saved job can have a reason.
A change of the feed when the user types another speed on the operation, or
edits the insert: the warning names it. A limit to the feed maximum of the
machine: the post refuses that by name already.

**Cost to change later.** The rule is in one file, `crates/app/src/turn_feed.rs`.
Nothing is stored, so no project file changes.
