## #8151 - One function gives the speed and the feeds of an operation

**What was decided** (owner, 23 to 26 Dec): each speed and feed is typed, or it
follows. What is stored of a typed one is what it means, not a result.

1. A typed speed means a surface speed, a typed feed a feed per tooth (per
   revolution for a drill). Both are kept exactly, from the tool and the speed at the
   moment of typing. The number as it was typed is kept too, for the page.
2. The numbers of an operation are made from that at each change that lands: another
   tool, another material, an edit of its tool, a paste. The speed is that of the
   typed surface speed, at most the maximum of the machine. A feed is the typed feed
   per tooth at the speed that runs, then the limit of the axis, then rounded down.
3. A typed speed or feed never goes up by itself: not above the number that the last
   landed change left. Typing, "Use suggestion" and Undo raise it. The operation page
   that is open is no landed change: each tool is tried from the numbers of before the
   first try, and the first tool gives them all back, the typed steps too.
4. One that nobody typed is the pair of the tool for the material, at the speed that
   stands.
5. "Use suggestion" states the speed and the feed: in the row of the tool, or typed
   where the operation has its own speed.
6. Another machine changes no number and stales no path (#1241): the post names what
   is over its limits. Generate takes the numbers that stand: the page, the document and
   the program have the same ones. The page says what the tool gives on this machine.
7. A tool states a speed and a feed per tooth: where its speed alone is given (the row on
   the operation page, a patch with `rpm`), its feed follows, up and down. A speed and a
   feed that are given together stand as they are: the tool editor with "Hold feed", a
   patch with `rpm` and `feed`.
8. A Drill and a Thread get at most what their tool states: the post refuses more. A
   tapping cycle feeds at pitch x speed and is not touched.
9. In a project of before each number counts as typed with the tool of now, at the
   highest speed that it can have had. That is worked out at the first change and then
   kept, also where the change moves no number. Nothing moves when a file opens.
10. The maximum chip load that a tool states (#6137) holds each feed that the program
   gives: a new operation, another tool or material, a typed speed, "Use suggestion", and
   the plunge feed. A typed feed over it stays, and the post names it as it names one over
   the chip table: a warning, and a refusal over two times the maximum.
11. The numbers in a file win over what it says beside them. A speed or a feed that is not
   the one that its last change left counts as typed as it stands.

**Limits are ceilings beside a typed number.** None of them replaces what was typed. When
one goes, the typed surface speed or feed per tooth counts again at the next change, up to
the ceilings that are left.

| What was typed | Ceiling | What lifts it |
|---|---|---|
| speed, feed | the number that the last landed change left | typing, "Use suggestion", Undo. Not a try on the open page |
| speed | the maximum of the spindle | another machine, at the next change |
| feed | the limit of the axis that it drives | another machine, at the next change |
| feed of a Drill, a Thread | the feed that the tool states for the material | another tool, material, or an edit of the tool |
| feed that was typed on another tool | the chip table of the material and the maximum chip load of the tool: over one of them the own feed per tooth of the tool counts | another tool, material or speed with which the typed feed per tooth is inside both |


**Where:** `app/src/operation/landing.rs` (`land`) with `numbers.rs` (what the tool gives)
and `intents.rs` (what a typed number means); the tries of the page in
`app/src/tool_change/tries.rs`. Each door asks `land`. The command history asks it for each operation
whose tool or material a command changed beside it, and moves the ceiling of rule 3,
there alone (`app/src/commands/follow.rs`): a new command cannot go round the rule.

**Taken unattended, inside those rules:**
- With a smaller tool a typed speed stays (S3820, not the 6366 rpm of Vc 120), and
  the line says so: rule 3 goes before the surface speed.
- A typed number lands as it is typed, also over a limit, and the post names it, as
  before. The next change that lands holds it.
- A lower speed takes each feed along, also where the user types that speed.
- Under 1 mm/min nothing is made up: the edit of a tool is refused, and the post
  names the operation, for a feed that it runs (a post writes whole mm/min).
- A speed under the slowest one of the machine is not raised: the post names it.
- A machine that does not run an operation (a lathe under a pocket) moves no
  number of it: the post names the operation, and the first machine finds it as
  it was.
- A tool that is held to the machine (#6878) keeps its feed per tooth, by the function
  that a tool from the catalog has (#6537, `held_feed`), and a tool that is added is
  held with the row of the material in force.
- A step that a row gave goes with its tool and its material, also in a Face and a
  Multi-Axis Rough.
- With another tool, a typed feed over the chip table of the stated material
  gives way to the own feed of that tool, with a line. What was typed stays beside it
  (the table above). On the tool that it was typed for, the check of the post judges it,
  as before.
- The other feeds that an operation states (ramp, entry plunge, finish, boundary)
  follow the rule of a typed feed. Retract and "Auto" feeds do not move.
- A tool without a stated number of flutes: the feed per revolution stays.
- The typed stepover of a Face is a share of the cutter and keeps that share.
  Other typed steps: `8143-typed-numbers-are-remembered.md`.

**In the file:** one optional field beside the marks of #8143, `origins.intent`: for
each typed speed and feed the number as typed, what it means, the ceiling, and whether it
was typed on another tool. The
speed and the feeds of the operation stay in the file as they were. An older build
ignores the field and posts the same numbers: no version bump.

**Why:** the same rpm on another diameter is another cut, and the same mm/min
with half the flutes is twice the chip. A feed that is left from another tool
breaks the new one, and without a stated material no check stops that.

**The catalog:** thirteen shipped milling cutters stated more than the top of
our own chip table for aluminium, four of them more than the post accepts there.
They state the top of the table now (`assets/tools/SOURCES.md`). Thus a new
operation with a shipped tool is not refused for its feed in any material.

**Dropped:** to store the surface speed and the feed per tooth in place of rpm
and mm/min. An older build could not read the file. Also dropped: a record of the
speeds and tools of before, which went stale in one door after the other.

**Cost to change later:** one function, with its tables in
`app/tests/tool_change.rs` and `app/tests/number_doors.rs`.

**A typed feed over the feed per tooth of the tool:** the number stays, and the
page says it beside the cutting data: "0.076 mm/tooth, EM-0600-4FL states 0.047".
It is a note: it changes no number and stops nothing, and it also speaks where no
material is stated. A tool without a feed or a speed gives no note.
