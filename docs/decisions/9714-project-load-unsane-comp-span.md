## #9714 - Mark operations Stale when project load drops invalid move-indexed path records

**What was decided.** When the project loader drops any move-indexed cached record (`comps`, `probes`, `threads`, or `plasma`) because it fails its sanity check against the loaded moves, the loader clears the operation's `stamp` to `None` and records a load note naming the operation and the dropped record kind. The operation opens as `OpStatus::Stale` and every posting path refuses it until the user generates it again.

**Why.** Previously, `PathDto::to_cache` silently filtered out invalid `CompSpan` records while keeping the stored `stamp`. A project saved with broken compensation spans (such as from #9442) loaded as `OpStatus::Ok` and posted with `G41`/`G42` missing on the dropped rings and no warning. Clearing `stamp` on load keeps existing `.camproj` files openable, keeps out-of-bounds move indices out of the in-memory `Toolpath`, surfaces the fault immediately on open, and blocks posting until regeneration replaces the cache. Checking `probes`, `threads`, and `plasma` with the same rule prevents the same silent-drop hazard on those sibling move-indexed records without changing the `.camproj` schema.

**What was considered and dropped.**
- *Refuse to open the `.camproj` file in `validate.rs`.* Dropped because real projects saved by earlier builds with #9442's fault would become unopenable instead of recoverable by regenerating the operation.
- *Keep unsane `CompSpan` records in memory so `program_order` refuses them at post time.* Dropped because the operation would still display as `OpStatus::Ok` after load, and keeping out-of-bounds move indices in `Toolpath::comps` risks panics or wrong assumptions in other readers of `Toolpath`.

**Cost to change later.** Low. The check lives in one small loader module (`crates/app/src/project/cache_load.rs`) with no project-file schema change.
