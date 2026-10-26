# Serialize borrowed browser results

Preview formerly built an owned `serde_json::Value` tree from two typed tables, diagnostics and revisions, then serialized that tree. Document reads similarly copied source paths/text into JSON values. The boundary now serializes private borrowed structs directly. A small `Documents(&Book)` serializer streams its iterator through Serde's `collect_seq`, removing the temporary document vector as well. The iterator retains its exact length hint; returned JSON owns its bytes after serialization.

The public methods and parsed JSON shapes are unchanged, including decimal strings, nulls, arrays, file numbering and read-only system documents. Struct field order can differ from the old JSON map order. The snapshot stays alive through serialization. Tests also retain returned JSON across source replacement and Ledger destruction.

| Warm operation | Original allocation/reallocation calls | Borrowed result |
| --- | ---: | ---: |
| 20 Unicode source documents | 155 | 14 |
| Preview of 1,000 accounts | 81,127 | 5,087 |

Preview requested bytes fall from 14,403,274 to 5,789,635; peak requested live bytes above the operation's starting state fall from 11,152,302 to 2,882,759. These are instrumented Rust allocator measurements, excluding allocator overhead and JavaScript memory. Streaming documents removes one allocation and 24 bytes per document beyond the already measured borrowed-vector variant; its serialization buffer growth is unchanged. The final source cost is +30 physical / +29 nonblank production lines in one file.

The broader experiment also built actual `serde-wasm-bindgen` and transferable UTF-8 JSON variants. Typed inputs and document output performed well, but the measured Chromium worker's 10,000-motion response took 128.20 ms versus 43.69 ms for borrowed JSON, with greater observed worker/UI object retention. Byte transfer showed no consistent latency improvement. The typed prototype also changed malformed-surrogate handling for load/apply. Those alternatives remain research; the shipping change uses the existing JSON API and Serde dependencies. The measurements are fixture/machine observations, not universal performance results.

The original codec experiment preserves separate build targets, actual source/artifact identities, allocation probes, browser timing/memory methods and limitations, 149 complete tables, 12 query-order workflows, two full-width seeds and 22 Node tests for each variant. Its proof has SHA-256 `f137af6ff256b7dbb3efc5df4fdc746852449835329f98bccd381d9b582d22f9`. The [sequence addendum](../evidence.md#borrowed-browser-results-proof-tar-gz) verifies the exact committed DateViews base, final source replay, affected shape/lifetime controls and streaming allocation delta; SHA-256 `3cc5225b759dcf21f272afe0b78b4f7687ef837bea0040633a9af20ff4fab38b`.

Root applied the exact final patch after carry-state sharing. Scoped web/all-target strict Clippy passes. A freshly generated actual WASM module passes all 22 Node tests and both production Chromium workflows: the full editor/import/forecast smoke and the date/history regression. These integration checks are additional to the isolated measurements and do not relabel their source version.
