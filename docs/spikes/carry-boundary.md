# Reuse the carry boundary

`Context::budget_read` already computes the carry start for its cache key. It now passes that start through the existing private `Reading` request, avoiding the reader's duplicate scan. Uncached reads keep their existing fallback. No extra cache, public API or arithmetic policy is introduced.

Luna compared exact optimized kernels from `97239fe`. All eight carry tests and measured outputs match; 1,000 warm reads still allocate nothing. The optimized context shrinks by 57 bytes with unchanged stack frames. The alternate `Carry.start` representation was 76 bytes larger than this handoff and did not establish another benefit. Neither result is an end-to-end timing claim.

The [report](/workspace/axiom-experiments/budget-carry-cache-review/README.md) retains the source patch, assembly, build commands and allocation proof. Proof SHA256: `74c8475695c6ecb6c1f42f546aa794eb31777a3285d16011b8e856e7252d3dd8`.
