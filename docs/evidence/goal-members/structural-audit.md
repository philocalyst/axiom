# Structural reduction audit — no qualifying deletion established

Read-only audit of Axiom, comparing baseline `6e3e50d35e3cf07d6c5ab10cdcc439bef70beb68` with inspected checkpoint `8a4f077df05942ab787ddfc53bcc5ea7e75b7695` (source pin recorded 2026-10-27 01:42 UTC). No compiler, executable probe, main edit or shared-cache operation ran. `source-pin.json` records hashes, region counts and status. Inspected files stayed identical except `model.rs`, where the integrated Goal core f62d993 added the canonical property value/source view. That work and Goal UI/core are excluded.

**Result: I found no defensible 300+ net production-line deletion under the stated constraints. Actual production/test delta is 0/0.** The strongest new repeated paradigm is the bespoke compiled-graph equivalence proof in rename. Its 794 lines are a real maintenance concern, but the existing model lacks the stronger identity invariant needed to delete them safely. Below are the specific reduction hypothesis, source evidence and proof obligations; the region sizes are not advertised as removable code.

## Strongest candidate: rename's parallel inventory of compiled semantics

`crates/kernel/src/rename.rs:673–1466` contains 44 lines of quantity/amount equality helpers and a 750-line validator. It manually re-enumerates fields of Events, Contracts/Streams/policies/loans, budgets, patterns, residences, Parts/Flows, Rules, Definitions/slots/ownership, parameters and source bindings. Adding a semantic field can require updating both the primary type and this proof. This is the most concentrated large repeated domain inventory I found outside the already active work.

A desirable replacement would compare the **existing canonical compiled graph**, under the edit's symbol and location correspondence. That could remove much of the field inventory while retaining the proof in the compiled domain. However, neither raw `PartialEq` nor equality of reference tapes supplies that correspondence today:

* `Names::intern_in` (`model.rs:63`) assigns namespace-local IDs by encounter order. Valid rename can change that order. `tests/parameter_bindings.rs:246` explicitly verifies an accepted rename with unchanged table-key identities across changed interning order. Raw symbol/row equality would reject a supported edit; accepting matching integer IDs would compare the wrong names in other cases.
* Authored locations move, anchors derive from source, and compiled events sort by financial execution order. The current proof matches Events by relocated source position, then compares their semantics. `against` additionally matches the actual linked target's relocated source location. Comparing raw graphs would conflate identity with layout.
* An `Amount::Expression` is currently compared as a semantic category, then its exact source bindings are checked separately. Expression text legitimately changes, and interned expression IDs are not an edit-independent identity. A direct equality implementation needs an explicit policy here, rather than simply deriving equality on the arena.
* Source-reference equality does not cover every meaning dependent on spelling. `Book::is_a` has the intentional same-spelling membership shortcut (`model.rs:1953`), word fields and parameter keys share `Value::Name`, opaque code patterns have their own namespace, and effective ownership is sorted by owner spelling. `tests/rename.rs:364` proves that changing Jordan to Aaron must reject because it changes allocation of one cent. Replacing this proof with accepted recompilation or current Run equality would lose that guarantee.
* A current Run can be empty while future stream endpoints must remain bound (`tests/rename.rs:289`). Financial replay of only the current date cannot replace the declarative graph proof. Comparing a finite set of query outputs also cannot prove all future dates, modes or law contexts.

A `map_symbols`/`map_locations` walker still enumerates the fields; a normalized graph adds another representation and allocations; a generic equivalence framework violates scope. Seeding a special rename compilation with original interners creates a new compiler identity mode and still leaves locations, expression identity and spelling-dependent semantics. No bounded implementation or net budget was established. **Safe removable lines established here: zero, not 794.**

## Other large-looking regions do not supply that missing invariant

Exact inclusive physical/nonblank counts are in `source-pin.json`:

| Inspected region | Current lines | Why it is not one duplicated path |
| --- | ---: | --- |
| `compile.rs:2846–3478`, contract lowering | 633 | Its policies, inputs, loans, deposits, shares and stream syntax produce distinct primary facts. It already calls shared amount and compound lowering. Replacing its match with a table of callbacks would retain the same production work in a registry. |
| `flow.rs:402–746`, operand binding | 345 | Already the single monetary component binder. It captures all operands against one pre-post reading, conserves each unit, handles holes/affine residuals, targets and foreign legs, then orders actual motions. |
| `inference.rs:280–517`, projection | 238 | Already calls that binder. Remaining work creates affine incidence/payment constraints and detects unresolved inventory; it is not a second conserved-flow evaluator. |
| `provenance/bindings.rs:174–265`, authored endpoint context | 92 | Structural declarations include zero/unresolved/fully carved headers, ignore discounts and inherited bare-keep flows, and distinguish loan origination/debt openings. It deliberately does not bind money or consult live inventory. |
| `provenance/bindings.rs:279–405`, source index construction/visit | 127 | One shared authored traversal constructs two distinct answers: latest/different endpoint-payee touch and first declared claim clause. The second count/fill pass reserves exact storage; eliminating it changes allocation, not hundreds of source lines. |
| `against.rs:207–282`, compaction helpers/rejection | 76 | Removes only owned rejected transaction bodies/parts/occurrence values and remaps shared primary ranges. Retaining invalid Events with a flag adds state and filters throughout all consumers, and changes the public compiled graph. |

Combining the entire 92-line static context and 127-line index construction would still be below 300 gross lines before retaining either API's semantics. Runtime binding is not an interchangeable provider: the first claim clause may have zero or unknown quantity and no posting; a bare written keep expands a template at runtime but introduces no static flow declaration. `tests/source_bindings.rs:44,53,109,127,220` cover these distinctions. The shared shape could at most remove a small endpoint-routing fragment, not the binder or the index policies.

Source-site descriptors are **already** derived from primary Event/Stream/RuleStep/Part ranges (`provenance.rs:375–490`). The old duplicate source descriptor/parent arrays were removed in the source-ranges stage. Proposing their removal again would count nonexistent state. Against must resolve in chronological authored order, independent of execution phases; its late whole-transaction rejection is tested by `tests/against.rs:270,339,415,553`. Reordering it ahead of lowering requires missing semantic/diagnostic information or a second parser, not a stronger existing invariant.

Schema/property inspection found existing consolidation: one sorted property arena, one dated inherited winner, grammar-owned property uses and shared atom classification. `schema.rs:49` needs inherited slot enumeration, narrowing/cardinality diagnostics and attempted-invalid-property suppression; runtime reads select one dated value. Sharing ancestor traversal does not delete those policies. The whole schema file is only 333 lines.

## Retained state, allocation, order, cancellation and embedding

No code changed and no layout/allocation measurement ran. Current lazy boxed source indexes borrow canonical data. Prebound monetary Events would add derived records or live reads and lose declaration semantics. A normalized rename graph would add transient allocation atop the recompiled candidate unless a demonstrated borrowed design avoids it.

Rename comparison must retain its loop checkpoints and public errors. Source rank `(day,file,start,ordinal)`, owner rounding order and authored motion order remain semantic; unordered equality or fingerprints are insufficient. Kernel embedding stays free of URI, Ropey, process state and host serializers.

## Required proof before any deletion

No tests were rerun. A rename simplification must preserve full rename/local/parameter/Against suites and exact error categories. Differentially compare accepted edits, canonical compiled facts and complete financial tables across dates/modes. Required existing controls include intern-order changes, price/statement reinterpretation, ordered ownership cents, future streams, implicit membership, dynamic enum collisions, local/input/late captures and rejected/ambiguous Against owners. Add long UTF-8/CRLF length-changing edits and cancellation during comparison. Preserve source identities and diagnostics; do not filter financial rows or ignore graph families.

Source-binding work additionally needs static-versus-runtime proofs for zero/unknown first clauses, bare/written keeps, loans/openings, multiunit/exchange/targets and forecast rollback. Measure warm-read allocation, lazy initialization and cold retention before claiming savings.

Prior reports consulted under `docs/spikes/`: property/semantic/compiler contracts; rejected read binding; parser/arena/input changes; primary instructions; source semantics/ranges/bindings/context; history/projections; Against; semantic rename/membership. Also read `/workspace/axiom-core-simplification-audit/REPORT.md`; its small ResolvedProgram cleanup is not resubmitted. This audit does not advance the half-shipping-source target.

Root archival correction: the property view belongs to the Goal core; member-fact work was still isolated at inspection. The recorded initial commit is the comparison baseline, not an independently established audit start time.
