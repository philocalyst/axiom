# A compiled graph that remains valid when owned

All 32 formerly public `Book` storage fields now expose borrowed slice, map, set or aggregate views, or copied scalars. An owned book and its clones obey the same boundary as a snapshot. Source edits produce a newly compiled graph. Independent queries use `Program::compile` or the now-public `Expression::compile`; appending expression handles to a finished book is internal to compilation.

This intentionally changes source compatibility: `book.events` becomes `book.events()`, and callers needing detached values clone those values explicitly. The host, input, browser, examples and external tests use this API. It adds no wrapper, allocation or storage-layout change.

Eight compile-fail docs reject mutation and external construction. An owning test warms the source lookup, clones the book, drops its original owner and verifies the exact authored source identities. Editing and recompiling separate sources leaves that graph intact. The projected-part fixture uses borrowed event overlays and resolves each of its six claims independently to its canonical header, part, quantity and occurrence day.

The frozen candidate passed 757 workspace tests, eight compile-fail docs, 642 serial kernel tests including docs, strict Clippy and formatting. All 578 before/after CLI comparisons match exact status, stdout and stderr across 17 unchanged example projects and 34 commands each. This proves preservation of the preceding implementation, not complete reference parity. Root integration with the later bounded hash passed workspace/all-target checking, strict Clippy, compile-fail docs, source-site and scheduler tests.

At this API checkpoint, fourteen internal continuation fixture sites still drained, removed or took canonical events. Equal replay and continuation outputs could conceal invalid provenance when both used the altered graph. The following [event-selection repair](event-selection.md) retains the complete graph through preparation, controls, inference and agenda construction. No source metadata was cleared to hide the issue.

The patch adds 317 physical Rust lines across production, tests and examples; production adds 160. This is an API guarantee, with no source-size or speed claim. The [source proof](../evidence.md#compiled-book-api-proof-tar-gz) includes baseline/candidate sources, the patch, hashes, raw comparisons and checks. Its original candidate is based on `6632bc7`; root retains the later hash optimization separately.
