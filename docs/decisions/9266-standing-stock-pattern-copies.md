## #9266 - Pattern-copy cuts in standing stock and setup-probe stock

**What was decided.**
- Added `rest::ahead::all_ahead_placed`, which preserves operations inside pattern folders even when copy 1 is disabled (`off_their_place`), while keeping `rest::ahead::all_ahead` / `ahead_of` unchanged for rest/verification callers where copy-1 omission is the conservative upper bound.
- Added `stock_sim::plan_placed_ops` (`crates/app/src/stock_sim_plan_placed.rs`), which expands operations in active pattern folders across `posting::pattern::placed_sections` shifts via `camcraft_cl::transform::translate`, enforcing work caps (`MOST_PLACED_COPIES = 256`, `MOST_PLACED_MOVES = 1_000_000`) and propagating folder member/transform refusals (`member_problem`, `translate`).
- Switched `rest::standing::cuts_behind_a_clip`, `rest::standing::standing_stock`, and `rest::standing::clipped_digest` to `all_ahead_placed` and `plan_placed_ops`, hashing pattern placements (`b"pattern-places-9266"`) into `clipped_digest` only when an active pattern folder or shifted placement is present so documents without pattern folders keep identical stamps and `standing_top` keys.
- Added `rest::standing::carried_placed_body` and `rest::standing::carried_placed_digest`, used by `operation::setup_probe_aim::aim` and `operation::stamp_8755::write` for setup-managed `Probe work offset` in `FromPrevious` setups, so carried probes read active pattern cuts at all copy offsets and old cached probes without the pattern salt read `Stale`.
- Removed `!off.contains(&op.0)` from `operation::standing_way::entered_uncut` and enforced the same folder-problem and copy/move caps inside `standing_way::walk` so multi-setup `Own` blocks see earlier folder cuts across `FromPrevious` chains and fall back to uncut stock when over cap or invalid.

**Why.**
`rest::ahead` zeroed out pattern-folder cuts when copy 1 was off and `standing_stock` called `plan_ops` once at copy 1 instead of expanding posted copy shifts, while `entered_uncut` skipped setups whose only cuts had copy 1 off. Expanding active pattern shifts at simulation time and keeping the pattern salt conditional preserves safe-side behavior for rest machining and keeps unfoldered stamps unchanged.

**What was considered and dropped.**
- Modifying `rest::all_ahead`, `rest::cuts_ahead`, and `rest::carried_stock_body` globally was rejected because rest/verification callers require uncut/high stock on the safe side when copy 1 is off.
- Caching transformed copies back onto each `Operation` entity was rejected because `posting::pattern::placed_sections` and `camcraft_cl::transform::translate` already define the exact posted shifts per folder and order mode.

**Cost to change later.**
Low; contained within `crates/app/src/stock_sim_plan_placed.rs`, `crates/app/src/rest/standing.rs`, `crates/app/src/rest/ahead.rs`, and the `setup_probe_aim`, `stamp_8755`, and `standing_way` callers.
