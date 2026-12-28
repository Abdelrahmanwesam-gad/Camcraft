## #9569 - Places that are not applied follow the part

**Decision.** An operation page remembers how its source lay when it was read.
The document changes while the commands of a frame run. As their first and
last step, the page moves to where its source lies now, with the carry of the
stored operation (#8412). So the window takes a click or a number only on a
page that stands on the part. Pages that wait to be applied, and an Apply or a
hole pick that waits in the queue behind an Undo, move in the same way before
they land; a list of "Detect holes" is read again.

- **The source that the page shows counts**, also one that is chosen and not
  applied.
- **The places of a page are one.** If one of them is pending and the source
  moved, all of them come from the page: never one end of a slot from the page
  and one from the document.
- **Another plane, body or shape: do not calculate.** The page takes the stored
  places back and the status line says so. The same holds for a place that
  cannot follow. Everything that is not a place stays: feeds, depths, widths,
  the chosen Source.
- **A hole list that is not on the new Source makes the post wait.** The stored
  list is no answer: it is of the Source before, and can have a hole that the
  user took off. So the list stays as the page shows it, with a review note and
  the same words in the status line. "Detect holes", a list that is on the new
  Source, or the user's own confirmation answer the note. Each command that gives
  an operation a Source asks. The holes count by their own geometry: a copy at the
  same place, the same body by its edges, or the stock round it does not ask. The
  note is one of the review notes that a project file has already, so the file
  needs no new version, and an older file opens and posts as before. If the new Source moves before Apply, nothing says
  where a hole goes, and the list is empty. The ends of a slot are typed numbers
  and stay; a start point that is far from the new path is refused by Generate.
- **Only geometry counts as another shape**: the faces of a body, or the
  outlines of a profile that the source reads. An empty layer changes nothing.
- **Each tool of an agent that is not on the list of read-only tools waits**
  until a number that is being typed is in the page. So no tool that moves a
  part can be missing.

**Why.** The three-way merge kept a pending list as it was typed. After an
undo of a turn the old position can be another hole of the same size, and no
check can see that. The holes are read where the part lies now and are taken
back to the old position: that costs nothing until a page with pending places
sees a move.

**Dropped.** To apply the page before an Undo: it adds a step to the history,
and the Undo then takes the edit back instead of the turn. To drop every edit:
it loses numbers that have no place. To store a lie of the part with each
single place: all places of a page stand on one source at the end of each
frame, so one is enough. To keep the places that can follow beside one that
cannot: a later step, because it is comfort and not safety. A list of the
tools that move a part: a new tool would be missing from it.

**Cost to change later.** One function (`PagePlaces::follow`) and the list of
places in `take_places`. A new kind of operation fails a test until it has a
line there or is named with its reason. No project file stores any of this.
