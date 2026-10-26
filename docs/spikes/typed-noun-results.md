# Typed noun results and browser Lens

Named cells carry one borrowed full-name value and its namespace. Serde emits the existing text shape with optional link metadata, for example `{"type":"text","value":"me/checking","link":"value"}`. The name is both display text and exact link identity. Cell storage remains 40 bytes native and 32 bytes on WASM. Detached tables own the same single name string.

An optional `Query.target_namespace` selects an exact name. Kind membership uses the resolved symbol, preserving the distinction between a kind and a same-spelled account. Ordinary search keeps its existing behavior. Memo text, decorated labels and amounts retain their display meaning. Typed Why results include real declaration identifiers for source navigation; imported system declarations remain read-only.

The browser traverses these nouns through the shared Why query and table renderer. Requests capture source revision, generation and financial date; a stale response cannot reopen Lens after a date change. Draft previews remain display tables. CLI display moves into Cell's ordinary Display implementation.

The Cell deserializer now explicitly rejects unknown fields. This prevents a legacy Text branch from silently discarding link identity before Serde reaches the typed variant. Valid legacy shapes remain supported; the stricter malformed-input behavior is tested and intentional.

The isolated 247acba composition passes 65 focused kernel tests, 27 LSP protocol tests, strict Clippy/formatting, Node/import controls and production browser workflows. Its 51 text reports are byte-identical to the actual baseline CLI; parsed JSON differs only in 90 optional link fields. Production source grows 164 physical / 163 nonblank lines, with no new dependency.

Root's composed native/WASM run passes 149 complete query tables, forecast/order/seed controls, all 22 Node tests, strict workspace/all-target Clippy and every library test. Production browser smoke, date/history and Lens pass. Root found and corrected a browser-test synchronization race: the second import reused the prior success notice and 7-USD row. The final test waits for the replacement revision and removal of the old account before holding the real Why response. Its same-revision date assertion remains intact. Root also makes screenshot output portable and adds the Lens test command.

The [canonical capsule](../evidence.md#typed-noun-results-proof-tar-gz) retains the source patch, original report and pins, raw CLI comparisons, actual CLI/WASM artifacts, measured layouts, screenshot, final logs and root test correction. Its SHA-256 is `d7caf497a9d8ba45b337d8c08e4e2c30a0f8b2a3ef58f5b321262b585410fb35`. Other historical tests/artifacts remain in the original workspace proof directory; the capsule manifest records its selected files and original hashes.
