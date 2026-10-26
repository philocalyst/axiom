# Keyed parameters and shared draft analysis

The compiler previously required every parameter row to begin with a date, and the evaluator always interpreted argument zero as a year/date. Valid reference books also contain undated tables:

```axiom
param fee USD
  retail 5 USD
  wholesale 2 USD
```

`fee["retail"]` now selects 5 USD. Dated tables retain exact name tuples and latest-effective-date selection. Both forms use the existing row arena and variant index; a validated `ParameterShape::{Dated,Undated}` supplies the temporal argument role. Optional effective dates represent timeless rows without inventing a calendar date. Runtime decoding, binding, dependency proofs, watches, rename and signature descriptions use this same shape.

Actual reference controls produce 5/7 USD for one/two named keys, 4/3 USD on either side of a dated change, and 50 USD from an undated progressive schedule. Mixed temporal shapes, amount rows without a preceding key, and quoted declaration keys remain rejected. The native extensions of multiple named arities, bare literal keys and source-order last-wins restatements remain distinct from reference policy. Dynamic locals and properties take precedence over literal-key fallback, including captured future Checks.

This checkpoint also makes editor semantics portable. `editor::definition` and `editor::signature_help` borrow the canonical Book and its cached syntax; native LSP converts their typed results into protocol objects. WASM serializes those same results. There is no second symbol index, URI model or financial-query command layer. Table descriptions are constructed once in the shared projection, while static builtin labels/documentation remain borrowed. The native LSP keeps its original UTF-16, cancellation, version and workspace-routing responsibilities.

The browser owns one explicit `Analysis` per draft version and financial date. It captures all changed authored files together, preserving exact source identity across financial preview, definition targets and signature hints. Its base snapshot remains immutable after later session edits or date changes. Unchanged captures share the existing compiled program; changed captures clone source storage only when the first actual change requires it. Signature requests reuse the capture without recomputing its financial preview. Draft text survives navigation and successful application of an earlier submitted version.

The earlier amount-source correction also removes interner-history-dependent normalization: nonnegative closed expressions normalize after binding, while signed computed adjustments retain their existing reversal semantics. Schedules retain their original expression identity directly. Commodity lot selection now resolves from the complete position key, preserving explicit flow/account choices and claim Exact defaults before inherited commodity policy. Unescaped expression text reuses the existing serde borrowed-string decoder and source ranges; escaped text retains decoded ownership. None of these changes broadens the existing source Unicode-escape grammar.

## Executed evidence

Production/test source is `a73b659`, following `bc28742`, `65cee2a`, `42d8bbb` and `cecb5a6`. [Checkpoint records](../evidence/editor-parameters/checks.json) pin source, artifacts and logs. The original-source admission replay retains all 119 reference-clean books; it does not replay their original Rust assertions. The isolated preserved-case comparison retains all 123 cases and 2,091 complete typed tables, including cold/prepared results and compiled projections. New undated cases have separate actual-reference oracles.

The full composition passes 1,270 native tests plus nine doctests, 1,136 serial tests plus nine doctests, strict Clippy and formatting. All 33 Node tests pass. Native/WASM comparisons cover 870 complete tables and 45 query-order workflows. Real 2/4-worker replay, both production URL bases, serial fallback, browser draft/date/race checks, Lens and development/production Git pass.

Ordinary nested argument-expectation scanning allocates zero times across 2,000 measured requests; a separate deep-call test exercises stack spill. This does not make signature outputs, compilation or JSON serialization allocation-free. The borrowed-literal experiment removes one temporary allocation per unescaped literal; it establishes neither throughput nor peak-memory improvement.

The native Parameter remains 80 bytes, and name-use records retain their prior 24/40-byte layouts. Optional effective dates increase each version entry from eight to twelve bytes at this checkpoint. The subsequent [Jiff calendar migration](jiff-calendar.md) replaces the date representation; this checkpoint's measurements retain their original source boundary.

The fair source inventory is 54,975 physical / 54,339 nonblank shipping lines versus 71,765 / 65,756 reference lines (76.6% / 82.6%). Closing these features increased source size. Full compatibility and the half-size goal remain unfinished.
