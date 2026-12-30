## #10101 - Reject lower-feature walls below a through-hole thread exit

**What was decided.** Keep a vertical wall (`wall_on`, `ons == 3`) excused only when it reaches above the lower exit band (`hi > exit + WALL_BAND`) or starts inside the exit band (`lo >= exit - WALL_BAND`), and rewrite any internal through-hole `Thread` `Warning::Gouge` below a through hole's `floor_z` into `Warning::ThreadBreakThroughGouge` with a scoped `#3704` stamp salt (`thread-bore-lower-feature-exit-10101`).

**Why.** A through-hole `Thread` grants its bore's drill wall (`wall_on`) along its vertical length so continuous straight holes and the hole's own exit face pass. A second aligned feature lying wholly below `floor_z` (for example a plate with a clearance hole within `WALL_BAND` / `CHORD_CREDIT` of the threaded hole's minor radius) shares vertical facets below `exit`, so `wall_on` acquitted cuts that entered that lower feature during break-through. Naming `ThreadBreakThroughGouge` ensures every UI and post channel points directly to lowering or clearing Break-through.

**Considered and dropped.**
- Removing vertical wall excision below `floor_z` altogether would convict a single continuous straight hole of the thread's own drill size when `floor_z` marks an intermediate depth stop; checking `hi <= exit + WALL_BAND && lo < exit - WALL_BAND` keeps any triangle extending above `exit + WALL_BAND` excused.
- Matching on string suffixes in `posting_sim` alone would leave `verify`, NC simulation, `issues_card`, and `post_refusal` showing a plain `Gouge` without naming Break-through.

**Cost to change later.** Low and self-contained: `wall_on` is a single early return in `crates/sim/src/verify/thread_bore.rs`, and `ThreadBreakThroughGouge` follows the same `keep_law` / `Warning` pattern as `StockChamferGouge` and `StockDeburrGouge`.
