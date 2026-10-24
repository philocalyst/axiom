# Shared computed quantities

Journal amounts now use the existing expression arena, exact numeric operators
and evaluator. The parser reads the journal's term/`up to` grammar without
swallowing following clauses. A literal keeps its fast path; closed arithmetic
becomes a Quantity during compilation. Only operands that need live state enter
a sparse, anchor-indexed expression array. Event gains no fields.

The conserved Flow binder accepts Book for its static precision/sign policy and
captures computed operands before posting. Its usual scratch stays on the stack;
only unusually many computed legs spill. A failed later operand cannot commit an
earlier leg. Source quantities borrow the same evaluation context as laws, with
the actual source scope and no fabricated rule. Derived movements retain their
concrete quantities even when their provenance reuses an authored anchor.

This closes literal-only assertions and the exchange decoder's overwritten
received side. It also handles exact fractions, caps, live account reads and
scoped parameter reads. Incoming legacy two-amount forms preserve their own
orientation. Joining expression tokens now writes one pre-sized String instead
of allocating a temporary token vector. Ordinary movement tails use the same
closed validation as compound tails.

Main passed **459 workspace tests, 363 serial kernel tests, strict Clippy and
formatting**, then rebuilt release native and SIMD WASM. Six actual-WASM tests
include the same authored computed-quantity fixture used by Rust. All 101
standard and 195 additional complete native/WASM tables compare exactly. The
additional matrix covers 13 books, including errors, and retains revisions,
anchors, spans and all typed cells without normalization.

Seven direct reference comparisons match every balance row and check exit:
passing/failing computed assertions, both outgoing exchange operand positions,
caps, fractions and a live balance read. These are numerical balance comparisons,
not equality of the different report schemas. Raw reference failures remain:
incoming amount-before-arrow syntax, pending computed amounts, the second `of`
object clause and bare account-expression assertions are accepted extensions of
the rewrite. Its stronger inference through closed computed amounts also remains
an explicit difference. Initial duplicate-stdlib fixtures and the first runner's
environment error are preserved alongside the corrected controls.

The 10,000-transfer allocation probe still parses with three allocations and
folds with eight allocations, zero reallocations and 2,685,612 requested bytes.
It materializes 10,000 required postings and no physical cash parcels. This is a
focused allocation result, not a speed claim or a zero-allocation whole ledger.
The unchanged example check remains 8/17 clean, versus the reference's 7/17;
that does not establish complete financial parity.

Live expressions conservatively block affine inference and are not inputs to
the precompiled loan schedule. A separate source-context probe also identified
that implicit journal `self`/`balance` need stricter typing: reference `self` is
a flow rather than its account. That restriction is being addressed separately;
this checkpoint does not claim its current permissive fallback is language parity.

The compact proof contains the focused implementation delta, source hashes,
commands, complete cross-host tables, reference controls, retained failures and
build/test logs. Its baseline is Git `5e6feea8:rewrite`; no dependencies, targets
or executable binaries are bundled.
