# UI
**Paths:** `crates/ui/**`, `crates/ui-kit/**`, `crates/i18n/**`, `assets/ui/**`, `assets/themes/**`, `assets/i18n/**`, `docs/ui/**`
**The look:** `docs/ui/design.md` is the law, and `docs/ui/structure.md` says which surface shows what. Do not judge the look by your own taste.
The UI owners `qsmits` and `sn3ro` decide it. A change of look or layout needs their `UI look: OK` for the current head (`docs/process/merge.md`).
**Promise:** the window shows the document as it is now. An edit goes to the thing that the user edits, and no edit is lost without a word.
**Flow:** field -> draft (`op_draft.rs`) -> Apply -> a command in `commands::History` (`actions.rs`) -> world -> `operation_state::Word` on the page.
Generation runs in `gen_worker` and the post in `post_job`. A result lands only if the inputs are still the same.
**Who reads its result:** no other crate. But the UI can give a wrong input to all areas, and a wrong "ok" to the user.
**Came back more than once:**
- A typed number or a pick went to another operation, tool, tab or setup: #8935, #8980, #9162, #9179. Ask: what ends the edit when the page changes?
- Delete removed the model behind an open window or prompt: #8476, #8574, #8747. Ask: does the new window own the keys (`key_owner`)?
- Escape wrote the number, or Close lost it with no word: #8205, #8224, #8276. Ask: what do Escape, Close and a loss of focus do in this field?
- A still frame computed again: #2247, #2248, #2249, #2250, #8577. Ask: what is the cache key, and is there a counter test?
- The screen kept an old value after a change: #8490, #8660. Ask: does the key hold each input, also a file on the disk?
- The screen said ready or passed, but the check failed or did not run: #7037, #6238, #7058. Ask: is the verdict from the post's own function?
- The view did not turn with a tilted or rotary operation: #2389, #2416, #6290, #6327. Ask: is there a test with a tilted axis?
- Text had too low contrast in a theme: #4537, #4612, #6623. Ask: is each color a theme token, checked in each built-in theme?
**Rules:** a reason text is only in the Issues card, with the one exception in `design.md`. One field for one value. A refit keeps its tests.
**Laws:** `crates/ui/AGENTS.md`; in `egui_app`: `tests/structural.rs`, `tests/frame_cost_caches.rs`, `tests/armed_picks_walk.rs`, `key_owner_tests.rs`,
`escape_tests.rs`, `layout/form_seam_tests.rs`; `crates/ui-kit/tests/contrast.rs`.
