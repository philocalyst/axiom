# Run-backed payment reconciliation and transfer coalescing

This isolated money slice starts from source snapshot 9a42dcb plus the then-current uncommitted envelope work, pinned by main-source-pin.json. It changes no kernel fields, parser, dependency or rename/LSP consumer. Existing generated-ID ownership/conflict rules still win. Unknown bank IDs can now match ordinary authored committed transfers and known simple deferred payments using canonical account, exact signed amount/unit and a three-day window. Exact dates consume first globally; nearest-day ties choose the earlier day, then earlier written source. Each account side is consumed once, so equal coffees retain cardinality.

Candidate slots refer to the same canonical Identity rows used by BankId aliases. The authored-anchor index contains handles, not copied Events. A small optional bank-observation date phase handles a native receipt whose bank day differs from its authored day. There is no second financial fold: only the existing snapshot Run is evaluated/read, and no inventory motion is simulated by the importer. The complete proposed source is compiled; successful proposal execution is explicitly not guaranteed. API documentation now states that boundary.

New transfers recognized through the existing structured account resolver add their opposite account side to the same planning inventory. Matching opposite observations emit one deferred journal motion carrying both generated bank IDs. The emission plan preserves original input processing/identity-transition/ordinal-hash order; only final journal order is sorted by date. Same-day posted transfers coalesce in either source order. Representable pending/posted transitions can share their existing lifecycle dates. New posted/posted observations on different days require explicit reconciliation because the current authored bank aliases cannot persist two independent posted dates without weakening strict changed-date checks. If that transfer is already authored, native reconciliation accepts the reference three-day bank/book difference.

A native pending match needs a code unique to that eligible source. Uncoded/shared ambiguous controls, partial receipts and unresolved authored money are conservative errors; they never produce a guessed settlement. Native IDs matched to independent authored payments are transient observations within this preview; the importer does not rewrite the receipt to add bank IDs, matching reference's adds-only policy. Newly proposed transfers persist both bank aliases. All normalized observations remain in Import.records, including duplicates and their original party/memo facts.

## Actual reference and cross-host evidence

The actual supplied reference executable 0.3.0 ran 19 independent projects. Raw dry diffs, complete applied files, next dry-run, source text/feeds, checks and balances are preserved. The first 16 scenarios also have complete old/new pure API proposals and executed candidate diagnostics. Additional nearest-date/written-source ties and a structured-party discrepancy have direct reference and candidate probes. Six original standard parsing fixtures and all 19 reconciliation cases run through real native, pure API and wasm32 WebAssembly. Successful proposals compare complete JSON bytes after asserting/normalizing only native input-path provenance; candidate tables/diagnostics compare completely. Rejected cases compare the complete pure/WASM error string and retain native stderr. Ledger revisions remain unchanged.

Ten clean financial cases agree with actual reference balances in every currency: native exact/near, outside window, exact-before-near, equal-payment cardinality, direction, account, unique pending settlement, and both transfer feed orders. Proposed text may retain the rewrite's existing descriptions and generated bank IDs; raw reference text is retained rather than called byte-identical. Two extra tie probes select the actual reference's early/first settlement code.

Concrete observed boundaries and differences are not filtered out:

- Reference drops a matched uncoded pending payment without posting or settling it. Candidate rejects the missing settlement authority.
- Reference can settle 24 from one 12 bank row when two pending 12 sources share only a batch code. Candidate rejects that unsafe one-record multicast.
- Reference's pending→posted opposite-feed example writes only the pending transfer on the first sync and proposes the settlement on the next. Candidate plans the one shared lifecycle in the complete batch and executes the 12 transfer once.
- Reference emits nothing for a zero record. Candidate retains its existing explicit-zero proposal/identity behavior and the unknown-zero source-edit regression.
- Reference coalesces new posted transfers whose bank dates differ. Candidate requires explicit authoring for that case; an independently authored transfer then reconciles both observations without source edits.
- Foreign-unit matching correctly refuses to mistake 12 EUR for an authored 12 USD payment and proposes the EUR observation. The pinned kernel then rejects the unfunded EUR disposal with `insufficient: cannot dispose of holdings that are not present`, while reference permits checking−12 EUR. Native/WASM candidate diagnostics agree. This is an exposed execution-policy difference, not foreign-unit balance parity. Every currency is compared; USD-only equality is not used to hide the missing EUR position.

## Counterparty discrepancy policy

Counterparty agreement is not a native match constraint. Reference World.statement reconciles monetary candidates before others/told recognition, and told skips matched rows. The concrete probe declares client and vendor, authors `Jan5 checking -> client 12 USD`, then supplies the same account/day/signed amount/unit with unambiguous structured party vendor. Actual reference reports no changes, no mismatch diagnostic, and leaves all sources byte-identical. Candidate follows that policy: added 0/duplicates 1/text empty; the authored client remains unchanged; Import.records[0].party remains vendor; there is no relabelling, party correction or mismatch diagnostic. Native/pure/WASM agree. This is amount/date reconciliation of an existing fact, not a claim that the counterparties agree. Full known-as/pattern support is a separately authorized next stage, not a literal-only schema hidden in this patch.

## Ownership and measured costs

396 pinned-workspace Rust tests pass, including 14 new independent reconciliation tests and all 19 identity regressions. Strict workspace/all-target Clippy and formatting pass. Root separately reports 402 integration tests on its newer sparse-storage baseline; that is not substituted for the pinned source measurement.

The focused patch adds 613 physical production lines: preview.rs net0, new inventory module 612, Ledger documentation+1. Nonblank production delta 611. One canonical financial state owns each motion; input binding and plans contain symbols/handles, candidate slots contain exact scalars/source order, and availability uses bounded successor scratch to avoid quadratic scans through consumed equal-price receipts. No Record or Event is cloned by this planner. CSV/tagged readers and their one into_owned result boundary remain unchanged. Bound vectors reserve known statement lengths; plans reserve remaining rows only on actual emission, with no plan allocation for a wholly duplicate batch. Per-line String optimization is deliberately separate.

All allocation workloads use the same pinned core/features and System instrumentation; each has three agreeing samples. Requested bytes measure traffic, not peak memory or speed.

| Preview workload | Before | Candidate |
|---|---:|---:|
|10k all-new rows: allocations|51,474|51,477|
|10k all-new: reallocations|40,099|40,098|
|10k all-new: requested allocated bytes|19,038,291|20,223,875|
|10k all-new: requested reallocated bytes|9,342,983|8,933,368|

Read stays 110,038 allocations/10,019 reallocations. The complete 3,405,717-byte all-new JSON is exactly unchanged, including every ID, SHA256 c94c4b419e08dad089a9540baf7fbadd65f253ebf2c9b91e0addc25fb4d51f4c. Native 10k and 1000 two-sided transfer profiles separately retain cold/warm samples and complete proposal JSON; their before/after outputs intentionally differ because duplicate postings disappear. Existing-run cold evaluation cost is separately visible rather than called zero allocation. Full counters are in comparison.json and before/after reconciliation-allocations.json.

| Semantic workload | Before | Candidate warm | Candidate cold |
|---|---:|---:|---:|
|10k native receipts: allocations|51,476|22,811|22,830|
|10k native receipts: reallocations|40,100|118|118|
|10k native receipts: requested allocated bytes|24,235,631|14,502,597|17,918,575|
|10k native receipts: proposal/duplicate counts|10,000 /0|0 /10,000|0 /10,000|
|1k two-sided transfers: allocations|10,407|9,579|9,597|
|1k transfers: reallocations|8,085|6,098|6,098|
|1k transfers: requested allocated bytes|3,329,345|2,905,700|2,911,662|
|1k transfers: proposal/duplicate counts|2,000 /0|1,000 /1,000|1,000 /1,000|

These compare corrected semantics, not an isolated optimization of identical outputs. Cold/warm complete JSON agrees within each version; the unchanged all-new workload is the byte-identical oracle.


## Scope and reproduction

This is the ordinary-motion slice, not the complete Claude planner. Derived/compound legs and batch totals, FX pairing, promises/claims, gross/fees/categories/assertions, command sources and full pattern recognition remain separate work. Uncovered complex motions can still be offered as new where no existing generated-ID alias establishes ownership; this is not a claim of general reconciliation parity. Existing aliases retain their conservative shape/lifecycle checks. There are no automatic authored source edits or persistence actions.

axiom-motion-inventory.patch is a pure unified four-file export: input preview.rs, new preview/inventory.rs, new reconciliation.rs tests, and only the Ledger method documentation. Root-level --directory=rewrite checks all four paths non-vacuously. python3 verify-application.py actually applies the patch to an isolated repository-root fixture, rejects skipped paths, asserts four changed paths and verifies exact source hashes. python3 verify-comparison.py reproduces JSON, allocation, oracle, counterparty and validation assertions. Both are rerun after portable archive extraction. Helpers and raw programs are included; targets, compiler binaries, registries and broad workspace copies are excluded.

Use a dedicated CARGO_TARGET_DIR. Relevant commands are cargo test --workspace --offline; cargo clippy --workspace --all-targets --offline -- -D warnings; cargo fmt --all -- --check. The archived import_alloc/reconcile_alloc/reconcile_preview examples can be copied into crates/host/examples for measurement and probe reproduction. reference_oracle.py drives the actual supplied reference in disposable projects, checks dry-run source immutability, captures actual application and reimport; candidate_oracle.py reconstructs the same observations for the pure API. Build wasm32 axiom-web, process with wasm-bindgen into web/pkg, build native axiom/preview, then run wasm-reconciliation.mjs CHECKOUT EVIDENCE NATIVE_BINARY PURE_EXAMPLE and the original web/test/import.test.js. Failed helper/fixture-setup attempts remain labelled; they are not used as evidence. All earlier import/kernel proof archives remain unchanged.

## Main integration

The focused motion patch is committed as a9fb3d3 after sparse inference. Main passes 402 workspace tests, strict Clippy and formatting. The [portable proof](../evidence.md#motion-inventory-source-tar-gz), SHA-256 `ca04f6ba8bbf22552b78dd7ff6524fcdcc765855e3075cabb533c8efa27d75ef`, contains 119 focused files with 118 checked manifest entries and an extracted replay of the four-path patch plus complete comparison assertions. It includes 19 actual reference projects/probes and 19 full native/pure/WASM reconciliation cases, plus six standard cases. The isolated report's earlier counts are not substituted for main's test count.
