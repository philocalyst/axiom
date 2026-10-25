# Direct compact Part prototype

The isolated prototype replaces each stored component's full Event with direct effective component metadata. It preserves compile-time draft Event/tail parsing, materializes one runtime Event when needed, and adds no sparse arena, traits, Deref view, dependencies or unsafe code.

The focused `compact-part.patch` changes four kernel files only. It leaves LSP, MachineEvent/Occasion, law contexts, posting consolidation, loan behavior and history representation untouched. An application check passed against main commit `0c481e50a32e69f7c7063c4bc912a2186b312681`. No main files were edited or committed.

## Structural and allocator result

Rust 1.99.1, native x86_64 layout:

| Type | Baseline | Compact |
|---|---:|---:|
| Event | 256 B | 256 B |
| Part | 304 B | 176 B |
| Bound | 64 B | 64 B |

Part saves **128 bytes / 42.1%**. The compound-heavy source fixture has 1,000 flows, 4,000 components/postings, multi-code headers/components, fixed/remainder legs, carved items and extra charges.

| Stage/counter | Baseline | Compact |
|---|---:|---:|
| Compile allocation calls | 7,127 | 7,127 |
| Compile reallocation calls | 75 | 75 |
| Compile bytes allocated | 5,269,939 | 4,745,651 |
| Compile net live bytes from counted allocations | 3,447,528 | 2,923,240 |
| Fold allocation calls | 19 | 19 |
| Fold reallocation calls | 4 | 4 |
| Fold bytes allocated | 1,187,301 | 1,187,301 |

Compile bytes decrease **524,288 bytes**, matching the 4,096-slot Part vector capacity times 128 bytes. That is about 9.95% of all measured compile allocation bytes in this fixture. Allocation call counts and fold allocation bytes do not improve. This is a compiled-book footprint result, not a claimed runtime speedup or reduction in required outputs.

`stats_alloc` 0.1.10 includes positive realloc growth in `bytes_allocated` already. `bytes_reallocated` is reported separately and must not be added again. Net live bytes above are `bytes_allocated - bytes_deallocated` within the measured region, not total process RSS or total Book size. Source loading and fixture generation occur before measurement.

## Representation and semantics

Part retains direct from/to, amount/role, location/anchor, basis/acquired, purpose/object, tie, shared Codes, description, due/covers, selector and waived. The compiler still clones a draft header, applies all component-tail parsing and existing leg/item rules, then converts that complete effective draft once. Legs retain header basis/acquired; items clear them before applying their own tails. There is no runtime reinterpretation of absent metadata as inheritance.

Bound selects the final Codes first, then copies runtime header fields:

```rust
let codes = self.part.map_or(&header.codes, |part| &part.codes).clone();
let mut event = Event { codes, ..*header };
```

Every other Event field is Copy; the compiler verified there is no whole-header move. Component metadata then overwrites its retained fields, followed by the existing bound endpoints, quantities, action and anchor derivation. This keeps exactly one Codes clone. Cloning the whole header before overwriting Codes would introduce an unnecessary Arc clone/drop pair for multi-code headers. Codes are combined during compilation and remain shared; no per-occurrence append or code-list allocation was introduced.

Runtime day/mode/owner come from the runtime header, as before. The action, quantity, received, price and cause are set by the existing binding rules. The remaining omitted flags were audited through current compiler/template/runtime paths:

- Gap is set only for authored assertions, which do not compile into components.
- Unknown compound totals are explicitly refused by inference before a successful bound occurrence; unresolved events are skipped by the fold.
- Reversal is set on already materialized pending transfers, not compound/template headers being rebound.
- Period-end is set on law occasions, not materialized compound/template headers.

These statements concern compiler-generated current language paths, not arbitrary callers mutating a public Event before calling Flow::bind. A future component tail or runtime compound-header flag path must update this explicit metadata contract.

Name linking uses one local closure with narrow mutable references to from/to/purpose plus an optional gap counter, location and transfer flag. Events and Parts call that same helper in the original order. Components always originate from transfer/exchange drafts. No general event-like trait or synthetic Event is created for linking. Governance collects the same endpoint/purpose/object arrays directly from events and compact Parts.

## Validation and scope

The retained baseline is the source snapshot copied before edits, including contemporaneous uncommitted parent work; its git HEAD was `0c8246cab329352751bca7145867b5f7cbe70ed3`. Main subsequently moved to `0c481e5` and 187 tests. This prototype's snapshot has **186 tests**, all passing. It has not overwritten newer main files or claimed to run main's additional test.

Executed:

- Whole workspace/all targets: 186 passed, zero failed.
- Strict workspace/all-target Clippy with `-D warnings`: passed.
- Rust formatting check: passed.
- Release baseline/candidate allocation/layout probes: passed.
- Eleven complete Run Debug dumps: byte-for-byte equal.
- Read-only patch application check against updated main: passed.

Cargo jobs were limited to two. Test/check builds disabled debug information and incremental artifacts to limit disk use; debug assertions/test behavior remained enabled. Allocation probes used the same release thin-LTO/one-codegen-unit profile on both sides. No production throughput measurement was performed.

| Complete retained Run state | Equal bytes |
|---|---:|
| Unchanged freelancer | 2,271,485 |
| Asset-parts fixture | 40,059 |
| Unchanged expat | 1,611,996 |
| Employer contract templates | 209,303 |
| Wise purchase/sale exchange | 23,378 |
| Incoming exchange sibling | 20,761 |
| Direct exchange purchase/sale | 23,227 |
| Exchange rollback failure | 4,558 |
| Runtime template/pending metadata | 27,403 |
| Refused unknown compound total | 5,604 |
| Compound-heavy fixture | 8,630,031 |

The comparisons cover all retained Run fields, including diagnostics, positions, parcel columns, parts/consumptions, postings, realizations, adjustments, claims, pending events, effects, histories, tallies, kept occurrences and provenance. Equality against the retained rewrite baseline is not a claim of full Claude parity or arbitrary-book equivalence. Deliberate failing fixtures retain their existing failures and diagnostic order.

## Production code/complexity tradeoff

No test files, dependency manifests or product scripts change. Physical production lines, including the shared narrow linker helper:

| File | Added | Removed | Net |
|---|---:|---:|---:|
| flow.rs | 72 | 24 | +48 |
| compile.rs | 44 | 26 | +18 |
| governance.rs | 8 | 3 | +5 |
| ledger.rs | 1 | 4 | -3 |
| Total | 125 | 57 | **+68** |

The nonblank/non-line-comment delta is **+64**. Within compile.rs the shared linker closure and its two call loops add 22 lines; replacing the old Part struct construction removes four lines. The retained metadata fields and explicit projection/materialization account for most of the remaining growth.

This is a trade: explicit field maintenance and 68 more production lines for 42% smaller components and lower compiled-book allocation bytes. It does not eliminate materialized runtime Events or reduce fold allocation calls. A sparse override arena could store fewer uncommon fields but would add representation cases, inheritance/clearing distinctions and runtime lookup; this prototype intentionally avoids that complexity. The direct version is justified when compiled component density matters, rather than as a blanket speed claim.

## Evidence

- `compact-part.patch`: focused workspace-relative patch.
- `patch-stat.json`: complete line counts.
- `memory-comparison.json`: layout/allocation counters and deltas.
- `full-run-comparison.json`: eleven equality results, byte counts and SHA-256 hashes.
- `probe.rs`: common release layout/allocation/full-state probe source.
- `fixtures/`: compound-heavy, metadata and exchange/rollback test sources.
- `validation.json`: executed check outcomes and exact scope.

The session retains the baseline source tar, isolated baseline/candidate workspaces, Cargo logs and all eleven pairs of full Run dumps. They are outside this focused review bundle. Rebuild the probe against the retained baseline or patched snapshot with axiom-kernel (default features off), serde_json and stats_alloc to repeat the counters; `--layout`, `--alloc INPUT.ax DATE`, or `INPUT DATE` select its modes. The unchanged freelancer/expat inputs come from the reference examples and employer/assets from kernel fixtures.
