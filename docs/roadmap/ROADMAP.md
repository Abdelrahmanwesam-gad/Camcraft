<!-- Written from roadmap.toml by a tool. Edit the TOML, not this file. -->

# CamCraft roadmap

Each cut has a label, such as `v0.35.0`, on its issues and pull requests, and the label decides what is in it. The groups of a cut are its order of work. The issue numbers of each group are in [roadmap.toml](roadmap.toml), the reasons in [DECISIONS.md](DECISIONS.md), and what is good enough for each subject in [SUBJECTS.md](SUBJECTS.md). An open P1 or P2 is always picked first.

| Cut | Status | Entries | What it brings |
|---|---|---|---|
| [Cut 0.34.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.34.0) | active | 22 | The cut that is made now. The split point is bbf57640d2. New work does not go into this cut, only cut fixes. |
| [Cut 0.35.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.35.0) | active | 194 | The open P1 and P2 defects, the pull requests that are already written, the P3 defects of wrong paths and missed checks, and 2D Contour complete on Pathplanner V2. |
| [Cut 0.36.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.36.0) | next | 168 | Pathplanner V2 for all 2D operations (2D Pocket, 2D Adaptive, 2D Offset and the other kinds), the P2 and P3 defects that are left, and safe G-code for the common controls. The defects of the old path planner are one group: what V2 replaces can be closed. |
| [Cut 0.37.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.37.0) | later | 160 | Simulation and verify, import, setup and workspace, 3D quality, one command path for the app (Session API), and Pathplanner V2 for drilling, probing and sheet profiles. |
| [Cut 0.38.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.38.0) | later | 169 | Pathplanner V2 for turning, 3D Finish, EDM and multi-axis, then turning and mill-turn, sheet cutting and nesting, multi-axis, MCP, build and process. |
| Later: in no cut yet | later | 294 | Open issues that no cut has, by subject, then by priority, then the oldest first. Parked issues are not worked. |

## Cut 0.34.0

It is in its release tests.

1. In this cut (22)

## Cut 0.35.0

Safety first, then the work that is already written, so that the number of open pull requests goes down.

1. P1: unsafe or wrong output (35)
2. P2: main broken, or a regression with no workaround (13)
3. Open pull requests (85)
4. Bugs without a pull request: wrong path, missed check, stale result (28)
5. Bugs without a pull request: a correct job is refused, does not end, or cannot be set up (26)
6. V2 path planner: complete 2D Contour (4)
7. Added after the plan (3)

## Cut 0.36.0

The 2D operations are the most used ones, and V2 (#4023) blocks the 3D, turning and multi-axis work.

1. V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) (52)
2. Safety gaps, other P2 and P3 work (71)
3. Safe G-code for the common controls (16)
4. 2D quality (11)
5. Old path planner: drop what V2 replaces (18)

## Cut 0.37.0

With correct 2D paths and safe G-code, a user must next be able to trust the simulation and finish a job in the app.

1. V2 path planner: drilling, probing and sheet profiles (step 6) (14)
2. Simulation and verify (22)
3. Import, setup and workspace (42)
4. 3D quality (14)
5. One command path for the app (Session API) (5)
6. Asked for by the maintainer, not on the roadmap yet (19)
7. Surface and tooling, not on the roadmap yet (44)

## Cut 0.38.0

These need the kernel stages of the cuts before.

1. V2 path planner: steps 7 to 10 (52)
2. Turning and mill-turn (12)
3. Sheet cutting, nesting and EDM (33)
4. Multi-axis (23)
5. MCP, build and process (49)

## Later: in no cut yet

An issue gets a cut when the plan of the next cut is written.

- Path kernel and 2D milling (34)
- Safe G-code for the common controls (80)
- Simulation and verify that tell the truth (34)
- Finish a job in the app: import, setup, workspace (53)
- 3D pocket and finish (14)
- Turning and mill-turn (3)
- Sheet cutting, nesting and EDM (12)
- Multi-axis and rotary (15)
- More machines and posts (26)
- MCP, scripting and AI (4)
- Release, CI and process (18)
- No subject yet (1)

Parked, not worked now: 152.

## When a cut is done

- Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- No open P1 is in the cut without a line under Known issues.
- The release gate is green on the head of the release branch.
- The release pull request has a clean counted review.
- A person or the maintainer session opened the built web app in a real browser.
