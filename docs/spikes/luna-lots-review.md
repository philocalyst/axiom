# Lots sort and sparse-event assembly review

Scope: optimized native x86_64 and wasm32-unknown-unknown Rust assembly for the copied-Lot sort and the lazy index sort. The builds start from axiom commit 9198dc3, with patch 04 applied to both and patch 05 applied only to the index candidate. This isolates the representation delta from the semantic sort-key change. The reconstructed candidate's query.rs is byte-identical to current main; its ledger.rs predates two unrelated LoanState cadence/check edits. No source was changed.

## Findings

The index sort does reduce how much payload the sort carries. Lot is 68 bytes and Vec<Lot> moves each row during sorting. Native assembly advances row addresses by 68 bytes and contains four 16-byte XMM load/store pairs plus a trailing 4-byte piece in Lot movement paths; WASM uses a 68-byte stride. With indices, the temporary vector stores 8-byte usize values (4-byte on wasm32), and the sort accesses parcel columns by index. Native sort loops use 8-byte slots; wasm32 uses 4-byte slots. The comparator reads account/unit, acquisition, origin, tie, held-since, wash-match, quantity, and basis fields only as preceding key comparisons tie.

This is a real reduction in temporary sort payload and element movement, not a demonstrated speedup. The existing paired allocation report records 983,040 fewer allocated bytes for a complete 10,000-row Lots query (19.2% of total query allocation), and a 60.9% reduction for its filtered view. Allocation/reallocation counts remain 4/38. Those values come from the existing query allocation evidence, not this assembly run.

Assembly does not show a generated-code-size reduction. In normalized native object output, the selected sort helper group is 7,420 bytes for copied Lots and 7,652 bytes for indices; query::query is 108,966 versus 109,158 bytes. The index path removes small_sort_general<Lot> (2,604 bytes) but has a larger quicksort<usize> body (5,271 versus 2,290 bytes) and an index sort shim. Combined selected functions are 424 bytes larger for the index variant. These are unlinked function body sizes after converting rustc .prefalign directives to .p2align; they are not linked binary sizes. Full assembly text is also slightly larger for the candidate. No WASM module was linked, so WASM assembly text is not a binary-size measurement.

Stack assembly has a similar caveat: small_sort_general<Lot> reserves 3,416 native bytes / 3,344 wasm bytes, while index quicksort<usize> reserves 344 / 128 bytes. The index comparator reserves 128 / 96 bytes versus 232 / 192 bytes for the Lot comparator. These are per-function reservations; they do not establish full-query peak stack because the active call path and recursion matter.

The sparse computed-event path is borrowed when there are no live computed operands: computed_amounts returns a borrowed slice selected by two partition_point searches; an empty slice leaves Cow<Event> borrowed, so no event clone or allocation occurs. Events already carrying cause return borrowed immediately. Errors in expression evaluation also happen before to_mut. For a live expression that evaluates successfully, Cow::to_mut clones the Event inline. In the pinned Event, every field is Copy except Codes; Codes::Many(Arc<[Sym]>) clones by incrementing the shared reference count, and Codes::None/One copy their inline value. Therefore Event promotion itself does not allocate. The prior draft's sidecar-allocation caveat was incorrect: it had copied fields from a different Event snapshot and is superseded.

The layout probes report Lot = 68 bytes, align 4 and Event = 256 bytes, align 8; Codes = 24 bytes, align 8 in both builds. The Lots change does not change Event layout. The temporary sort vector changes from 68-byte records to machine-word indices. The implementation stays a borrowed view over the authoritative parcel columns and introduces no per-lot heap object or cached key.

## Evidence and limitations

- assembly-native-excerpts.txt and assembly-wasm-excerpts.txt preserve representative emitted sort and movement instructions.
- native-code-sizes.txt records normalized native function sizes and per-function stack reservations.
- source-excerpts.txt records the Rust mechanisms and source line numbers.
- source-pins.txt records source, patch, and generated assembly hashes.
- layout_probe.rs, event_layout_probe.rs, and layout-results.txt record the layout checks.
- The original release allocation records and the paired parity summary are included as original-allocations-release.json, original-allocations-release-summary.txt, and original-comparison-summary.txt. The larger source/build proof package is not duplicated.
- Assembly cannot predict runtime from comparator indirection versus reduced payload movement. No timing was measured in this review, as requested.
