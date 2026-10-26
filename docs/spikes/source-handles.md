# Checked expression source handles

File-backed expressions now store a checked `NonZeroU32` file handle and their original source span. Rust uses the unused zero value to distinguish generated ranges without a separate discriminant. Construction and decoding have named boundaries; project and library indices remain zero-based everywhere else. Generated text and public source identities are unchanged.

The source descriptor measures 12 bytes instead of 16 on native and WASM. Native expression records remain 40 bytes; the WASM layout witness reduces a record from 32 to 28 bytes. This saves four bytes per WASM record capacity, without establishing a whole-book memory percentage. The conversion explicitly rejects the last private file index rather than wrapping. No unsafe code or manual bit tagging is involved.

Ten selected controls cover actual project and library sources, generated ranges, capacity boundaries, arena rollback and interning. Composition with the semantic contracts passes 169 unit/semantic/Kind controls, strict workspace/all-target/all-feature Clippy and formatting. The cancellation test uses the same checked constructor. The subsequent [complete native/browser checkpoint](../VALIDATION.md) passes with fresh serial and threaded modules.

The change adds 17 shipping physical lines and 15 nonblank lines. [The proof](../evidence.md#source-handle-proof-tar-gz) includes the isolated patch, layouts, source costs and combined focused logs: 2,557,622 bytes, SHA-256 `302d708ab4b15a5c7b5c5e882f0b3a35aee47d52b7f773ed9d34ab61a11174ad`.
