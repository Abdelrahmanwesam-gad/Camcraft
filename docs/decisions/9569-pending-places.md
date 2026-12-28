## #9569 - Places that are not applied follow the part

**Decision.** An operation page remembers how the part lay when it read its
operation. The document changes only while the commands of a frame run. As
their last step, the page and the operation that it was read from move to where
the part lies now, with the carry of the stored operation (#8412). So the
window takes a click or a number only on a page that stands on the part. Pages
that wait to be applied, an Apply or a hole pick that waits in the queue behind
an Undo move in the same way before they land. A call of an agent that can move
the part waits until a number that is being typed is in the page.

A page has two lies of the part: one for places in a tilted plane, which stay
as a setup turns, and one for all other places. If one of the pending places
cannot follow, the page takes all the stored places and the status line says
so. A list of "Detect holes" that waits behind an Undo is read again. When the
part gets another shape, its pending places are dropped in the same way. Everything that is not a place stays: feeds, depths, tab widths, tolerances.

**Why.** The three-way merge kept a pending list as it was typed. After an
undo of a turn the old position can be another hole of the same size, and no
check can see that. The holes are read where the part lies now and are taken
back to the old position: that costs nothing until a page with pending places
sees a turn.

**Dropped.** To apply the page before an Undo: it adds a step to the history,
and the Undo then takes the edit back instead of the turn. To drop every edit:
it loses numbers that have no place. To store a lie of the part with each
single place: all places of a page stand on the same part at the end of each
frame, so one is enough. To keep the places that can follow beside one that
cannot: a later step, because it is comfort and not safety. A page whose Source
was changed too takes the stored Source and places when the part turns: nothing
says how the other body lay before.

**Check.** In a debug build each run of commands looks if the page stood on the
part, and if no command made a place before the last step. So a door that
breaks the rule stops the tests that go through it.

**Cost to change later.** One function (`PagePlaces::follow`) and the list of
places in `take_places`. A new kind of operation fails a test until it has a
line there or is named with its reason. No project file stores any of this.
