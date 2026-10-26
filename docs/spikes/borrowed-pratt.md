# Compile expressions from cached source tokens

The source compiler already owns parsed token windows. Expression compilation now feeds those windows into the existing Pratt parser instead of lexing another Document. Standalone parsing remains an adapter around that same parser. Programs retain their existing owned text and node storage.

A clean parent Document proves delimiter kinds and maximum nesting. A cancellable scan checks that the selected single-line window keeps its delimiters inside the window. Empty, cut, multiline or issue-bearing input uses the original Document/error path. The private token boundary rebases spans, including contiguous source-code patterns, so expression and navigation spans remain exact.

Canonical expression insertion uses HashTable's lazy entry API in all three paths. Lookup borrows end before construction mutates the Book. Cache hits retain their existing behavior; parsed programs move only after their source lookup borrow ends. This removes repeated insertion branches without another abstraction layer.

The original measured prototype matches 104 independent parser observations and 20 full book cases, including the unchanged 17 reference examples, both fresh-text header controls and 1,000 unique expressions. Comparisons cover AST/source/token/name spans/errors, stable primary model fingerprints, full Runs, revisions and four query views. The report separately demonstrates why randomized StringInterner Debug output cannot serve as a stable whole-Book fingerprint.

| Native allocation measure | Before | Cached tokens |
| --- | ---: | ---: |
| Fresh simple expression calls | 5 | 2 |
| Fresh simple expression requested bytes | 435 | 163 |
| 17 examples' calls | 31,958 | 22,952 |
| 1,000 fresh expressions' calls | 6,328 | 3,328 |

Retained bytes are unchanged. These measurements remove temporary syntax arrays and the indentation stack; they are not a timing, peak-memory or WASM allocation claim. The subsequent lazy-entry cleanup keeps parser code byte-identical and passes the cache/collision/resize/source/cancellation controls; its allocation totals were not separately remeasured. The final combined source cost is +75 physical / +73 nonblank production lines.

Root passes all 137 composed kernel units, strict workspace/all-target Clippy and formatting. The broad composed matrix follows separately. The [original source/measurement capsule](../evidence.md#borrowed-pratt-proof-tar-gz) has SHA-256 `b96360697c24ef54593f6d4f5d1273f627971296649e4a8c673b5757760e8df4`; the [lazy-entry addendum](../evidence.md#pratt-lazy-entry-proof-tar-gz) has SHA-256 `c726f0b43462f964f40ac886a2896082469fbf5dd0af4b4a26830d6dd6d3fa27`. Both preserve their own exact source pins and scope.
