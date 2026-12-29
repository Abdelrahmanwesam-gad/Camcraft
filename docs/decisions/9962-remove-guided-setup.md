## #9962 - The window "Guided setup: New setup" is removed

**What was decided.** The row of the setup menu that opened the window, and the
window itself, are gone, in the two places of the menu (the "..." button of the
setup page and the right-click on a setup in the Browser). No other row changed.
The setup page answers the same questions in its groups Machine, Stock, Work
zero, Tools and Workholding, with a mark for what is open, and "New setup" makes
the setup and opens that page in one undo step. "New setup" and "New setup with
this stock and work zero" are as they were.

**"New setup" opens the page from any page.** The UI owner decided on 29 December that
"New setup" makes the setup and opens its page. `State::add_setup` now opens the page of
the new setup whenever one was made, from a setup page, an operation page or none; before, it
did so only when a setup page was open already, and the ribbon button had its own lines for
the rest (taken out of `Cmd::Setups`). The edits of an open operation page are applied first
(`needs_the_page`: the same door as Save and Post), so nothing typed is lost, the undo of the
new setup is one step, and a refused edit makes no setup and says why. Dropped: leaving the
edits to the frame after the click (the setup would be the first undo step, the edit the
second).

**Why.** Two ways for one job meant two sets of controls to maintain. The UI
owner of the team decided on 29 December to keep the page.

**What stays.** The MCP tools that finish a new setup in one step, and the
commands under them in the app crate (they are the tools' own code, and the app
tests of that command cover the refusals and the single undo step). The "Sheet
job" group of a router. The operation Rotary Guided, which is not related.

**Dropped.** Moving the window's code to a place that nothing opens (dead code).
Keeping the row for a while with a note (a second way for one job).

**Cost to change later.** Low: a new window would be drawn over the same commands.

## #5892, #9962 - The switch of all toolpaths is in the View menu and on the default bar

**What was decided.** The View menu of the bar has a group "Show" with one check row,
"Toolpaths", checked while all toolpaths show. It runs `Cmd::Paths`, the one path of the
command. The default bottom bar gets the button after Frame (`viewport_toolbar::DEFAULT`, nine
buttons with Display ten). The table row is "Toolpaths" in the View menu (it said "Paths" in a
menu that the bar does not draw), so the command search says "View > Toolpaths" and still finds
it by "paths". The three words stay: "Toolpaths" (menu), "Show all toolpaths" (Browser),
"Show or hide toolpaths" (button).

**Why.** The user missed it: since the ribbon became one row (24 December) the switch had only
the View drop-down of the Browser and the command search. The default set of the bar
(`5892`) was view and orientation buttons only; the switch is a view control too.

**Stored lists.** A list that equals the default is stored as "no choice", so a person who
never changed the bar gets the new button. A list that equals the OLD default can be stored
only by a file that is not written by this program; it is a choice and stays as it is. The pill
is ten buttons wide: at 1024 and at 1366 points it is drawn in the window with the Display button
(test `the_default_bar_draws_the_toolpaths_button_at_both_widths`).

**The guard of the visible places** (`tests/menu_ways.rs`) did not catch the loss because it
counted the whole CATALOGUE of the viewport bar (the buttons a person MAY add) as a place; Paths
was in it. It counts the DEFAULT bar now, lists all commands without a place at once, and the
Display menu rows are named in `OTHER_PLACES`. Three commands have no drawn place: Back view,
Left view and Bottom view (they are in the catalogue of the bar only); they stand in
`SEARCH_ONLY` with that reason until the owner decides.
