# Store identity before rendering

The generated bank code is a 96-bit BLAKE3 prefix. The identity map now stores that value directly in a private u128-backed `BankId`; `Display` renders its existing fixed-width spelling only for source or errors. Checked `FromStr` accepts exactly the old lowercase canonical form. Uppercase, wrong-width and unrelated manual codes cannot accidentally become generated identities. No second lookup table or cache is added.

The isolated 10,000-row comparison retains the exact 3,405,717-byte preview JSON, including all IDs, normalized records and proposal text. All 14 existing alias/manual/conflict oracle outcomes are unchanged. This is a storage change; the old alias-propagation faults remain explicitly outside it and are being corrected separately.

| Preview cost | Rendered String keys | BankId keys |
|---|---:|---:|
| Allocations | 61,474 | 51,474 |
| Reallocations | 50,101 | 40,101 |
| Requested bytes | 19,795,939 | 19,388,979 |

CSV reading is unchanged at 110,038 allocation calls. The candidate passes 267 isolated Rust tests, strict Clippy and its real WASM comparison. Main integration additionally passes the input suite and all 20 native statement tests with the newer scalar/account/payment kernel. No general timing improvement is claimed.

`bank-id-source.tar.gz` preserves the focused patch, frozen before/after source, complete-output hashes, oracle cases, measurements and non-vacuous application proof. Its original SHA-256 is `8bc67e9e44e842e513b07b3fbf1634d355f27a0537d34638f6c0cf1719690775`. Shared-motion alias state and its separate allocation cost are a subsequent change.
