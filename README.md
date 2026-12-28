# Inputs of the replay of PR #9667 (issue #3557)

This branch has the inputs and the outputs of the replay table only. It is never merged.

| File | Content |
|---|---|
| `cases.txt` | One line for each case: name, head commit, base commit |
| `replay.sh` | Runs the three plans of each case as dry runs. No test starts |
| `table.py` | Makes the rows of the table from the outputs: `python3 table.py <folder>` |
| `table.md` | The rows that it made |
| `out.tar.xz` | The plan output of each case: `.old`, `.new`, `.wide` |

Case names: `t<N>` is train N, `m<N>` is the merge that red run #N tested, `b<N>` and `p<N>` are the change of that number.

- Planner "old": `xtask` of `main` at `acf823114c21068c65a3e2fccdef5350f2d2bf30`.
- Planner "new" and "wide": `xtask` of the head of PR #9667, `6b2f07e86ed7c08bea153472f8b838da7888d7f3`.

The local folder names in the outputs are replaced with `<tree>`. Nothing else in them changed.

To do it again: build each planner with `cargo build --locked -p xtask` at its commit, keep a copy of `target/debug/xtask`, then
`bash replay.sh <worktree> <old planner> <new planner> <out folder>` and `python3 table.py <out folder>`.
