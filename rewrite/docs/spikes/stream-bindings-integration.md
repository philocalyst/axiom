# Streams and source bindings: integrated checkpoint

Contracts own typed input schemas and independent payment streams. Numeric expression
nodes bind inputs once; an input spelling never becomes a global value. The compiler
records source uses while consuming grammar, then resolves genuine forward uses into
one canonical reference tape. Ordered local ranges stay valid until the final sort.

The implementation combines the independently pinned
[stream](contract-streams.md), [partial lookup](partial-name-lookup.md), and
[binding producer](compiler-bindings.md) checkpoints. It retains the input record
arena and borrowed string decoding from `d6779c6`, computed deadlines, Filed/Limits,
and explicit Attribution. No older whole-file snapshot replaces those changes.

Validation on the integrated source:

- `cargo test --workspace --all-targets --no-fail-fast`: 630 passed, zero failed,
  including all 23 host LSP protocol cases.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed without exemptions.
- `cargo fmt --all -- --check` and `git diff --check`: passed.
- The additional scope regression keeps the contract's exact 118.60 USD payment,
  reports `unknown value water` in an unrelated guarded law, records no global
  `water` reference, and produces no effect from that guard.

The first scope-test expectations incorrectly assumed a compile-time error and then
the unwrapped expression error code. Law errors use `Code::Law`. A `require` records
a failed check without suppressing subsequent counts, so the final regression uses
an actual guard. These were test-authoring corrections; the production implementation
did not change during these runs. The original failed logs remain in the working
verification evidence.

This checkpoint adds supported behavior and fixes source identity. It does not prove
the final size goal or complete financial/forecast parity. The individual source-only
proof archives preserve their exact baselines, measured costs and narrower cross-host
claims; those claims are not expanded to this combined source without rerunning them.
