# Canonical member numeric facts: isolated implementation

The bounded implementation is complete and approved for root integration. A required singleton schema property now supplies its existing numeric dimension to static expression analysis when the receiver is proven. Execution and analysis share one named-field selector. Unknown, optional, local, caller-dependent and intrinsic member cases remain conservative. There is no enum binding, rename-policy, runtime Value/equality, or financial arithmetic change.

**Patch:** `candidate.patch`, SHA256 **509560cfd34f5ad08ade77dab815630f9aa574f88c096eacd735bbc932fb8a4f**. Base: main **6e3e50d35e3cf07d6c5ab10cdcc439bef70beb68**, whose production source is **8f47bb0952ad58fce0d13ad4d4003e20622dbe09**. Isolated source is `/tmp/axiom-member-facts-source`. `git apply --check` passed against root's current Goal composition; this agent did not edit main or write shared compiler caches.

## Exact behavior and admission change

This fixed-unit source previously passed compilation with no diagnostics until a transaction executed the law:

```text
use std
base USD
kind typed : bank
  has minimum USD
account checking : typed
  minimum 1 USD
  law inspect
    on out
    count self.minimum + 1 EUR as observed
```

The candidate emits compile **WrongKind: units differ; convert explicitly**, before any occurrence. The same check applies to explicit `checking.minimum`, an inherited slot, a kind-owned law, and a valid dated minimum amendment. USD+USD still counts exactly2 USD; explicit conversion of1 EUR at2 USD/EUR still counts3 USD. Existing numeric operators already required these dimensions; the change supplies a previously missing fact.

This deliberately changes static admission for incompatible member arithmetic. Both branches of an if are analyzed under the existing policy: `if false then self.minimum + 1 EUR else 0 USD` is now rejected, matching existing rejection of the equivalent closed `1 USD + 1 EUR` branch. It is not claimed to have executed that branch or to preserve every formerly admitted program's admission.

The correct fixed-unit syntax is `has minimum USD`. The exploratory `has minimum amount USD` is a separate parser issue: `amount` means Any and trailing USD is not interpreted as its unit. The prior read-only audit retains its original fixtures/outputs and documents that distinction; no parser change is included here.

## Shared authority and bounded scope

`schema.rs::named_field` extracts the actual named receiver field decision formerly embedded in `Context::field`. It selects inventory balance/basis, owner, kind, age, parts, ordinary property lookup, or ordinary fallback for an intrinsic spelling which is inapplicable to this receiver. It preserves the exact sort/loan/debt/owner rules. Runtime evaluation uses that result for the existing operation; inventory and property evaluation remain in Context.

The Fallback outcome is intentional. For example, a Kind definition may have a slot named balance while its concrete account instance's runtime balance is intrinsic. Static analysis does not infer the property's EUR slot as the account's inventory unit. Execution still uses the original fallback property lookup wherever the intrinsic operation is inapplicable. There is no second compiler table of intrinsic member names.

`references.rs::Resolver::fact` retains the existing input/parameter `.unit` behavior and seeds an existing `Fact::Numeric` from the canonical inherited Slot only when:

* The name's canonical reference proves a global receiver, or it is self in a law with a proven non-Purpose receiver.
* The shared selector chooses an ordinary property spelling.
* The slot is required and singleton and its existing Range has a numeric dimension.

The implementation borrows the Value-namespace slot key and existing Range; it does not intern or reparse anything. Optional slots, unknown/local receivers, caller-dependent expressions, nested unproven receiver chains and intrinsic fields retain Deferred. Self cost/basis stay conservative to preserve dynamic Subject behavior. It does not infer runtime values, owners, exchange rates or enum domains. Bare property shorthand remains outside this dotted-member correction.

Fact, NameUseKind, NameUse, runtime Value, Book and financial records gain no fields or variants. The new selector enum is private. Public API is unchanged. All existing slot inheritance, static operator analysis and canonical source/reference machinery are reused.

## Source and layout cost

`source-cost.json` pins exact files and hashes:

| File | Physical / nonblank delta |
|---|---:|
| kernel/src/schema.rs | +38 /+38 |
| kernel/src/ledger/laws.rs | −21 /−21 |
| kernel/src/references.rs | +34 /+34 |
| kernel/src/expr.rs: test-only layout assertions | +5 /+5 |
| kernel/tests/member_facts.rs | +139 /+139 |

Net shipping change: **+51 physical/+51 nonblank lines**. Total src-file change including test-only assertions is+56/+56. The initial source-only prototype measured+47; four further lines conservatively exclude Purpose receivers and select the canonical Value slot namespace. No further production edit occurred after the first kernel build.

Executed unit assertions measure **NameUseKind24 bytes, NameUse40, Fact12**. The first added Fact layout assertion incorrectly assumed16; its failure is retained and was corrected to the measured12. The enum declaration itself is unchanged. This was a test expectation correction, not a product layout fix.

Actual baseline/candidate public layouts are identical (`evidence/layouts.json`): Day4, OptionDay6, Book1912, Event272, Part192, PaymentHeader60, Attribution20, Posting172, Realization160, ClaimSource136, Claim144. PurposeFrom8/Purposed16/Against20/BankId16 remain unchanged. No retained allocation/container/cache is added.

## Executed validation

**363 passing tests** are recorded in `evidence/validation-summary.json`: kernel207 plus20 integration suites. They cover member facts, dimensions, property atoms/bindings/storage, name roles, parameter lookup/bindings, semantic contracts, source context, fields/member projection, contract streams/templates, dynamic roles, Against16, rename24 and allocation controls. Strict private kernel Clippy and formatting passed. Root will run the complete composed native/serial/WASM matrix after applying this patch with Goal Stage2; those later gates are not claimed here.

The nine new integration tests cover:

* Static rejection of concrete, named, dated, kind and inherited fixed-unit member arithmetic before occurrences, and removal of the invalid law through the existing rejection path.
* Existing all-branch static policy.
* Exact USD addition and explicit FX values.
* Intrinsic member precedence over a conflicting declared slot, including the kind/concrete receiver distinction.
* Ordinary property fallback when an intrinsic spelling is inapplicable.
* Optional, local and unknown receivers staying unproven.
* Local shadowing and unit-member precedence.
* Dynamic kind cost retaining Any behavior at runtime.

Existing contract stream/template suites and the preservation corpus cover contract-input `.unit`. Existing Against/rename regressions still pass; no collision guard was removed or relaxed.

First logs are retained, including two intrinsic-test oracle corrections: concrete on-out balance is read before posting, so10+1 is11; kind-law balance is dynamic Any, and adding concrete USD retains its original runtime error. The frozen8f CLI confirmed these different original behaviors (`intrinsic-baseline.json`). The first kernel unit failure was solely the incorrect Fact16 size expectation. A runner attempt requested nonexistent contracts.rs; its build failure remains and the actual contract_streams/promise_templates suites subsequently passed. No failing evidence was overwritten.

## Exact baseline and financial preservation

The baseline is the immutable **8f47** library `/tmp/axiom-goal-baseline-8f47/libaxiom_kernel.rlib`, **66,214,530 bytes**, SHA256 **3e7a808f886029983847bbdee0c09780da6f21db5940c563bb831010878c1ca6**. Root froze it before shared kernel rebuilds. No copy or write to that baseline occurred. `origin.json`, the build pin and baseline driver artifact pin identify it. The mutable shared19706 library is not labeled8f47.

The exact baseline and candidate ran the same **128-case ×17-view** corpus driver: **2,176 complete tables, zero differences**. Cold/prepared tables agree internally. The comparison now includes raw source metadata and raw payments as well as financial rows, diagnostics, references, expressions, source sites, source instances and posted/payment facts. No monetary value or source field is normalized away in the comparison. `evidence/preservation.json` records zero raw source differences and equal decoder results. The driver retains the inherited source-debug adapter, but raw metadata is independently compared too.

This is an exact finite accepted/invalid corpus comparison, not proof that all future source programs retain admission. The new incompatible-member static rejection above is separately demonstrated by new tests and is intentional.

All existing compile-allocation samples in that corpus match exactly. Additionally `member-allocations.rs` exercises **1,000 actual typed-member reads** in one law and compiles/evaluates it in three paired samples. Both variants produce1,000 effects totaling **2,000 USD**, with2,258 references. Every measured allocation, reallocation and deallocation count/byte field is equal in all three pairs (`evidence/member-allocations.json`). Representative identical values:

| Metric | Compile | Evaluation |
|---|---:|---:|
| allocations | 351 | 13 |
| reallocations | 119 | 13 |
| bytes allocated | 1,041,607 | 286,352 |
| bytes reallocated | 139,932 | 277,264 |
| deallocations | 241 | 5 |
| bytes deallocated | 388,958 | 157,856 |

These are measured allocation equivalence claims for these workloads, not optimized timing claims. The static fact lookup and shared selector add bounded reads; no speed improvement is claimed.

## Reproduction and resources

`validate.py` uses one private rustc process with two codegen units, pinned third-party dependencies and default+parallel kernel features. All outputs go to `/tmp/axiom-member-facts-build`. Exact commands, environment, stderr/stdout, exit statuses and successful artifact hashes are under evidence. `run-focused.py` records the original suite runner; the retained subsequent commands correct its nonexistent contracts name. `proof.py baseline`, `candidate`, `compare`, `layouts` and `member-allocations` reproduce the preserved comparisons.

Successful private test/probe/layout executables were hashed then retired by the runner. The candidate rlib and metadata remain private; immutable root baselines are untouched. No further private compilation is planned. The final patch excludes unrelated Goal/model/public property-view changes and is ready for root's reviewed composition.
