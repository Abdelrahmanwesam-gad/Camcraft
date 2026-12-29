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
