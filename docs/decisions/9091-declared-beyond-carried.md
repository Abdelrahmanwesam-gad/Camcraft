## #9091 - Three more readers respect declared material past the carried block

**What was decided.**
- **Row 1 (`setup_probe_aim::aim`)**: Refuse Z probing when `carried.declared_taller` is true (declared top exceeds carried top) or when the probe XY column hits `setup`'s declared stock facets above the carried surface (for example, a stepped carried stock inside a taller declared box), in addition to `distrust_prior`.
- **Row 2 (`cutting_bite::bitten`)**: Return `None` (keep the nominal `cutting::power_of` estimate) whenever `carried_stock::distrusts_carried_prior` holds for the operation's setup, instead of reading columns past the carried block as empty air.
- **Row 3 (`stamp_stock::write_stock_or_carried_source`)**: Digest `"declared-stock"` plus the setup's declared stock entity alongside the carried origin when `has_declared_stock` is true, and write zero extra bytes when no declared block exists. `setup_stock_source::carried_heights` (`#7859`) is updated accordingly so editing a declared block on a carried setup invalidates `SrcRef::Stock` operations.
- **Row 4 (comment #8080945542)**: Verified already fixed on `main` by `#9139` (`rest::declared_past::can_leave_gaps`) and pinned with a regression test.

**Why.**
`carried_stock` treats declared material beyond the carried block as present, and `#9091` found three downstream readers (`setup_probe_aim`, `cutting_bite`, and `stamp_stock`) that still assumed only the carried box mattered. Reusing `carried_stock::distrusts_carried_prior` keeps the Z-probe, power-bite, and rest-simulation gates aligned under one predicate. Digesting `has_declared_stock` in `stamp_stock` removes a fragile whitelist of directions (after `#9073` and `#9199` already narrowed `#7859`'s height-only rule) while preserving stamps on setups that carry or copy stock with no declared block.

**What was considered and dropped.**
- Re-aiming `setup_probe_aim` to the declared top or tracing declared stock inside `cutting_bite::bitten` was dropped because `probe_op` validates against the part mesh and `carried_stock` intentionally refuses unmodeled declared extents (`READ_AS_OUTER_BOX`) rather than constructing a composite solid.
- Digesting only `declared_over`/`declared_under`/`extends_xy` in `stamp_stock` instead of `has_declared_stock` was dropped because shrinking a declared block in XY or replacing its shape also changes what `carried_stock` and `rest` report.

**Cost to change later.**
Low and localized: `setup_probe_aim.rs`, `cutting_bite.rs`, `stamp_stock.rs`, and `carried_stock::distrusts_carried_prior` can each be swapped to exact union-CSG stock later without touching callers or operation serialization.
