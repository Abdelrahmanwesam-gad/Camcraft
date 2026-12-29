## #9758 - The View menu stands in the bar beside File

**What was decided.** A menu "View" stands in the top bar beside File, drawn
with the kit's own bar control and menu popup, always there (ribbon open or
folded, all cards closed). Its rows are flat: a check row for each card
(Browser, Properties, AI Chat), Ribbon, a separator, the group "Debug"
(Operation graph, Debug info), a separator, "Panel setups…" and "Reset
layout". Theme is not repeated: it is in Settings. Nothing is added to the
ribbon. The two switches of the kit's panel host `live drag` and `float on
empty drop` are on, as in SolidCraft.

**The row "Panel setups…" is there only until the page exists.** The cards
stand in View directly, each with a check; the window of the saved setups is
reached by "Panel setups…" so that #9758 has a visible way to them. The
follow-up change makes the setups (save, load, delete, load at start) a page
of Settings with no switches of the panels, and the row leaves View; the
command search then opens that page.

**The Operation graph and its setting.** The setting "DEBUG Operation graph"
is gone from Settings, and no code reads it. The card is the one truth: the
View row opens and closes it, and a saved setup can hold it open as for each
other card. The stored value in `prefs.json` is not read; the field stays in
the prefs file format of the app crate and is written as off. Removing it
from that format is left for a later change.

**Reset layout.** It gives the layout of a new window: the arrangement of the
engine is replaced by the default, the folds and the card below the view are
forgotten. A test compares the arrangement after the reset with a new window
after cards were closed, floated, folded and resized.

**Visible places.** A test lists each command of the command table with a
visible place, or in a list "search only" with a reason. The list is empty.

**Considered and dropped.**
- A submenu "Panels": one more click for no gain, and the Debug group needs
  the room of a flat list.
- Keep the setting and switch it along from the View row: the card and the
  setting could then differ (the card closed by its x, the setting on).
- A button in the ribbon: the ribbon is for actions (UI owner, 29 December).

**Cost to change later.** The rows are one function (`view_menus::panels`).

## #9759 - The drag of a card shows where it lands

**What was decided.** The two switches of the panel host that SolidCraft sets
are on, always, with no setting: `live drag` (the outline of the landing while a
card is dragged) and `float on empty drop` (a drop on the free view makes the
card float there). The host runs with `Motion::Reduced` since its first
commit (#5229); no decision for it is on record and it is left as it is.

**Why.** Without them a drag shows only the name of the card at the pointer, and
the cards look as if they cannot be docked.

**Considered and dropped.** A setting for the preview: SolidCraft has one, but
the owner wants the same behaviour as in SolidCraft, and a setting would be one
more place for a user to look.

## #9760 - The machine type button is always in the ribbon

**What was decided.** The button (Milling, Turning, Wire EDM, ...) stands at
the left of the ribbon always. The preference "Show machine type on the
ribbon" is gone (the row in Settings, the state field, `mode_pref`'s row). A
stored `showMachineType` key still loads with no note and is not written again.

**Why.** Users did not find how to change to Turning or Wire EDM. The button
changes the machine of the active setup: an action on the job, which the
ribbon rule (actions only) allows.

**Considered and dropped.** Keep the preference and turn it on by default: a
user with `false` stored would still not see the button.

## #9760 - The machine type button is always in the ribbon

**What was decided.** The button (Milling, Turning, Wire EDM, ...) stands at the
left of the ribbon always. The preference "Show machine type on the ribbon", its
row in Settings, its state field and its key are gone. A stored `showMachineType`
key still loads with no note and is not written again. It changes the machine of
the active setup: an action on the job, which the ribbon rule allows.

**The cut label "Chamfer" at 1366 points.** The cause: the width of a button is the
natural width of its text and no more (`kit::button_width`, for example 55.4). The kit
paints the label with no slack, and cuts it ("Chamf…") when the cell is a fraction
narrower than the label at its pixel. Where a cell stands depends on what stands left
of it, so the same cell was whole on `main` and cut with the machine button. The repair
rounds each natural width up to a whole point (`ribbon_row::width_of`); no slack was added
to the room. A longer word in another language gets its own width by the same rule.

## #7698 - The Setup button makes the next setup

**What was decided.** A click on Setup adds the next setup with its own stock and opens
its page, in one undo step (`State::add_setup(false)`); a document with no setup gets its
first one in the same step. The menu of the Setup group is gone: Stock, Work zero and a
setup's row are rows of the Browser, and the commands stay in the command search.
**Why.** The ribbon has actions only (UI owner, 29 December 2026).

## #9761 - The Library menu

**What was decided.** A menu Library stands in the bar beside File and View, from the same
list (`panes/app_bar_view.rs`). Rows: Tools…, Machines…, Post processors…, Fixtures…,
Threads…, Cut recipes…. Each opens the window that exists today, for the active setup (the
implicit one when the document has none). Fixtures opens the insert dialog of the fixture
library. Cut recipes opens the apply window, with no operation: apply is off, rename and
delete work. **Threads is grey** with its reason: the thread library is a part of the
Threading page of an operation and has no window of its own. The Tools button left the
ribbon; Setup, Stock, Origin and Tools are found by the command search as before.

## The window Panel setups

**What was decided.** The window is now a small dialog that asks for the name
(View > Save current setup…). The saved list, Delete, the auto-load switch and Reset are in
View. The command search "Panels" opens the View menu (`State::bar_menu_ask`).
