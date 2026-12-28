## #9146 - a fixture drawn on both sides is a sheet when the second copy uses other facets

**What was decided.** `FixtureMesh::has_sheet` no longer asks for the
opposite cycle of the same corners. A facet is a sheet when both samples
off its centre are outside the mesh. Each sample stands at least 0.002 mm
off the facet, or at the mesh pad reach when that is larger. That crosses
the 0.001 mm skin and stays inside a closed solid of 0.02 mm and of 0.05 mm.
A face shared by two bodies still has steel on both sides, so it is not a
sheet. The post already names a sheet as not judged; this makes the other
diagonal and the 0.001 mm smaller copy take that path.

**Why.** The corner-key pair missed both of those copies, and the job
posted with no word. The pad-only reach, measured on this branch before
the 0.002 mm floor, closes the other diagonal and still leaves the
0.001 mm copy silent: the sample lands in the gap, which reads as steel.

**Considered and dropped.** Leaving the 0.001 mm row under "Limits" of
#9034. The issue asks that row named as not judged, or refused. Refusing
the mesh in `FixtureMesh::build` was dropped too: the double shell is
closed, and the gate already has the not-judged line for a sheet.

**Limits.** A closed solid thinner than 0.002 mm at a facet centre reads
as a sheet. On a mesh whose pad reach is larger than 0.002 mm, that reach
is the bound. An open mesh still fails to build and is not judged without
this test. No import was found that emits this mesh, so the issue stays P3.

**Cost to change.** One constant in `sheet.rs`, and the two pins.
