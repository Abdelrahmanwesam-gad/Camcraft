//! Load a cached toolpath from a project file and detect dropped
//! move-indexed records (#9714). When a saved compensation span,
//! probing touch, threading cycle, or plasma cut record fails its
//! sanity check against the loaded moves, the loader drops the invalid
//! record, clears the operation stamp so the operation reads Stale,
//! and records a load note.
//! Provenance: our own `.camproj` loader; no vendor material.

use super::{CompSpanDto, CycleDto, PathDto, ToolpathCache};
use crate::cl::Toolpath;

/// The loaded toolpath cache and an optional load note when invalid
/// move-indexed records were dropped.
pub(super) struct LoadedCache {
    pub cache: ToolpathCache,
    pub note: Option<String>,
}

/// Build a [`ToolpathCache`] from `dto`. If any move-indexed record
/// (`comps`, `probes`, `threads`, or `plasma`) fails its sanity check
/// against the loaded moves, drop the invalid record and return a note
/// so the caller clears the operation stamp.
pub(super) fn load(dto: &PathDto, op_name: &str) -> LoadedCache {
    let mut path = Toolpath::new(dto.moves.iter().map(|m| m.to_move()).collect());
    path.cycles = dto.cycles.iter().copied().map(CycleDto::to_cycle).collect();
    path.notes = dto.notes.clone();
    path.comps = dto
        .comps
        .iter()
        .map(CompSpanDto::to_span)
        .filter(|c| c.is_sane(&path.moves))
        .collect();
    path.probes = super::touch_dto::load(&dto.probes, &path.moves);
    path.threads = dto
        .threads
        .iter()
        .filter_map(|t| t.to_cycle(&path.moves))
        .collect();
    path.breaks = super::break_dto::load(&dto.breaks);
    path.plasma = dto.plasma.as_ref().and_then(|p| p.load(&path.moves));
    path.skipped = dto.skipped;
    path.lost = dto.lost.clone();

    let mut dropped: Vec<&'static str> = Vec::new();
    if path.comps.len() < dto.comps.len() {
        dropped.push("compensation spans");
    }
    if path.probes.len() < dto.probes.len() {
        dropped.push("probing touches");
    }
    if path.threads.len() < dto.threads.len() {
        dropped.push("threading cycles");
    }
    if dto.plasma.is_some() && path.plasma.is_none() {
        dropped.push("plasma cut record");
    }

    let note = if dropped.is_empty() {
        None
    } else {
        let what = dropped.join(", ");
        tracing::warn!(
            op = op_name,
            dropped = %what,
            "cached path records failed sanity check on load; operation marked stale"
        );
        Some(format!(
            "operation '{op_name}': dropped invalid {what} on load; generate the operation again before posting"
        ))
    };

    LoadedCache {
        cache: ToolpathCache::new(path, dto.warnings.clone()),
        note,
    }
}
