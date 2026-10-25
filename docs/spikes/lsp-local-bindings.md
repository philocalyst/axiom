# Local binding services and scoped table help

The focused patch adds canonical local definition/references/highlights/rename and scoped parameter/index help. It is based on **e1df566444f09203541706c9b6672bbc86dfe608:rewrite**, including final global rename, services, dimensions, Cow formatting and the already-removed empty-command CodeLens. No main files or frozen scalar/dimension/global-services artifacts were edited.

The sole integration patch is `evidence/lsp-local-origins.patch`, SHA256 **88c9791a32ca082a89d065e5425ae5e7b6ce942ac9ef24f8da7d7cd0c397908e**. This is a focused delta, not a cumulative global-services patch. `files/` includes every changed baseline/candidate source file; complete source pins identify the rest. Reconstruct the full workspace from the exact Git commit with `tools/build_candidate.py --repo /path/to/axiom /new/candidate`.

## Binding model

`Reference` stores `target: ReferenceTarget` and `location`. Target variants carry a global Sym, a local declaration byte offset, or a nonbinding category. LocalOrigin adds the occurrence's file to that offset. Lexical locals remain within their declaration file; caller-dependent property/parameter expressions are not assigned a guessed origin. No second symbol journal, persistent index, parser, evaluator, dependency or Environment hook is added.

The public accessor migration is deliberate: `symbol() -> Option<Sym>`, `kind()`, `is_declaration()`, and `binding() -> Option<Binding>`. `RenameTarget.binding` replaces its global-only name field. `Book::references_to` and `binding_declaration` serve both global and local queries; source-less builtin declarations yield no navigation target. Symbol namespace handling uses existing Names/Sym helpers, without tag masks. The forthcoming Pattern namespace can use ordinary global-symbol target variants; pattern programs are a separate DSL, not expression functions.

The existing producer carries `(Sym, declaration_start)` in its transient ordered environment. It admits actual canonical RuleStep::Let instructions, resolves initializers before pushing their binding, finds the newest preceding declaration, and clears between laws. Local receiver fields select the identifier leaf. The existing rename planner recompiles edits and checks every reference's relocated origin, including unrelated locals during global rename. Captures, unusable identifiers, read-only edits and added compilation failures are rejected. Caller-dependent terms involving affected names receive an explicit conservative rejection.

Builtin fixed argument roles now share one namespace selector between execution and parsed expression hints. Tally labels and total's keyword arguments are classified before local lookup; convention words retain their actual lookup behavior. Grammar/schema literals remain separate. Governance already interns empty tally labels: the regression proves an unused local can adopt such a label while the untouched tally remains zero. No speculative lookup-availability state or financial policy change was introduced.

## Parameter help

The language has no user-defined expression functions. `Book::parameter_in(scope, name)` extracts the runtime's existing scoped table resolver. Signature help uses the canonical law's scope, actual variant arities/keys and declared dimension. It handles both index syntax and the existing parameter-call form, imported ambiguity, incomplete calls and read-only system tables. Unknown/ambiguous names and unknown caller scope yield no invented signature. Missing declared dimensions display “table value”; the service does not invent a static type or key-axis names.

## Validation

Final source passed **438 workspace tests, 342 serial kernel tests, strict workspace/all-target Clippy, formatting and web WASM checking**. The 20 protocol cases include all 17 inherited cases plus three new child/memory cases. They cover ordered rebinding and initializer navigation, surrogate-pair identifiers and invalid UTF-16, exact local edit ranges, read-only US locals, legacy edits, captured version 42 during pending rename, cancellation, nonblocking edits, stale diagnostics, scoped USD/EUR tables, import ambiguity and incomplete indices. The independent stdio replay captured nine meaningful responses, including versioned local edits and an unsupported-CodeLens error.

All 22 frozen global rename tests remain green. The original unmodified reference family fixture also retains all **79 accepted global plans and 869 complete typed tables** under the existing strict name-only normalization. Columns/titles and multisets of complete typed-cell rows are compared; numeric values, membership and duplicate counts are not normalized away. Full compressed raw oracles remain at `/workspace/axiom-sol-lsp-locals-evidence/global-family-final`; this compact package includes summaries, hashes and representative complete oracles. This is preservation within the rewrite, not a claim of full financial equivalence with the Claude engine.

An initial new fixed-role fixture compared concrete USD tallies with an Any-unit amount, producing the same two existing unit errors before/after. Its bytes and errors are retained in the test. A separate valid 5 USD oracle proves the actual fixed-role values. All existing .ax fixtures are unchanged.

## Layout, allocations and source cost

Actual kernel types measured natively and asserted during a WASM library probe:

| Type | Bytes |
| --- | ---: |
| Reference | 20, alignment 4 |
| ReferenceTarget | 8 |
| LocalOrigin / Binding | 8 / 12 |
| RenameTarget | 40 |
| Transient eight-local compiler environment, before/after | 40 / 72 |

Runtime law-value locals are unchanged. Two interleaved allocation samples per variant agree exactly, after warming shipped sources, using the serial kernel and debug0/incremental0 builds:

| Locals / parameter | Reference bytes | Compile allocations | Allocated bytes, before → after | Retained compile bytes | First-fold allocations / bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 / no | 5,020 | 844 | 184,390 → 184,390 | 127,990 | 22 / 8,261 |
| 8 / no | 5,500 | 868 | 194,053 → 194,053 | 132,860 | 23 / 8,581 |
| 16 / no | 5,980 | 887 | 199,647 → 199,711 | 138,141 | 23 / 8,901 |
| 8 / yes | 5,580 | 875 | 197,169 → 197,169 | 135,332 | 23 / 8,581 |

The sixteen-local case allocates and frees 64 extra transient bytes from the existing SmallVec spill. Retained reference storage, fold allocations/reallocations and observed results (1/1/1/10 USD) match. These are allocation measurements on focused fixtures, not a whole-book timing claim.

Net production growth is **330 physical lines / 12,653 bytes**, excluding tests; per-file costs are in source-metrics.json. The table-help module accounts for 102 net lines. This exceeds the initial local-only estimate; it includes the optional scoped table service and shared resolver/classification work. Formatter/folding bodies are byte-identical to the baseline. CodeLens removal is inherited, not counted again.

Local completion, richer expression selection and a complete static type system remain outside this patch. Caller-dependent rename rejection is intentionally conservative. Current physical-row signature context remains unchanged.
