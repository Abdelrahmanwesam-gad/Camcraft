## #9569 - Places that are not applied follow the part

**Decision.** The places of an operation page (a hole list, a start point, the
ends of a slot) belong to the source on which the user made them. The page
remembers how that source lay. The document changes while the commands of a
frame run; as their first and last step, the page moves to where that source
lies now, with the carry of the stored operation (#8412). So the window takes a
click or a number only on a page that stands on the part. A page that waits to
be applied, and an Apply or a hole pick that waits in the queue behind an Undo,
move in the same way before they land; a list of "Detect holes" is read again.

**One question decides** (`PagePlaces::lies`): does the place lie on its source
as it is now?

- The source did not change: yes. Outlines count by their lines, not by their
  layer.
- A new version of the body, or another drawing: each hole has to be a hole of
  it (below), and the outline nearest to each point has to
  be the one that was there. So a change elsewhere takes no place away.
- Another tilted plane, another body, or a carry that is refused: no.

Yes: the place stays, and all places of the page stay together. No: the stored
places are back, and that is an edit of the page. So each way to a program lands
it, and the operation gets a review note: the post waits until the user picks
again or confirms. No status line is the only word about it. The note names what
was lost (holes, start, exit, or points and tabs), and only the same thing
answers it. "Discard edits", and an Undo of the Apply that landed the loss, are
the user's own way back to the stored operation, so they leave no note.

**Another Source.** A list belongs to the source on which it was made, until it
is applied or made again. The same part by another name (its edges, the stock
round it) is the same source. Another plate that has a hole at the same place is
not. An operation whose hole list is not
on its Source gets a review note, by each command that gives a Source: "Detect
holes", a list that is on the Source, or the user's confirmation answers it. A
hole of the Source counts when its axis is there within 0.02 mm, the tolerance
of the recognition, and one step of it has the radius of the list; a thread may
differ by its pitch. A cross hole counts by its depth too. A drawing is not
judged, because its holes are not recognised. The ends of a slot
are typed numbers and are posted as the page shows them; Generate judges a start
point that is far from the path.

**The notes** are review notes that a project file has already. So the file
needs no new version, and an older file opens and posts as before.

**Agents.** Each tool that is not on the list of the tools that only read waits
until a number that is being typed is in the page. The list is at that door and
says nothing about approvals. A tool that nobody classed waits.

**Dropped.** To apply the page before an Undo: it adds a step to the history,
and the Undo then takes the edit back instead of the turn. To drop every edit:
it loses numbers that have no place. To go back to the stored places with a line
in the status: Generate writes over that line. To compare outlines by their id:
it names the layer. To keep the places that lie on the part beside one that does
not: a later step, because it is comfort and not safety.

**Cost to change later.** One function (`PagePlaces::follow`), the question
above, and the lists of places in `take_places` and `points`. A new kind of
operation fails a test until it has a line there or is named with its reason.
