# Remaining work and retrospective

This is the handoff for the development checkpoint following `c019e6c5658a873916be7a75bb86153342b976a8`. It supersedes descriptions of the *current* state in older validation and parity documents. Their historical results remain valid for their stated versions. The user requested this report and an upstream branch instead of further implementation.

**I have not delivered the requested combination of complete reference parity, complete demo interactions, dramatically simpler code, and half the source size.** There is substantial working functionality and measured improvement, but the latest composed source also needs complete release qualification. This branch is a development checkpoint, not a verified release.

## 1. Source size: the largest missed requirement

The existing source-counter classification, including the then-untracked source files, gives:

| Shipping source | Reference | Current checkpoint | Current/reference |
|---|---:|---:|---:|
| Physical lines | 71,765 | 60,835 | 84.8% |
| Nonblank lines | 65,756 | 60,134 | 91.5% |

The measurement is preserved in [remaining-work-source-size.json](remaining-work-source-size.json). The preceding committed checkpoint was 57,361 physical / 56,699 nonblank lines. Latest feature closure added 3,474 / 3,435. Getting below half the reference requires removing at least another **24,953 physical or 27,256 nonblank shipping lines**, while preserving functionality and readability.

Tests and generated output are already excluded according to the established counter rules. Removing evidence, changing formatting, or hiding code behind generators would not satisfy the request. There is no demonstrated architectural reduction that closes this gap. Small API cleanups cannot account for it. The compiler and ledger files are roughly 5,853 and 6,722 physical lines including inline tests; expression/model code brings those four files to roughly 17,380.

Further structural work should prototype removal of whole semantic authorities: duplicate source interpretation, parallel representations of obligations, bespoke table construction, and repeated selection/validation rules. Require a measured deletion and preservation controls before adoption. Failed reduction experiments establish limitations of those experiments, not impossibility of the target.

## 2. What the latest source actually adds

These implementations are present. Their individual checks and composed native runs do not establish a fresh composed browser/WASM release.

**Property filling and repeated rows.** Cardinality is now `One`, `Optional`, `Some`, or `Many`, eliminating independently mutable minimum/maximum states. Weighted values retain their real names and units. Validation counts values after pairing weights and checks inherited narrowing, dated replacement, and expiry. Repeated rows occupy the existing sorted primary storage, exposed through borrowed cursors; scalar reads reject repeating slots. Cached token boundaries provide precise value locations across comments, CRLF, and interned expressions. Native Slot layout improved, while WASM Slot layout grew slightly. Public `Slot` field changes need migration documentation. A standalone public-API allocation probe for successful filling reads was not completed; universal zero-allocation reads are not established.

**Loan statement reconciliation.** A dedicated diagnostic compares lender statements with the immutable loan schedule separately from posted debt. Missing, short, extra, unknown, and ambiguous causes receive source-linked fixes. Generic assertion diagnostics are deduplicated only for the same discrepancy. Balances and amortization are not altered to match a statement. Seven previously excluded source/protocol cases now have native ports. A lifecycle test now expects a genuine statement discrepancy while retaining its balance checks; this is an intentional diagnostic correction.

**Shared builtin operand contracts.** Analysis and editor expectations share numeric, scalar, amount, date, duration, nominal, unit, schedule, and related descriptors. Facts preserve known shapes without adding retained model caches. Required singleton members contribute their declared shape. Optional/repeated members, unknown receivers, contextual cost/basis, unknown currencies, and expression-valued parameter rows remain conservative. Some proven-invalid inputs now fail earlier than in the reference. This is not a complete contextual type/effect system and does not evaluate calendar numbers, zero divisors, FX availability, or unknown symbolic contents.

**Source-backed Spend/Keep/FI/growth controls.** A typed Planning query is shared by CLI and WASM. Browser controls stage ordinary contracts and amendments; money stays decimal text in JavaScript. Income, spending, saving, external match, emergency caps, residual routing, and security purchases use existing execution. Physical `stock(account, commodity)` prevents valued securities being mistaken for available cash. Account/security goals reuse ownership, prices, and authored growth. FI uses `12 × configured monthly Spend / withdrawal fraction`: an explicit assumption, not a withdrawal guarantee or reserved balance. Preview, Apply, and Undo use the shared source-edit machinery.

**Import semantics.** Fee-aware imports preserve gross/net arithmetic without duplicating quantities. Authored category mappings produce canonical references. Consistent posted balances can produce closing assertions; pending/foreign records, overlaps, and reimport identity receive explicit treatment. The host no longer independently reparses inline formats. Some category behavior completes a route broken in the reference CLI; that is a completion beyond working reference behavior, not exact preservation.

**Document-source sync.** Explicit native `read`/`run` sources produce revision-checked edits, supporting destination templates, parameters, multiple sources, duplicate checks, and idempotence. `shlex` parses direct argument vectors. Compilation, LSP analysis, and browser opening do not execute commands. Grouped insertions use original spans and parse each target once; unchanged documents are borrowed, and adoption reuses the validated compiled program. Native writes stage and attempt rollback. Pure WASM preview/apply APIs exist, but a complete browser document-source interaction and composed worker qualification remain open.

## 3. Verification boundaries and release blockers

The last committed validation boundary is `c019e6c` and its parser/browser evidence. It records 1,353 native tests plus nine doctests, 1,202 serial tests plus nine doctests, strict checks, rebuilt artifacts, 42 Node tests, 994 complete native/WASM tables, worker replay, production hosting, browser editing, and authenticated local browser Git. Those results apply to that checkpoint.

For the latest composed source, execution observed before the environment restart was:

| Check | Observed result | Limitation |
|---|---|---|
| Full native bounded matrix | 1,423 tests + nine doctests; 155 commands passed | Recent raw logs were temporary and are now lost |
| Full serial bounded matrix | 1,249 tests + nine doctests; 139 commands passed | Same limitation |
| Strict Clippy | Stopped at `needless_borrow` in `crates/host/tests/document_cost.rs` | No final strict pass; further failures may follow |
| Individual feature spikes | Focused native/protocol/allocation checks, and some Node/WASM/browser checks passed at their own boundaries | Not composed release qualification |
| Fresh composed release | Not completed | Older generated packages are not current proof |

The first known lint is `Region::new(&ALLOCATOR)` in the allocation test. Fix and rerun; do not suppress it or assume it is the only failure. One forecast-goal test was updated to expect the precise value span instead of the full amendment line, while retaining file/date/unit/winner checks.

The environment restart erased `/tmp`: recent raw logs, private spike artifacts, targets, and an earlier temporary ZIP. Source and committed historical text evidence survived. Latest counts above come from observed execution history, not currently inspectable recreated logs. This evidence loss is an engineering failure I should have prevented.

Release qualification still requires:

1. Formatting, strict workspace/all-target/all-feature Clippy, native and serial matrices, with durable compact logs.
2. Native CLI/preview, serial SIMD-WASM, threaded SIMD-WASM, generated bindings, and production assets built from the same checkpoint.
3. Every Node test, including planning/import and direct document preview/apply controls. Refresh export inventories: new source methods mean the old 37/48 export counts cannot simply be repeated.
4. Complete native/WASM tables, loans/forecasts, query-order workflows, full-width seeds, and two-/four-worker replay.
5. Development/production editing, all-draft Apply/Undo, planning, cancellation, imports, Date/Lens, plain files, reopening repositories, and authenticated Git. Include both `/` and `/ledger/`, isolation, serial fallback, idle teardown, and embedding.
6. Source/artifact hashes and current documentation, preserving older evidence under its actual boundaries.

## 4. Reference parity needs a finite closure ledger

The pinned reference is `claude/great-wozniak-pnqn7x-v5` at `fed4762467258d6f8be8957c4f4d894fd57c1b59`. Its recorded run had 1,391 passing tests and 21 ignored tests. There is no complete one-to-one disposition of that inventory. Matching 119 reference-clean inputs or a large query corpus does not replay every original assertion.

Each remaining item needs one classification: working behavior preserved; deliberate difference; real missing behavior; shared omission; new extension; or unverified. Each real gap needs a minimal reference control, expected financial/source result, and native acceptance test. The existing parity document mixes several categories and must be tightened.

Known areas requiring that audit include physical-asset/claim openings, compound/acquisition suffixes, named interval amendments, cadence changes, residual claim/law waivers, and deadline `else` reparations. Several are explicitly rejected by the compiler. Establish their actual working-reference scope before promising a port.

Existing differences also need disposition: debt polarity, payable lot inclusion, third-party scope, report timing before/after closing, capital-return recognition, and holding-period conventions. Documenting a difference does not establish user acceptance of it.

Avoid imagined requirements. Generic repeated facts in the reference do not imply a general expression `Value::Set`. Short document dates, month parameter rows, and category selectors need actual execution rather than inference from help text. Some earlier gap hypotheses proved to be shared omissions or broken reference paths.

## 5. Financial and planning completion

The planner uses an explicit monthly convention: fixed flows on days 1–26, emergency routing on day 27, residual routing on day 28. It is not a general arbitrary-cadence schedule editor. Ordinary contracts can express other schedules; the controls do not yet generalize them. Broader contextual property expressions need the actual receiver and scope of each use before admission can expand safely.

Investment goals observe committed account/security results. There is no complete pathwise sampled investment-and-tax ledger, automatic rebalancer, real-return model, or probability for every goal metric. Copying the demo's decorative fan would not establish those semantics. Explicit plans and historical inference are selectable, but users can still choose incoherent assumptions that double-count spending. Goals reserve nothing and do not automatically become funded obligations.

The remaining financial audit should cover unknown/partial information, reconciliation ambiguity, changing ownership, fees and basis, exchanges/corporate actions, claim restoration, recognition, continuation boundaries, and error priority. Some have substantial controls already; a family name is not a universal coverage claim.

ACTUS-inspired behavior is narrower than full ACTUS. Business-day conventions, day counts, rate resets/indexing, residual obligations, guarantees, and other contract classes need explicit coverage decisions and published numerical vectors. This does not assert they all worked in the reference.

## 6. LSP, embedding, browser, and sync

The LSP exists and shares core analysis. Remaining editor/protocol qualification includes weighted values, repeated rows, builtin expectations, category/source references, rename, exact diagnostics, cross-file ownership, Unicode positions, stale revisions, and cancellation. Portable snapshot tests alone do not establish every stdio interaction.

Embedding needs migration notes for changed public structs and document edits, explicit ownership/revision contracts, updated serial/thread capability documentation, and an external-consumer build. Native source execution must remain explicit. Browser preview/apply operates on supplied text and must not imply browser process execution. Worker routing for the new analysis method needs actual verification.

Continuous zoom, including weeks, needs final acceptance alongside new controls. Closing UI gaps must not introduce separate month/day modes. Complete demo parity remains unproven, especially integrated document-source workflows.

Browser Git has authenticated local smart-HTTP tests at the older release boundary. External providers, credential refresh, CORS environments, and conflict resolution are insufficiently qualified. Native command output limits, timeout/descendant cleanup, permissions, symlink/race handling, and recovery warrant focused review. Multi-file filesystem application is **not crash-atomic**; best-effort rollback cannot provide that guarantee.

## 7. Allocation, SIMD, parallelism, and performance

Borrowed selections, canonical rows, compact cardinality, immutable snapshot forks, grouped edits, and compiled-program adoption eliminate real work. A proposal probe observed 24,294 allocated bytes despite an unrelated 2 MiB source; the permanent test only promises less than half that file's size. This is not a whole-compiler allocation contract.

Some warmed calendar/context operations have measured zero allocations. Compilation, indexes, diagnostics, serialization, sample results, owned labels, and inline-buffer spill still allocate. Near-zero allocation needs a public-operation cost table separating construction, warm-up, reads, edits, failures, retained bytes, and peak memory. No allocator call in one assembly kernel is not whole-program proof.

Historical actual CLI hotspot measurements include approximately 73.38× for a 16k temporal-peak workload and 17.70× for an 8k-law routing workload. Larger fold-only results belong to different drivers. None establishes a general application speedup or current-checkpoint throughput. The latest source needs matched end-to-end measurements, ordinary small-project controls, allocation/peak-RAM observations, and scaling curves.

SIMD serves suitable scanning/statistical work; Rayon handles independent work and sampling. Exact monetary arithmetic and the causal fold retain ordering. More parallelism needs independence proofs and deterministic merge/error semantics. Luna's previous optimized assembly reviews apply to their pinned kernels, not every newly added path.

## 8. Research and design discipline

Research needs a concrete chain: citation, assumption, accounting/causal invariant, implementation boundary, and numerical counterexample. ACTUS materials informed limited contract/calendar work; ValueFlows informed vocabulary; Catala materials informed defaults/legal execution; formal financial-contract material informed semantics discussions. I did not rebuild the cited formal proofs or implement every referenced system's semantics. Some research was repository/specification inspection rather than full paper replication.

Next research should resolve contract, recognition, ownership, and uncertainty policies through executable examples. Explaining why an obligation exists, when it posts, and which observation checks it would improve understandability more than another auxiliary abstraction.

## 9. What I wish I had done better

**Make acceptance finite early.** Map working reference features and assertions before treating broad parity prose as a plan. This would have avoided speculative gaps and made completion reviewable.

**Make size a real design constraint.** I closed features and optimized hotspots without demonstrating the structural deletion required by the half-size goal. Honest reporting is necessary but does not satisfy it. A source/complexity budget should have governed every promoted feature.

**Demand larger architectural wins.** Cardinality as a sum type, borrowed filling, physical-stock routing, one fold, and grouped edits are good because they remove invalid states or repeated work. Compiler/runtime bulk shows I did not carry this far enough. Exotic Rust or compressed syntax would not compensate.

**Use dependencies earlier.** Jiff should have been the calendar foundation sooner; custom date-representation experiments consumed time before that correction. I initially misunderstood ra-jit's purpose: execution experiments were appropriate, inventing a backend was not. A small edit/run timing was not whole-build evidence.

**Integrate spikes sooner and own the synthesis.** Sol spikes implemented important missing structures. Too many isolated audits, negative prototypes, resource queues, and private passes delayed composed qualification. Delegation is not a substitute for root design decisions, review, and release checks.

**Preserve checkpoints and evidence.** Leaving this much work uncommitted and unique logs in `/tmp` was a mistake. Disk pressure and restarts explain the mechanism, not the choice. Small evidence capsules, pinned manifests, and frequent commits should have been routine.

**Communicate boundaries clearly.** Private feature checks, composed native tests, strict checks, and browser/WASM qualification are different achievements. I should have kept that distinction and current documentation consistent. Long internal iteration also delayed useful updates.

**Design product semantics before controls.** Valued-balance versus available-cash confusion, entity/contract name collisions, and growth-edit placement were caught in testing but should have been anticipated. Exact decimals, plain financial language, ordinary source edits, and one financial authority remain the right direction.

## 10. Recommended order

Preserve this source branch and report first. Clear strict checks and produce one fully composed release with durable evidence next. Close the finite reference ledger and resolve intentional differences. Before further feature layers, require a major measured structural reduction with preserved behavior. Complete product and research gaps against that simpler model.

No unresolved permission question prevents that work. This checkpoint pauses implementation because the user requested an immediate report and upstream preservation. It does not redefine the original completion criteria.
