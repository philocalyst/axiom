# Borrow the queue's existing order

Project-level `on flow` laws previously searched every pending task before
inserting each law. With many laws on one movement, this repeated work was
quadratic. Routing now searches the completed endpoint's sorted task slice and
remembers the last eligible owner binding within the current endpoint. Both
use the same ordering already required for execution.

The slice contains only this event's law tasks. Ancestor tasks, sibling events
and pending flushes stay outside it. Each rule has one trigger, owner bindings
are ordered, and a movement has at most two endpoints. These construction
rules make another retained index unnecessary. First eligible temporal
bindings, scoped watched places and execution order remain significant.

The sorted suffix still needs duplicate removal: multiple temporal bindings
can cover one event, including non-Post triggers. Standard `Vec::extract_if`
replaces the manual compaction loop, skipping empty and singleton suffixes.
There are no new heap structures, financial fields, dependencies or APIs.
Shipping source grows by 14 physical and nonblank lines; this is a complexity
improvement, not progress toward the half-size source target.

Two test-only copies of the previous router and its independent sorting
closure compare complete task frames and order across owner, endpoint,
temporal-window and purpose-projection cases. An isolated comparison retains
128 complete financial/source results and 2,176 complete typed tables exactly.
Three warmed allocation pairs and the measured public layouts are unchanged.
The composed workspace passes 1,337 native tests and 1,186 serial tests, plus
nine doctests in each configuration, strict Clippy and formatting.

Matched optimized core drivers measured a 21.03× fold improvement for 8,000
project laws over 64 receipts, and 5.10× for that complete driver process.
All 84 large-workload runs retained identical complete result hashes. Scoped
controls and smaller ordinary workloads are recorded separately, including
small regressions and noise. These driver results are not shipping CLI
measurements or a universal speed claim. Actual application measurements and
release evidence belong in the current verification checkpoint.
