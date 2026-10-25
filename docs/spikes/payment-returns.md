# One payment lifecycle

Deferred settlement and controlled posted returns share `Payment::apply`. A payment owns its immutable source event and a copyable state: `Deferred { remaining, settled }`, `Posted`, `Returned` or `Voided`. Main exposes that state read-only through `state()`. Posted returns are terminal and have no deferred reserve. Returning an already settled deferred payment retains the rewrite's existing partial-settlement extension.

Only source motions named by lifecycle controls retain posted payment state. Capture follows successful posting and uses the existing compound binder's effective legs. Law offspring retain their own causal provenance. An ordinary 10,000-transfer book with no controls retains zero payments and still folds with 19 allocations and zero reallocations.

Same-day or early returns suppress a source only after the payment reaches committed `Voided` state. Invalid controls and failed transaction groups cannot suppress a later source. Controls visit every matching source; repeated codes are legal. Later-leg failure rewinds earlier legs, payment states, settlements and histories through the existing transaction checkpoint.

Claim restoration uses `Settlement::source()`. Its optional cause identifies deferred lifecycle ownership; arbitrary law/group lineage remains in posting provenance. This prevents a returned authored receipt from reopening a claim settlement made by its law offspring. Inference uses the same transition and carries the original unknown's affine column, rather than substituting its zero syntax placeholder.

Prepared forecasts retain their control assumptions. New, removed or changed additional controls fall back to complete replay if they invalidate captured historical payment state. Unchanged branches keep the existing shared prefix and rollback path.

## Independent evidence and limits

The archive records actual reference executable output at `fed4762467258d6f8be8957c4f4d894fd57c1b59`:

- All 28 parent-audit checkpoints with supported reference syntax match balances. Twenty have clean reference checks; the rest include expected repeated-return/re-settlement errors. Four partial-settlement syntax checkpoints are explicitly excluded because the reference rejects that syntax.
- Four independent fixtures match 27 of 28 checkpoints. The disclosed difference is the unknown receipt before its first observation: reference uses a later observation to infer historical cash; the rewrite's existing inference window stops at the query date. After the first observation they agree.
- Four malformed return payloads produce syntax errors and preserve the original receipt in both engines. The rewrite previously ignored these trailing tokens. Direct core-injected invalid controls are also rejected. A valid shared-code fixture applies the return to both sources.
- The unchanged budgeter matches checking/wallet at all 16 captured dates, and its three unknown withdrawals match the reference wallet register at 80 USD each. The two remaining savings discrepancies are envelope-source omissions of 1,100 USD and 486.25 USD. This is not a clean whole-book or complete report-parity claim.

Exchange returns remain explicitly unsupported. Law requirement diagnostics retain their existing financial-commit policy; rollback tests use a genuine inventory failure. Dynamic inference observation policy, full accrual and broader loan/contract semantics are outside this change.

## Checks and cost

The isolated implementation passes 258 tests, strict Clippy, formatting and actual native/WASM comparison of 272 complete tables across 17 books. Main integration passes **301 workspace tests and 255 serial kernel tests**, strict Clippy and formatting, preserving its newer account bindings and posting descriptions. The interrupted ENOSPC run was truncated and is not counted; these are complete reruns with logs under `/workspace/axiom-experiments/verification`.

`Payment` remains 296 bytes and its state 36 bytes. The focused implementation adds 283 production lines before main's small public state accessor adjustment. Main's 10,000-transfer fold still allocates 3,415,637 bytes in 19 calls; this includes the separately measured register-description field. No timing improvement is claimed. Controlled books retain the source state they need; this is not zero allocation for every lifecycle workload.

`payment-returns-source.tar.gz` contains the focused patch, baseline/candidate source pins, raw two-engine audits, numerical comparisons, probes and relative reproduction manifests. It excludes generated targets and compiler/WASM binaries. The original bundle SHA-256 is `4a3c4a34adf43caff046a37a7c6735e092906c3c45e2f594e974e68677bebc68`. The envelope-source experiment is a separate change.
