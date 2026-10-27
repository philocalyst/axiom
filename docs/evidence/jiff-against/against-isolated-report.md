# Against: composed implementation and preservation proof

The isolated candidate implements an actual missing original mechanism: an `against ^code` reference to one earlier transaction, whose unanimous compiled purpose/object/origin supplies the context of the referring transaction's gain occasion. It includes exact source binding, navigation, safe code rename, and whole-owner rejection. It does not allocate reimbursed amounts, impose caps, reverse recognition, or change ordinary payment/inventory causality.

The new financial mechanism and source identity implementation passed the complete preservation/oracle pass at the root-applied **d1e9936ed064289e33de1211668920cdabe5c2bf7a4d756c8ad5cbedd203e2c9** boundary. The final incremental production change affects rename eligibility only: it refuses a rename when a code spelling participates in a dynamic enumeration comparison. That guard was subsequently checked with Against **16/16**, rename **24/24**, and strict kernel Clippy. The final source is frozen.

## Deliverables and exact boundaries

* Candidate: `candidate/`, based on committed main **aef4c2833967e7e54171b888decb09acd0765a5b**, with the previously sealed phase1/phase2 patches applied, then the approved ownership, reference, and rename corrections.
* **Root integration patch:** `incremental-rename.patch`, SHA256 **f0d32792d25a6b99258855e7abba3e4938f021767caa092252d6c4ce208d1081**. This applies to the exact root-applied d1e source; `git apply --check` passed against main immediately after final focused validation. It changes only `crates/kernel/src/rename.rs` (+9 physical/+9 nonblank) and `crates/kernel/tests/against.rs` (+56/+55, including gain cause/location assertions). `evidence/incremental-rename-source.json` pins both files' original and resulting bytes.
* Full archival patch from aef: `composed.patch`, SHA256 **93c149ff95d2cccd7cdc4b68acc2a25164b32b56cc75a98bd11588ac45a4a2fe**. Do not apply this over root's already integrated d1e implementation.
* Archival follow-up from the original composed source: `follow-up.patch`, SHA256 **6b3ccb2a355b92206b5c3050098b2fdf432825b17582c6fd8ed4d8d92363b44c**.
* `evidence/final-source-seal.json`, `source-manifest.json`, and `source-delta.json` record final hashes and line budgets. The historical phase1 **20a4a365ccf243862551c17ef9cad9ce604e93c123b45d09630bbf8919ffa8b9** and phase2 **8b4b5eb561914aa9222a04a5b42c8c2cfef9e7ebe9c01b10dc38f73ad3424495** patches are unchanged in `/workspace/axiom-against-source/`.

No main source, Cargo metadata, or shared compiler cache was changed by this agent. Root independently composed and gated its current main source, including subsequent date/input refinements; this report does not label those newer root binaries as the byte-exact aef baseline.

## Canonical source model

`kernel/src/purpose.rs` is the single classification authority. `PurposeFrom` retains full origin payload: `Written`, `Contract(Sym)`, `Entity(Sym)`, `PartyKind(Sym)`, `Definition(Sym)`, or `Derived`. `Purposed` contains purpose, object, and that origin, with full equality. Distinct entities/contracts which happen to supply the same purpose remain distinct. Cancellation propagates through the existing linking `Result` path.

Compilation records the eight-byte origin once on canonical Event, Part, and PaymentHeader metadata. It is absent from Attribution, Posting, Claim, and Realization. The compiler's existing reference tape and normalized attribution did not retain enough written/inferred information to reconstruct it later. `SourceTemplate::purposed` borrows this compiled classification; it does not promise to reconstruct arbitrary runtime Focus origin. Explicit rule-purpose metadata yields Written, and derived motions receive Derived. Ordinary native header/item purpose inheritance is preserved.

`kernel/src/against.rs` owns the sparse primary relation:

```rust
pub struct Against {
    pub source: SourceSiteId,
    pub target: EventId,
    pub location: Location,
}
```

The temporary carrier index is built once during compilation and discarded. It orders whole authored transactions by day and stable source location. Header/part aliases on the same transaction are deduplicated. Different earlier transactions sharing an alias remain ambiguous. Future dates, later equal-day source, self-reference, missing targets, and duplicate clauses reject. Measures can reference a transaction but are not themselves transaction carriers. Three actual-reference multifile controls pin earlier-date and equal-day file-order behavior.

Link resolution occurs before canonical source IDs are finalized. The bounded owned-arena compactor removes rejected owners and their owned parts/expressions/occurrence bookkeeping; it preserves shared stream templates. This uses existing rollback/arena conventions. Independent audit found that replaying all events chronologically would disrupt native declaration/scope, address vocabulary, duplicate-anchor counters, and written-occurrence finalization; it was not a safe small simplification.

Validity includes errors at the canonical header and its owned part locations, as well as lowered flow validity. A late child `via checking` WrongKind error therefore prevents the earlier compound alias from becoming a valid carrier. Rejecting an owner clears all of its discarded clause references to the existing Unresolved target, including clauses which temporarily resolved successfully. Invalid/future aliases do not fall through broad code-membership navigation.

Runtime uses existing source-template, source-group, and occurrence ancestry to borrow the target's unanimous full `Purposed`. Unpurposed target flows are skipped; disagreement in purpose, object, or full origin returns the existing gain context unchanged. Only gain occasions receive the override. The gain retains the withdrawal's cause, source location, amount, basis, and proceeds. There is no gain-specific cache or duplicated posting attribution map.

## Navigation and rename

An accepted Against token navigates to its one resolved earlier transaction. Unknown/ambiguous/rejected-owner tokens have no definition or prepareRename result. Ordinary global code membership remains useful for ordinary code navigation, but is not substituted for the resolved Against target.

Code rename is deliberately eligible only for canonical Value-namespace code symbols. The proof recompiles edits and preserves exact code membership for all aliases, including unselected aliases and future carriers, plus exact Against targets and existing source/projection identity. Renaming into another existing alias or vocabulary symbol is refused. Invalid/unprovable selector source retains safe refusal; the actual native Open parser rejects dynamic selectors and `^invoice*`, so no wildcard semantics were invented.

The final guard reuses existing `word_collision` analysis for code spellings involved in enumeration comparisons. Actual unsafe rename previously changed an observed count from 1 to 0 when the same caret spelling served as an enum word. The regression covers both an old enum word `^bill` and a requested new enum word `^invoice`, and requests both `invoice` and `^invoice`. New-name checks use the normalized full canonical spelling and do not require an existing carrier. Normal exact-alias rename remains covered by positive tests.

The existing BankId primitive moved from input preview to kernel provenance, where input reuses it. Its hash conversion, lowercase 24-hex parsing, display, and 16-byte representation are unchanged; no dependency or persisted encoding was added. Both existing generated observation IDs and requested new generated IDs are ineligible for rename. Human aliases such as `^bank/human` remain eligible because they are not canonical BankIds. The exact moved body is pinned in `evidence/bank-primitive-move.json`.

## Executed evidence

`evidence/validation-summary.json` records **501 passing private tests** across kernel units, classification, Against, source contexts/sites, contracts, claims, loans, payments, forecast, rename, input identities/reconciliation/patterns, host statements, and protocol. Strict private kernel/input/host Clippy and formatting passed. Logs retain every command, stdout, stderr, exit status, and artifact hash. First failing product regressions and resource failures remain recorded; successful reruns are additional attempts, not overwritten logs.

The final rename-only delta was checked with Against16, rename24, and strict kernel Clippy after the last production source edit. The earlier complete financial proof is intentionally not presented as a rerun after that rename-only guard: no financial compilation/runtime path changed. Root separately reports its composed d1e native/serial/workspace/WASM gates; their evidence belongs to root's integration directory.

The preservation driver compiled against an immutable exact aef kernel and the d1e candidate. Its **128 source cases ×17 complete views =2,176 tables** match, including cold/prepared values, financial rows, payments, expressions, references, source sites, and diagnostics. The zero-Against corpus explicitly asserts that no Against relation exists. Financial values were not normalized. Newly added `purpose_from` fields are omitted only from the legacy source Debug fingerprint adapter; raw before/after source/payment Debug is retained. `evidence/preservation.json` records zero differences and equal decoder results.

The exact baseline is `/tmp/axiom-against-jiff-build/libaxiom_kernel_aef_baseline.rlib`, 64,965,040 bytes, SHA256 **fef17cadb71489297a41a3d36a289194a1ad6b80aaa73ff1dcbe262ecf5fa033**. It was copied and hashed before root overwrote the shared feature-hash path. It remains immutable for the portable agent's input proofs. `evidence/frozen-aef-baseline.json` records the provenance. The mutable shared `19706` path must not be labeled byte-exact aef after root's later rebuilds.

For the 1,000-event allocation workloads, allocation/reallocation counts are unchanged, as are reallocated bytes. Allocated bytes rise by **8,040** per sample due to the canonical source metadata. These are allocation measurements, not optimized timing claims.

Measured layout, bytes:

| Type | aef | candidate |
|---|---:|---:|
| Day / Option<Day> | 4 / 6 | 4 / 6 |
| Book | 1888 | 1912 |
| Event | 264 | 272 |
| Part | 184 | 192 |
| PaymentHeader | 52 | 60 |
| Attribution | 20 | 20 |
| Posting | 172 | 172 |
| Realization | 160 | 160 |
| ClaimSource / Claim | 136 / 144 | 136 / 144 |
| PurposeFrom / Purposed / Against / BankId | — | 8 / 16 / 20 / 16 |

`evidence/layouts.json` retains raw output. Final net production source growth from aef is **+783 physical/+774 nonblank lines**, including the moved BankId body removed from input. This is additional missing semantics and its safety proof, not a claimed line-count reduction. Per-file counts are in `source-delta.json`; Against resolution/ownership/projection is 389 physical lines, the classifier 92. The final incremental rename guard is nine net production lines.

## Original source and financial oracle coverage

The earlier frozen bridge remains unchanged. All **119 reference-clean** books still pass native admission (`original119-admission.json`). The exclusion audit recovered 33 of 40 exclusions as **43 exact source-input occurrences, 39 distinct source/day environments**. Exact helper expansion, original STD/us/HSA bytes, file environments, assertion contexts, and the seven unrecoverable protocol-dependent exclusions remain documented in `/workspace/axiom-source-bridge-completion/REPORT.md`, its manifest, and assertion map. This is additional source-input coverage, not wholesale replay of every original Rust assertion.

Of the 43, 42 are reference-clean and 38 are native-clean. Four unchanged future-acquisition opening controls (011–014) retain the documented native stricter-policy discrepancy. Case041 deliberately emits the original closing-law errors. Linked HSA007 now compiles and produces the actual reference's complete gain instead of merely resembling its tax prefix after dropping the unsupported withdrawal. `additional43-admission.json` retains all checks.

The exact original HSA006/007 source pair produces basis **0**, proceeds **620 USD**, and gain **620 USD** in both variants. Unlinked distributions and total income are **620**, AGI **−620**. Linked distributions/total income are absent and AGI **−1240**. Both retain adjustments1240, deductions15750, and HSA contributions1240. Original `why distributions` points to the November withdrawal, while `why ^bill` lists only the May expense. The native regression checks the gain's withdrawal cause/location explicitly; no expense alias is appended to the withdrawal.

All **26 derived original controls +3 multifile controls** have matching admission. For the controls with numeric gain/distribution comparisons, there are zero unexpected differences (`against-oracles.json`, `oracle-unexpected.json`). Partial310, over-expense1240, repeated620+620, pending expense, unpaid medical claim, and reversed expense direction retain the actual original implemented behavior; there is no amount cap or once-only registry.

Intentional native differences remain explicit:

* Native ordinary named-header/item purpose inheritance is preserved. The reference's named-item classification quirk is not copied via a second classifier.
* Native child Against overrides its parent through the same source-site relation. Original Tail::merge validates then discards ordinary child links. `header-leg-override` therefore has native distributions310 versus reference0; `leg-only-link-discarded` has native0 versus reference620. These two controls are marked intentional differences, not parity successes.
* An unanchored sibling template Against clause is rejected rather than silently ignored or assigned a later written occurrence's clock. Original admits/ignores this special form. Raw before/after controls prove the fixed native rejection preserves the surviving ordinary taxable prefix of620.

The original source/runtime audit and actual test catalog are in the bridge report and `against-original-tests.json`. Original prose promises broader refund/basis behavior than its audited Against runtime implements. Neither that prose nor HSA law references justified adding new statutory policy here. Existing dynamic Focus origin is not expanded by this source-classification change, and the three multifile controls are the executed ordering evidence rather than a claim to replay every original project-loader protocol.

## Reproduction and retained resources

`validate.py` uses direct rustc/Clippy into `/tmp/axiom-against-jiff-build`, borrowing the pinned dependency closure without shared writes. `proof.py` builds/runs the baseline and candidate corpus driver; `oracles.py` executes original-reference and native CLIs. Every attempt has an exact command JSON. `seal.py` regenerates source hashes/budgets from the fixed aef commit and checks the old sealed patch hashes.

The final focused commands are `validate.py integration against`, `validate.py integration rename`, and `validate.py clippy`. Their successful logs are `against-run-attempt13`, `rename-run-attempt4`, and `clippy-build-attempt5`. The complete proof and reference commands are already recorded and were not redundantly rerun for the rename-only guard.

Resource exhaustion was encountered during host/protocol validation while unrelated root Cargo output filled the filesystem. The first failed log remains; protocol subsequently passed30/30. Only this agent's completed reproducible private artifacts were retired after hash/logging. The immutable exact aef baseline is retained until root releases it; no historical source, raw oracle evidence, or shared kernel baseline was removed by this agent.
