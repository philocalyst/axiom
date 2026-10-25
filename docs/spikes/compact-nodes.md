# Compact syntax Node spike

This is an isolated candidate based on the frozen `/tmp/axiom-sol-span-migrate` source snapshot. That source was not edited. The candidate changes only `crates/syntax/src/lib.rs` and the LSP call site in `crates/host/src/lsp.rs`; the focused diff is `node-layout.patch`. It retains the source-length rejection at `u32::MAX` and adds no new limits or safety flags.

`Node` stores `tokens: Range<u32>`, `parent: Option<NonZeroU32>` using index-plus-one, and `end: u32`. `token_range`, `parent_index`, and `subtree_end` expose usize views. Conversion is checked when parser writes index fields; read accessors widen the bounded u32 values.

The bound is proven from parser behavior: every nonempty node has at least one token; every token consumes at least one source byte. Therefore node count and lexeme count cannot exceed source bytes. The largest accepted source has `u32::MAX` bytes. End-exclusive node/token counts therefore fit in u32; the greatest parent index is at most `u32::MAX - 1`, so adding one fits the `NonZeroU32` value range.

## Validation

- Parser oracle: all 1,008 archived `.ax` files matched the frozen baseline for source spans, tokens/lexemes, token text pointers, issues, node fields via accessors, child/root traversal, and `token_at` at every byte offset. The two invalid-UTF-8 cases use the same explicit lossy normalization as the archived oracle.
- Full output parity: all 15 fixture books matched the wide-Node candidate byte-for-byte for `Run` Debug, Book/source JSON, diagnostics, and all 16 query tables.
- Workspace validation: 232 tests passed across 32 suites; clippy with `-D warnings` and `cargo fmt --check` passed.
- Browser/WASM: release `axiom-web` built for `wasm32-unknown-unknown`; Node parity matched all 15 books, 240 complete tables, and 15 diagnostic sets.

## Memory and timing

On `profile-10000.ax` (548,979 source bytes), parsing produces 10,004 Nodes with no reallocations. Native `Node` size is 56 B wide versus 28 B compact. The retained Node vector falls from 560,224 B to 280,112 B. Parse-only allocation fell from 1,520,672 B to 1,240,560 B, and live bytes fell by the same exact 280,112 B; both paths used three allocations and zero reallocations.

The whole-book allocation probe on that fixture also saved exactly 280,112 B on cold compile: allocated bytes 6,437,333 to 6,157,221; retained live bytes 5,968,392 to 5,688,280. The allocation count remained 127. Warm compile allocation profiles were identical (122 allocations; 4,916,517 bytes allocated; 4,447,640 live), because unchanged `Source` clones reuse their cached parse. Preview reparse saved the same 280,112 B.

Timing medians are noise-level: direct parse 6.565 to 6.502 ms; cold compile 14.825 to 14.781 ms; warm compile 7.935 to 7.745 ms. No speedup claim is supported.

Native indexed field access uses the 28-byte stride and a 32-bit load; the usize view zero-extends without a runtime conversion helper. `parent_index` decodes the zero niche without a branch in the wrapper probe. On wasm32, the compact access uses `i32.mul 28` and a 32-bit load; the wide layout used `i32.shl 5` for its 32-byte stride. `Option<NonZeroU32>` is 4 B on both. The wasm memory saving is 4 B/Node, versus 28 B/Node native. Parser-write conversions remain checked; their high-word tests are inside the per-node write path and are not present in read accessors.

Artifacts include the source pin, corpus and whole-output comparisons, memory/timing results, and native/wasm assembly under this directory.
