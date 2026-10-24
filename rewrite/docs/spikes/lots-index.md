# Complete Lots ordering and index sorting

This is a separate follow-up to the frozen cash patches. Those three patches, ledger `8c57e2d1284a8c2f7947abc756c00c3f07366ec149ab1b1214b23f72d5e1c9e1`, their timing source, and compact cash proof SHA `28d52dd5dd9f6fd7bef6bec3e69bfbac0317ff45b62a66a85458e193d64da2b4` remain unchanged. Main was never written by this spike.

Apply `04-complete-lots-order.patch` after the frozen cash proposal, then `05-index-lots-sort.patch`. Both are relative to `rewrite/`. Patch replay reproduces every final changed file exactly. Changed-file hashes are in `final-source-hashes.json`; exact full-kernel source checkpoints used by binaries are recorded separately. The complete-key checkpoint is `813513a98c94b24450453468fbfb775a39c7d90b0bcd67bfb54189b3c6f5d1a7`; the final index checkpoint is `619551c9494f6c7c704a925ae7329c470ca4363658bb3362d7b6f3d6032d1429`.

The frozen key compares monetary values numerically, so values such as 20.0/20.00 and positive/negative zero can compare equal while serializing differently. The pinned Decimal serializer preserves `0.00` versus `-0.00`. Changing sort elements from 68-byte Lots to 8-byte indices can therefore reorder visible ties. The original 21-row/seed 0/row 11 counterexample is preserved. The actual Lot/Money probe reproduces it and verifies 3,920 generated arrays with the complete key. A new actual-query regression models 21 pieces of one acquisition, including scale and signed-zero scenarios: it fails against the frozen production comparator and passes both follow-up variants. That expected failure is preserved, not normalized away.

Patch04 retains the entire old ordering prefix and appends a nested representation tuple after numeric quantity/basis: quantity scale/sign, basis scale/sign. Equal complete keys imply identical visible rows and row metadata. Existing fields already determine account/unit text, acquired date, tie identity/text and anchor; basis unit is table-global and Row.location is always None. Held date and wash mark were already included. This is an explicitly stated ordering refinement, not a physical-slot tie-break. It adds 7 production lines plus the regression test.

Patch05 adds one crate-private tracked-index iterator reused by Run::lots and the query. The query retains Vec<usize> and borrows the existing columns; no second lot model, pointer-rich reference array, persistent cache or per-row heap allocation is introduced. The final comparator is lexicographic and lazy: later columns, including quantity/basis and representation metadata, are read only after earlier key fields tie. It adds 14 production lines after patch04; both patches together add 21. Filtering and financial output fields are unchanged.

Exact optimized proof covers 81 books: the frozen 77-book corpus plus16/21/1,000/10,000-lot fixtures. **All 1,539 serialized tables**, including target/owner/previous-day variants, full Runs including storage and complete tracked metadata match byte-for-byte against the separately stated complete-key baseline. No current corpus report changed from frozen cash to the complete key. The21-row regression separately establishes why the old contract was incomplete. Complete metadata includes quantity/basis representations, held dates, wash flags, ties and provenance. No financial rows are normalized or regrouped.

Both complete-key and final index workspaces pass 389 workspace/all-target tests serially, strict workspace/all-target Clippy and fmt. An initial shared ENOSPC interrupted Clippy; those logs remain. The unchanged scalar-allocation test also once observed 4 allocations under the initial workload. The same executable SHA `2a2ed64b4c8950232cc41228ee08618f951eb47e03827691c00b033e4288c86d` passed both direct default and serial reruns, and final required workspace checks passed serially. No expression code, assertion or warmup was changed. The original failure is retained in evidence rather than being treated as an optimization result.

| Complete query allocation | Copied Lots | Indices |
|---|---:|---:|
|10,000 rows: allocated bytes|5,111,928|4,128,888|
|10,000 rows: temporary bytes deallocated|1,114,112|131,072|
|10,000 rows: allocations/reallocations|4/38|4/38|
|Filtered10,000-lot view: allocated bytes|1,613,944|630,904|
|Filtered view rows|1,250|1,250|
|Family148-row query: allocated bytes|79,992|64,632|

The10k query saves 983,040 allocated bytes (19.2% of the complete query); temporary sort payload falls 88.2%. The filtered query saves 60.9%. Output-vector capacities, actual table hashes and allocation counts remain equal. All 17 original project allocation records plus synthetic/filtered cases are included. Empty reports remain unchanged. These are actual complete-query allocations, not an isolated payload estimate or a peak-RSS claim.

Final uninstrumented complete queries used an already evaluated immutable Snapshot, one pinned CPU, six alternating version pairs and seven samples per invocation. All six agents confirmed idle before this final window; all holds were explicitly released afterward. The recorded compiler/toolchain is unchanged from the cash proof. Units below are microseconds.

| Workload | Complete-key baseline | Lazy indices | Observed change |
|---|---:|---:|---:|
| examples/04-freelancer | 4.209 | 4.016 | -4.60% |
| examples/05-family | 31.058 | 28.492 | -8.26% |
| examples/08-expat | 2.981 | 2.620 | -12.10% |
| examples/10-budgeter | 2.934 | 2.758 | -6.01% |
| synthetic/16 | 1.865 | 1.705 | -8.58% |
| synthetic/1000 | 331.363 | 307.205 | -7.29% |
| synthetic/10000 | 4888.400 | 3799.959 | -22.27% |
| synthetic/10000-target | 3316.602 | 3150.563 | -5.01% |

These are one-machine observations, not performance guarantees. An earlier eager index-key prototype genuinely regressed (family +12.5%, filtered 10k +24.3%). Its source, exact binary hashes, raw measurements and outputs are preserved under eager-index; the final lazy comparator removes unnecessary column gathering rather than hiding that result. No further tuning rounds were performed.

The compact proof uses clean actual source snapshots and relative reproduction scripts. Raw captures are content-addressed only to deduplicate byte-identical files: `evidence/raw-captures.json` maps every logical capture to its original byte hash and compressed blob. This encoding does not change whitespace, financial strings, rows, metadata or order. Original unencoded captures remain outside the compact bundle. Sources, systems and fixtures are retained; targets, binaries, node_modules and generated web assets are excluded. The first cash bundle stays separately frozen.
