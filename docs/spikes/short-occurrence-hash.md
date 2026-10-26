# Bounded occurrence hashing

An occurrence anchor hashes a fixed domain: the contract anchor (16 bytes), an optional `standing` tag (8 bytes), and the signed day in little-endian order (4 bytes). Building a streaming BLAKE3 hasher retained an unnecessary 1,920-byte inline chaining-value stack for this 20- or 28-byte message.

The scheduler now constructs the exact bytes in a 28-byte stack buffer and calls the locked dependency's one-shot hash. Its anchor bytes are unchanged. Luna inspected the dependency and actual optimized assembly, then compared isolated builds with the same toolchain/profile: the specialized `Schedule::next` frame falls from 2,216 to 296 bytes and its symbol from 2,002 to 1,525 bytes. These are static codegen measurements, not elapsed-time or monetary SIMD claims. The earlier inspection used a different build context and reported a 2,136-byte frame; it is not the paired baseline.

The unchanged eager-planner oracle and a direct incremental-hash oracle pass, including both domains, several anchor patterns and signed/boundary day encodings. All 1,443 complete forecast outputs are byte-identical. Planner allocation measurements stay exact: 672 bytes for one daily stream and 1,344 for eight, with allocation-free consumption. Capacity changes were kept separate.

Four scheduler tests pass in the integrated main tree. The [proof](../evidence.md#short-occurrence-hash-proof-tar-gz) retains Luna's exact commands, dependency/source pins, patch, assembly, full forecast matrix outputs and allocation counters. Its surrounding frozen source and matrix inputs are in the separately pinned [lazy-scheduler proof](../evidence.md#lazy-forecast-proof-tar-gz). This change preserves behavior; broader policy and full-product validation remain tracked separately.
