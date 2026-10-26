# Source descriptions from primary ranges

The compiled graph no longer retains a duplicate descriptor per source site or a temporary parent array per part. Checked primary arena ranges preserve the original Event/Stream/RuleStep/Part IDs. A part stores its actual parent in the former leaf-ID slot; its leaf ID derives from the canonical part index and travels through actual borrowed bindings. No identity is reconstructed from money, locations, anchors or pointers.

`Book::source_sites()` now returns a borrowed exact-size iterator of descriptions; `source_site()` returns a small description by value. `part_source(index)` replaces direct Part.source reads. `Rule::source()` replaces its public field. Manual Bound/AuthoredSource/Part-template construction carries transient identity explicitly. These are source API changes.

Root composition passes 152 focused checks, including 104 unit tests, plus strict workspace/all-target Clippy and formatting. The frozen representation proof separately passes 808 workspace tests, 686 serial kernel tests, nine workspace doctests, 578 complete before/after CLI results and all 25 native/WASM source-and-financial fingerprints. These are preservation checks, not additional reference-engine parity claims.

On the frozen narrow 5,000-flow book, compilation saves two allocations, 220,012 allocated bytes and 180,012 retained bytes. Part remains 192 bytes native / 176 WASM and SourceRef remains eight bytes. The chosen representation grows transient templates and MotionRef; wide WASM evaluation requests 25,600 extra temporary bytes. Direct descriptor lookup is slower than the former array. Shipping source grows 69 physical / 65 nonblank lines. This is a measured retained-memory tradeoff, with no source-size or general speed win claimed.

The [frozen proof](../evidence.md#source-ranges-proof-tar-gz) preserves alternative representations, exact sources/identities, actual binaries, measurements and invalidated early experiments. SHA-256: `df1e3df1a62e49d245ac7d101e9733f2af52101f7f3ca3661fb3040f9b7b5592`. Flattening primary rule instructions remains a separate experiment.
