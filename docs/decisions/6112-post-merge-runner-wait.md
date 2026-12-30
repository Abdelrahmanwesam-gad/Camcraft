## #6112 - A `verdict` job can wait for a runner

**What was decided.** The delay is accepted and written in the header of
`post-merge.yml`. No job changes.

**Why.** A job of a newer run can take a free runner first. The `verdict` of an
older run then waits until a runner is free again. The result comes late, but it
is not lost, and the report script goes by the order of the commits.

**Measured** (GitHub run records, 60 newest runs of pushes to `main`,
2026-12-29T06:24:00Z to 2026-12-30T16:42:07Z, four runners with the label).

- `verdict`: 58 jobs, the longest wait for a runner was 0.1 minutes.
- `report`: 58 jobs, the longest wait was 0.1 minutes.
- Gate lanes: 120 jobs, the longest wait was 6.8 minutes.

**The other two points of the issue** are on `main`: `queue: max` on the `report`
job (#8045) keeps each waiting report, and `post-merge-report.sh` skips a commit
that is older than the last reported one.

**Considered and dropped.**

- A runner for `verdict` and `report` only: it takes a runner from the lanes to
  remove a delay that the runs do not show.
- `verdict` on a runner of GitHub: it uses billed minutes.

**Cost to change later.** Small: a runner label in two jobs.
