## #7633, #7017 - The Setup home: one page for a setup

**Decided.**

- A setup has one Properties page with five fold groups in the order of the work: Machine, Stock, Work zero, Tools, Workholding. It is the page of the setup row and the page for no selection. The "No operation selected" page and the separate pages for the stock, the work zero, the tools and the fixtures go.
- A group hosts the body of the page that it replaces. No command, refusal or check changed with the move.
- What a job needs now and then is behind "Advanced" in its group. The part orientation comes first in "Work zero", because a second setup starts with it.
- At most two groups are open; a third one folds the oldest. A link that names a group (a Browser row, an Issues button) opens that group and scrolls to it. Which groups are open is view state: no undo step, not saved.
- The groups come from a table by machine kind (`setup_home::groups_for`, a match without a rest arm). All kinds share one table now; turning, wire EDM and sheet work can get their own bodies later.
- The setup row in the Browser activates its setup, as each row under it did. The bodies edit the active setup, and a page of another setup would only offer "Make active".
- A click on a row of a setup selects the thing of that row: the stock, the work zero, or nothing for the setup itself, its tools and its fixtures. Delete acts on it, so an operation or a pause that was selected before is let go. The operation that Delete acts on is always marked.
- A click on an operation or a pause activates no setup, as before. The page of a setup that is not active says so and draws no field; with more setups the header of the page reads "Active setup".
- A click on a row opens its group, also when the user folded it. The page follows the target and its setup, so the Work zero of another setup opens too.
- What holds for the page holds at each group of it: the note in Issues for a stock that cannot be taken over, the picture of the incoming stock, and the text form of the stock (`setup_groups::page_setup`).
- The page has no Close button: closing it would show the same page.
- The verbs of a setup are in the "Setup actions" menu of the page header. An item that cannot run says why on hover.

**Considered and dropped.** One long page without folds: the work zero alone is taller than a 1366 x 768 window.

**Cost to change.** The table in `setup_home.rs` and the bodies in `setup_home/bodies.rs`.
