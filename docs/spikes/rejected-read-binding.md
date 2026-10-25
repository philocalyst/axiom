# Rejected spike: minimal bound expression reads

**Decision: do not integrate.** The minimal same-arena candidate preserves the tested semantics, but adds 144 production lines and another Environment hook for small, mixed whole-book timing changes. No function-tag or local-slot expansion was attempted after the paired evidence.

Main was not edited or committed. The retained source snapshot starts at git HEAD `0c481e50a32e69f7c7063c4bc912a2186b312681` and includes the parent's then-uncommitted value-based fields, date/debt behavior and pending tests. Subsequent dense-contract and other main changes are not included in either contender. Both sides use the same retained snapshot except this candidate patch.

## Candidate scope

The compiler binds after `governance::order`, using only immutable Names lookups so existing symbol/tally/module closure IDs are preserved. It changes existing arena nodes in place:

- Plain/purpose names receive a symbol and builtin-read tag. Values, locals and fallback behavior remain environment reads.
- Known numeric units become typed Value literals; known supplied targets become symbol operands.
- Existing tally/total literal-name arguments become fixed arguments. Their recognition helper is shared with the unbound text path.
- A symbol-keyed property adapter avoids repeating interner lookup for plain property reads.

There is no new evaluator, VM, JIT, dependency or local-slot layout. Dynamic property values, dates, parameter scope/rows and caller locals remain dynamic. Local lookup still runs before builtin reads, including locals named amount/from/year/date. Namespaced purposes still bypass ordinary local lookup. The public text evaluator and raw Program compilation remain available with their original unbound behavior; the optional default `Environment::read` hook delegates to `name`.

Dotted field/alias chains, function dispatch, parameter-name resolution and dynamic taxonomy lookup remain on their existing paths. This was intentionally the minimal first candidate rather than a claim that all runtime textual work disappeared. The new tag table also duplicates the spelling-to-builtin mapping alongside its semantic match, increasing maintenance.

Literal arguments need a distinct Argument node: the existing evaluator can return them through `literal_argument` without entering the child node's depth check. Treating them as ordinary constants would change a boundary error. The regression checks 128 and 129 nested evaluation levels against the public unbound evaluator.

`Program::tally_reads` already traverses the AST. This candidate does not remove dependency re-lexing, introduce a dependency cleanup or claim such a benefit. The prior arena/slot microbenchmark is not a whole-book result for this candidate: the current baseline already uses ExprId and this candidate does not implement direct local slots.

## Paired whole-book measurements

Rust 1.99.1, release thin LTO, one codegen unit, uninstrumented system allocator, serial kernel in both probes. Seven alternating baseline/candidate rounds per book, each containing seven sub-samples of 20 complete compiles or folds: 49 sub-samples per version/phase. Both contenders inherit the same two allowed CPUs. Source loading and initial module/compile/fold warmup are outside timing; Source Vec cloning, complete operation and result drop are inside it. The machine was shared with other work; these are medians, not significance claims.

| Book | Baseline fold ms | Candidate fold ms | Fold change | Compile change |
|---|---:|---:|---:|---:|
| Unchanged freelancer | 1.6541 | 1.6525 | -0.1% | +1.9% |
| Unchanged expat | 2.2589 | 2.1772 | -3.6% | +1.7% |
| Asset parts | 0.01793 | 0.01802 | +0.5% | -1.0% |
| Employer templates/tax | 0.08537 | 0.08766 | +2.7% | +2.8% |
| 2,000 expression-heavy receipts | 4.5715 | 4.4562 | -2.5% | -0.8% |

Negative changes mean a lower measured time. The freelancer result is effectively unchanged; some medians regress. No broad fold-speed, allocation or footprint improvement is established. The exploratory unpaired run was visibly noisy and is superseded by `whole-book-paired-a.json`.

These results do not justify this extra layer. They do not prove that a different shared closed-operand model replacing more existing semantic work would fail; no such larger candidate was implemented or benchmarked.

## Semantic and cross-host checks

- Whole workspace/all-target tests: **204 passed, zero failed**, including two new regression tests.
- Strict workspace/all-target Clippy with `-D warnings`: passed.
- Formatting check: passed.
- **12 complete Run Debug dumps** match the retained baseline byte-for-byte: freelancer, expat, assets, employer, expression-heavy, shared caller scopes/locals, lazy malformed errors, recursive depth, three exchange cases and runtime template/pending metadata.
- Actual release WASM build and wasm-bindgen generation passed.
- Native versus actual Node-hosted WASM: **192 complete tables and 12 diagnostic sets across 12 books match**. This check does not include forecast output.

The tests cover builtin shadows, value-based date aliases, purpose/kind distinctions, literal tally/total arguments and the literal-depth boundary. Existing shared property/parameter programs retain caller locals and scopes. The complete-state comparisons cover diagnostics/order/locations, parcel state, effects, pending records and provenance. Deliberate failing inputs retain their existing failures; equality is not a claim that every input is clean or that the rewrite has full reference parity.

Tests/checks used two Cargo jobs with debug information and incremental artifacts disabled to limit disk use; debug assertions remained enabled. No allocation instrumentation was used in the timing probe.

## Actual source delta

| Production file | Added | Removed | Net |
|---|---:|---:|---:|
| compile.rs | 3 | 0 | +3 |
| expr.rs | 141 | 1 | +140 |
| ledger/laws.rs | 41 | 48 | -7 |
| model.rs | 9 | 1 | +8 |
| Total | 194 | 50 | **+144** |

Production nonblank/non-line-comment delta: **+142**. The separate regression test file adds 80 physical lines. The existing arena traversal remains; added cost is operand types, classification, binding traversal, extra node forms and an Environment hook. The literal helper move is included in these totals, not presented as deleted semantic work.

## Preserved evidence

- `rejected-read-binding.patch`: review only; **not recommended for application**.
- `whole-book-paired-a.json`: original paired samples, medians, CPU affinity and methodology.
- `run-comparison-a.json`: 12 complete-state equality results, byte counts and hashes.
- `wasm-parity-a.json`: actual cross-host comparison summary.
- `line-counts.json`, `validation-a.json`: exact size/check scope.
- `probe.rs`: common uninstrumented compile/fold/Run/table probe source.
- `bound_reads.rs`: the two regression tests, independent of new public operand APIs.
- `fixtures/`: expression-heavy input and retained semantic fixture sources.

The session also retains the baseline tar, complete baseline/candidate workspaces, raw logs, full Run dumps, native tables and generated WASM outside this focused review bundle. The candidate is stopped at this rejected stage. No follow-on parser or binding implementation was started.
