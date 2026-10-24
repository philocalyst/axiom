# Compiler-owned binding tape: coherent checkpoint

The focused patch replaces the heuristic statement/token reference scan and the quadratic `Program::name_hints` parent search with grammar-owned source uses and one iterative parsed-node visitor. It also supplies the missing implicit Entity producer required by the merged partial name resolver. This is a correctness checkpoint, **not a source-size win**: formatted production code grows 459 physical / 455 nonblank lines; tests grow 147 physical lines.

## Source authority and scope

Baseline: the parent's immutable `/workspace/axiom-experiments/stream-integration/rewrite` source checkpoint `13a288d17b06a490625b5715b7673b0c7d4a7b8a96408a5e5019104de2a9c3c1` (302 source files plus two manifests). It already contains Stream, typed InputIds and BoundPrograms, real By, partial lookup, cached formatter routing and the earlier editor services. The candidate is `/tmp/axiom-sol-binding-stream-candidate`. Main was never edited. `source-pin.json` pins every changed before/after file; `sources/` contains those exact bytes. `binding-producer.patch` is the only integration delta. It excludes the separately frozen rename-membership optimization and all prior prerequisite patches.

## What changed

* Compiler grammar records real authored endpoints, declaration leaves, units, purposes, parameters, property sites and expression sites. Forward linking resolves these recorded uses, rather than reparsing every statement's words. Declaration offsets are captured where grammar consumes them.
* `Program::visit_name_uses` walks actual numeric nodes with an explicit SmallVec stack. Normal expression, Pattern, Unit, supplied endpoint, fixed builtin lookup and parameter-callee roles stay distinct. Dotted Pattern receivers remain normal expressions. A 10,000-term left-associated source expression proves the visitor does not assume the parser's nesting bound also bounds AST depth.
* Ordered local declarations use the same canonical Reference tape; each expression captures its preceding declaration range. Initializers resolve before the new declaration. Stream's early reference sort/dedup was removed because it invalidated these ranges; the compiler's existing final target-aware sort/dedup remains authoritative.
* Expression uses capture the actual optional InputSchemaId. Existing schema BoundProgram numeric-node bindings suppress global reclassification of InputUse leaves, preserving Input/global same-spelling coexistence without a second journal or name/span guessing. All 16 Stream tests pass.
* Actual party grammar produces implicit Entity definitions at the first endpoint mention. Declared path spellings, visible kinds/purposes/commodities, addresses, contract roles and kind slots constrain implication; strict suffix mentions defer to longer paths. Existing account address plans are retained when new implicit names are linked. Implicit entities do not automatically become owned holdings or create cash roles.
* Default contract parties have a cursor-hidden typed `ImplicitParty` dependency. The tape remains 20 bytes (`ReferenceTarget` 8). One token can denote a contract and its implicit party, so related rename conservatively requires an explicit `with`; unrelated rename remains available. There is no duplicate ordinary declaration span or placeholder command.
* Source binding selects locals/context/properties/tallies/parameters/constants before optional parameter-row vocabulary. This exposes `charge`→`b` capture rather than preserving an unsafe Literal classification. Entity/Word collisions remain conservatively guarded. Truly unbound Pattern names reject their owning law before a later Count can execute; prefixed Purpose names use their actual typed namespace.
* Parsed boolean words retain the same precedence and fixed argument roles as ordinary authored names. A boolean-typed property is lowered through its actual slot, while local true/false bindings and fixed tally(false) remain distinct. Empty stays a literal and is not shadowed.

## Validation on the exact frozen source

* `cargo test --workspace --all-targets --no-fail-fast`: **629 passed, 0 failed**; raw complete log `raw/workspace-final.log` (79 target summaries). This includes all 23 real stdio/memory protocol cases: UTF-16/CRLF, captured versions, cancellation/nonblocking edits, local/parameter/global rename, read-only libraries, semantic tokens and navigation.
* `cargo clippy --workspace --all-targets -- -D warnings`: passed, no lint exemptions (`raw/clippy-final.log`).
* `cargo fmt --all`: passed; formatted bytes are pinned.
* Focused existing assets/Stream/local/parameter/rename plus long-expression suite: 63 passed before the additional producer controls. Final workspace includes all four producer controls.
* Patch dry-run against the exact baseline passed.

The original full run and its real failures remain in the separate working evidence, rather than being counted as validation. It caught the early Stream sort and an incorrect prefixed Purpose static check; both were corrected before the final run. Source-bound reference controls and raw actual-reference results are under `reference-controls/`.

No fresh serial-feature, release/WASM, full 869-table rename sweep, complete baseline-versus-candidate tape differential or paired producer allocation/timing run is claimed in this checkpoint. Existing numerical/oracle and original-book compatibility tests pass, but that does not prove all whole-book outputs identical. These broader proofs can follow the coherent merge. The independently frozen membership profile is a different patch and is not evidence for producer performance.

## Intentional legacy expectation changes

Original fixture source bytes are retained.

1. `let wallet=cash; wallet.balance`: Kind cash precedes Place cash in actual reference lookup; reference rejects balance on that Kind. The old navigation fixture now retains its identity/span proof and expects the error; a distinct self/checking positive case remains clean.
2. `charge[year,b]` followed by renaming parameter charge→b captures the key as the parameter. It is now rejected. An unused-table rename separately verifies row-key identity across interning changes and compares complete report outputs plus row metadata.
3. An Entity family compared to a Word coverage label family is not a safe nonbinding literal use. Actual reference rejects Name-versus-Entity comparison. That rename is conservatively rejected; unrelated builtin min spelling remains unchanged and renamable.
4. local true/false are legal in actual reference and resolve numerically in ordinary expressions. Empty is accepted as a declaration spelling but remains the empty expression literal (zero counted value); it is not generalized into a shadowable node.

## Remaining simplification

The compiler still defers too many already-known facts (`Bound`, `ParameterDeclaration`, `ImplicitKind`, some qualifiers) in a broad cloned source Context, and the property branch still selects cached token ranges after grammar consumption. This is the next concrete source cut: append canonical References immediately for known bindings and retain minimal pending records only for genuine forward endpoint/expression/address resolution. No second retained binding journal, facade over the old scan, new evaluator, helper macros or artificial ID limits are proposed. The current positive line delta must not be presented as architectural compression.
