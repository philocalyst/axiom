# Select execution without changing source identity

`ledger::EventSelection` borrows one complete compiled Book and either a prefix or a strictly ordered slice of canonical EventIds. It allocates no selection storage. Execution ordinals remain separate from source IDs. Its evaluation, inference, controls, price preparation, calendar, loan openings and continuation paths all use that same selection; templates and declarations remain in their original graph.

All fourteen internal fixtures that previously drained, removed or took events now retain the complete Book. Independent checks resolve every compiled site and recursively follow posting, payment, parcel, claim, instance and historical provenance before comparing replay with continuation. Tests cover sparse unknown-amount inference, projected parts on a new day, generated missed claims and compound child-code controls. The latter exposed and fixed a real cold-fallback classification dependency.

Run retains one private selected observation-start scalar. This additionally closes external Run struct-literal construction. Existing result fields remain readable. Root integration also passes the selection to temporal planning: excluded earlier facts and quotes cannot establish an `ever` origin. Static source declarations remain available.

The frozen candidate passed 762 runtime workspace tests, nine docs,648 serial tests, strict Clippy and formatting. All 578 exact default-selection CLI comparisons match the preceding implementation. Root integration with live forecast policy, temporal watches and physical totals passes 804 workspace tests, nine docs and strict Clippy. It preserves the financial observation hooks and adds a regression for excluded temporal origins.

The isolated patch adds 189 physical production lines and 472 test/proof/fixture lines. This is an invariant and embedding repair, with no speed, allocation-reduction or half-size claim. The [source proof](../evidence.md#event-selection-proof-tar-gz) contains both source snapshots, patches, pins, independent validation, raw default-selection comparisons and root checks.
