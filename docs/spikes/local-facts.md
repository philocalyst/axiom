# Lazy contiguous local type facts

Linking now keeps local type facts in one transient sorted vector. At the first initializer's existing update point, it collects that origin and the remaining initializer origins through `Vec::IntoIter::as_slice`, seeds Deferred facts, sorts/deduplicates once, then updates by binary search. Books without locals do no extra scan, sort, allocation or preparation polling. The explicit iterator drops at the old loop boundary.

Keys come from the existing source-use tape; there is no new declaration arena, map wrapper, flag, per-reference Fact array or retained Book field. Lexical lookup and initializer evaluation order stay unchanged. Rejected declaration-only laws create no slots. Analysis stays 56 bytes; each entry is 20 bytes. Actual capacity can exceed length.

Fourteen complete fact/reference/diagnostic/Run witnesses match the baseline. Cancellation covers collection, the boundaries around sorting and later analysis, including a fresh retry; std sorting/dedup remain finite unpolled intervals. Controlled one-worker measurements give six identical samples per book. At 1024 interleaved locals, allocations fall 642→472, reallocations rise 109→117, and allocated bytes fall 1,423,229→1,401,637. Eight locals add one reallocation; controlled no-local counts remain 149 allocations, 47 reallocations and 24,397 allocated bytes. Returned Book retention matches. A default-worker outlier remains in the evidence with no asserted cause. No timing or peak-memory improvement is claimed.

The isolated source adds 25 shipping physical/nonblank lines and passes 174 unit/integration controls, strict library Clippy and formatting. Root's clean three-way composition over scopes/call metadata/targets passes 197 controls and strict kernel/all-target Clippy. The complete `1dc1680` composition passes the [cross-host matrix](../VALIDATION.md).

[The proof](../evidence.md#local-facts-proof-tar-gz), 26,920,149 bytes, SHA-256 `3e6fa336a64c646c9d783c95b7ca7cdcd3a2505e366d8d01954a799dab1530eb`, verifies all 42 included entries, preserving both actual executables, source/patches, complete witnesses, controlled/raw allocator runs and root integration logs.
