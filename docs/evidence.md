# Research evidence

The current [parser/browser checkpoint](evidence/parser-authority/checks.json) retains fresh native/serial/threaded build and runtime checks, independent preservation comparisons, source/artifact pins and parser layout/allocation results. Its [manifest](evidence/parser-authority/manifest.json) covers 42 text files totaling 378,237 bytes.

The earlier [temporal-frontier checkpoint](evidence/temporal-frontier/checks.json) retains bounded text logs, source/artifact pins, actual CLI pairs, continuation probes and shipping assembly excerpts. Its [checksum manifest](evidence/temporal-frontier/manifest.json) covers 49 files totaling 359,778 bytes. Earlier [routing](evidence/borrowed-routing/checks.json) and [Goal/member evidence](evidence/goal-members/checks.json) keep their original source boundaries.

Historical proof archives are retained in Git history, outside the current checkout. The [manifest](evidence.json) records every original repository path, immutable blob ID, containing commit, exact byte count and SHA-256. This boundary removes 1,280,035,822 bytes (145 archives) from the checkout; a full clone still retains the historical Git objects. Removing evidence payloads is not a shipping-code reduction; the recovery script counts as shipping glue. Historical results retain their original scope.

From the repository root, use Python 3.8 or newer and Git with `--no-lazy-fetch` support:

```sh
python3 scripts/evidence.py list
python3 scripts/evidence.py verify
python3 scripts/evidence.py export adaptive-cash-source.tar.gz --dest /tmp/axiom-evidence
python3 scripts/evidence.py verify adaptive-cash-source.tar.gz --dest /tmp/axiom-evidence
```

`verify` checks local Git objects by default; with `--dest` it checks exported files. Names may be supplied to verify only selected archives. `export` streams one blob into a temporary file, checks its size and SHA-256, then publishes the original filename atomically. Existing files and symlinks are refused. It neither extracts archives nor changes files in the checkout. `--repo PATH`, before the command, selects another local repository containing the history.

All entries are recoverable from commit `42fcf3cf7facd772a90b3bca2d0978d94f070c75`. Keep this history when migrating the repository. The reader disables automatic lazy fetching and never initiates a fetch. If an object is unavailable in a shallow or partial clone, obtain the history containing that commit from the repository's trusted remote manually, then retry. For a shallow clone, `git fetch --unshallow origin` is one option when the remote retains this history.

The index below gives stable destinations for historical reports. Export by the original filename; consult the manifest for full object and content hashes. Historical claims, source pins and limitations remain in the reports that link here.

| Archive | Bytes |
| --- | ---: |
| <a id="adaptive-cash-source-tar-gz"></a>`adaptive-cash-source.tar.gz` | 13,502,117 |
| <a id="address-roles-source-tar-gz"></a>`address-roles-source.tar.gz` | 130,578 |
| <a id="alternating-role-placement-proof-tar-gz"></a>`alternating-role-placement-proof.tar.gz` | 3,812,995 |
| <a id="arena-ordered-analysis-proof-tar-gz"></a>`arena-ordered-analysis-proof.tar.gz` | 13,604,813 |
| <a id="attribution-proof-tar-gz"></a>`attribution-proof.tar.gz` | 364,404 |
| <a id="available-proof-tar-gz"></a>`available-proof.tar.gz` | 24,508,229 |
| <a id="bank-alias-ownership-source-tar-gz"></a>`bank-alias-ownership-source.tar.gz` | 735,689 |
| <a id="bank-id-source-tar-gz"></a>`bank-id-source.tar.gz` | 25,448 |
| <a id="bank-import-source-tar-gz"></a>`bank-import-source.tar.gz` | 147,532 |
| <a id="bank-input-boundary-source-tar-gz"></a>`bank-input-boundary-source.tar.gz` | 391,959 |
| <a id="bank-mixed-import-source-tar-gz"></a>`bank-mixed-import-source.tar.gz` | 710,339 |
| <a id="bank-multicast-source-tar-gz"></a>`bank-multicast-source.tar.gz` | 1,125,176 |
| <a id="borrowed-browser-results-proof-tar-gz"></a>`borrowed-browser-results-proof.tar.gz` | 6,666,706 |
| <a id="borrowed-pratt-proof-tar-gz"></a>`borrowed-pratt-proof.tar.gz` | 7,053,517 |
| <a id="bounded-decimal-proof-tar-gz"></a>`bounded-decimal-proof.tar.gz` | 7,748,214 |
| <a id="browser-git-source-tar-gz"></a>`browser-git-source.tar.gz` | 3,580,894 |
| <a id="budget-carry-proof-tar-gz"></a>`budget-carry-proof.tar.gz` | 273,226 |
| <a id="builtin-contracts-proof-tar-gz"></a>`builtin-contracts-proof.tar.gz` | 33,627,470 |
| <a id="call-targets-proof-tar-gz"></a>`call-targets-proof.tar.gz` | 1,422,079 |
| <a id="callee-dispatch-proof-tar-gz"></a>`callee-dispatch-proof.tar.gz` | 59,847,358 |
| <a id="capital-polarity-audit-proof-tar-gz"></a>`capital-polarity-audit-proof.tar.gz` | 276,962 |
| <a id="capital-recognition-proof-tar-gz"></a>`capital-recognition-proof.tar.gz` | 21,596,060 |
| <a id="carry-state-sharing-proof-tar-gz"></a>`carry-state-sharing-proof.tar.gz` | 18,095,439 |
| <a id="checkpoint-1dc1680-proof-tar-gz"></a>`checkpoint-1dc1680-proof.tar.gz` | 27,210,866 |
| <a id="checkpoint-370ba87-proof-tar-gz"></a>`checkpoint-370ba87-proof.tar.gz` | 30,428,872 |
| <a id="checkpoint-45ef505-proof-tar-gz"></a>`checkpoint-45ef505-proof.tar.gz` | 24,766,550 |
| <a id="checkpoint-b258ea1-proof-tar-gz"></a>`checkpoint-b258ea1-proof.tar.gz` | 13,610,228 |
| <a id="checkpoint-d817212-proof-tar-gz"></a>`checkpoint-d817212-proof.tar.gz` | 13,957,239 |
| <a id="checkpoint-ownership-core-proof-tar-gz"></a>`checkpoint-ownership-core-proof.tar.gz` | 26,444,866 |
| <a id="checkpoint-tagged-quantized-core-proof-tar-gz"></a>`checkpoint-tagged-quantized-core-proof.tar.gz` | 31,924,200 |
| <a id="claim-fulfillment-integration-tar-gz"></a>`claim-fulfillment-integration.tar.gz` | 40,536 |
| <a id="claim-fulfillment-proof-tar-gz"></a>`claim-fulfillment-proof.tar.gz` | 28,041,403 |
| <a id="claim-recognition-proof-tar-gz"></a>`claim-recognition-proof.tar.gz` | 33,657,981 |
| <a id="claim-terms-proof-tar-gz"></a>`claim-terms-proof.tar.gz` | 2,386,281 |
| <a id="compact-nodes-source-tar-gz"></a>`compact-nodes-source.tar.gz` | 33,528 |
| <a id="compact-parts-source-tar-gz"></a>`compact-parts-source.tar.gz` | 34,290 |
| <a id="compiled-book-api-proof-tar-gz"></a>`compiled-book-api-proof.tar.gz` | 3,413,816 |
| <a id="compiler-bindings-proof-tar-gz"></a>`compiler-bindings-proof.tar.gz` | 233,137 |
| <a id="computed-amounts-proof-tar-gz"></a>`computed-amounts-proof.tar.gz` | 94,342 |
| <a id="computed-by-proof-tar-gz"></a>`computed-by-proof.tar.gz` | 963,869 |
| <a id="const-arity-proof-tar-gz"></a>`const-arity-proof.tar.gz` | 17,056,139 |
| <a id="consuming-tails-proof-tar-gz"></a>`consuming-tails-proof.tar.gz` | 120,005 |
| <a id="context-values-proof-tar-gz"></a>`context-values-proof.tar.gz` | 153,477 |
| <a id="contract-streams-proof-tar-gz"></a>`contract-streams-proof.tar.gz` | 668,793 |
| <a id="cooperative-compilation-proof-tar-gz"></a>`cooperative-compilation-proof.tar.gz` | 73,622 |
| <a id="corporate-loan-audit-proof-tar-gz"></a>`corporate-loan-audit-proof.tar.gz` | 7,937,954 |
| <a id="counted-projection-patches-tar-gz"></a>`counted-projection-patches.tar.gz` | 6,490 |
| <a id="cross-host-6c76f7c-proof-tar-gz"></a>`cross-host-6c76f7c-proof.tar.gz` | 18,493,449 |
| <a id="csv-trim-proof-tar-gz"></a>`csv-trim-proof.tar.gz` | 1,099,055 |
| <a id="date-views-proof-tar-gz"></a>`date-views-proof.tar.gz` | 13,201,871 |
| <a id="default-claim-kinds-proof-tar-gz"></a>`default-claim-kinds-proof.tar.gz` | 5,969 |
| <a id="dense-contracts-source-tar-gz"></a>`dense-contracts-source.tar.gz` | 8,032 |
| <a id="derived-returns-integration-tar-gz"></a>`derived-returns-integration.tar.gz` | 32,827 |
| <a id="derived-returns-proof-tar-gz"></a>`derived-returns-proof.tar.gz` | 27,894,495 |
| <a id="dimensions-source-tar-gz"></a>`dimensions-source.tar.gz` | 15,369,227 |
| <a id="dynamic-role-runtime-proof-tar-gz"></a>`dynamic-role-runtime-proof.tar.gz` | 24,780,398 |
| <a id="dynamic-role-source-proof-tar-gz"></a>`dynamic-role-source-proof.tar.gz` | 12,094,960 |
| <a id="envelope-assembly-source-tar-gz"></a>`envelope-assembly-source.tar.gz` | 7,176 |
| <a id="envelope-sources-source-tar-gz"></a>`envelope-sources-source.tar.gz` | 7,644,420 |
| <a id="event-selection-proof-tar-gz"></a>`event-selection-proof.tar.gz` | 3,463,809 |
| <a id="exact-scalars-source-tar-gz"></a>`exact-scalars-source.tar.gz` | 902,074 |
| <a id="expected-loan-reference-source-tar-gz"></a>`expected-loan-reference-source.tar.gz` | 14,454 |
| <a id="expression-arena-native-proof-tar-gz"></a>`expression-arena-native-proof.tar.gz` | 44,207,954 |
| <a id="expression-arena-replay-proof-tar-gz"></a>`expression-arena-replay-proof.tar.gz` | 2,100,813 |
| <a id="expression-binding-source-tar-gz"></a>`expression-binding-source.tar.gz` | 17,371 |
| <a id="filed-limits-proof-tar-gz"></a>`filed-limits-proof.tar.gz` | 348,503 |
| <a id="financial-places-proof-tar-gz"></a>`financial-places-proof.tar.gz` | 2,876,030 |
| <a id="forecast-category-order-proof-tar-gz"></a>`forecast-category-order-proof.tar.gz` | 14,464,493 |
| <a id="forecast-policy-proof-tar-gz"></a>`forecast-policy-proof.tar.gz` | 4,157,780 |
| <a id="forecast-program-groups-proof-tar-gz"></a>`forecast-program-groups-proof.tar.gz` | 817,155 |
| <a id="forecast-sampling-source-tar-gz"></a>`forecast-sampling-source.tar.gz` | 11,194 |
| <a id="formatter-borrowed-source-tar-gz"></a>`formatter-borrowed-source.tar.gz` | 6,207,126 |
| <a id="future-checks-proof-tar-gz"></a>`future-checks-proof.tar.gz` | 530,979 |
| <a id="goals-spending-audit-proof-tar-gz"></a>`goals-spending-audit-proof.tar.gz` | 23,812 |
| <a id="index-boundary-proof-tar-gz"></a>`index-boundary-proof.tar.gz` | 90,893 |
| <a id="input-arena-proof-tar-gz"></a>`input-arena-proof.tar.gz` | 536,251 |
| <a id="kind-totals-proof-tar-gz"></a>`kind-totals-proof.tar.gz` | 2,473,753 |
| <a id="known-purpose-role-proof-tar-gz"></a>`known-purpose-role-proof.tar.gz` | 32,783,500 |
| <a id="known-references-proof-tar-gz"></a>`known-references-proof.tar.gz` | 2,424,295 |
| <a id="lazy-forecast-proof-tar-gz"></a>`lazy-forecast-proof.tar.gz` | 6,800,734 |
| <a id="lexical-scopes-proof-tar-gz"></a>`lexical-scopes-proof.tar.gz` | 4,337,666 |
| <a id="loan-arena-source-tar-gz"></a>`loan-arena-source.tar.gz` | 1,128,133 |
| <a id="loan-terms-proof-tar-gz"></a>`loan-terms-proof.tar.gz` | 1,115,591 |
| <a id="local-facts-proof-tar-gz"></a>`local-facts-proof.tar.gz` | 26,920,149 |
| <a id="lots-index-proof-tar-gz"></a>`lots-index-proof.tar.gz` | 7,017,478 |
| <a id="lsp-local-bindings-proof-tar-gz"></a>`lsp-local-bindings-proof.tar.gz` | 2,004,173 |
| <a id="lsp-multiroot-source-tar-gz"></a>`lsp-multiroot-source.tar.gz` | 40,087 |
| <a id="lsp-services-source-tar-gz"></a>`lsp-services-source.tar.gz` | 12,921,835 |
| <a id="luna-lots-review-tar-gz"></a>`luna-lots-review.tar.gz` | 14,945 |
| <a id="measure-projection-proof-tar-gz"></a>`measure-projection-proof.tar.gz` | 11,957,300 |
| <a id="measure-reference-source-tar-gz"></a>`measure-reference-source.tar.gz` | 26,702 |
| <a id="member-projection-financial-proof-tar-gz"></a>`member-projection-financial-proof.tar.gz` | 48,511,103 |
| <a id="member-projection-proof-tar-gz"></a>`member-projection-proof.tar.gz` | 15,145,926 |
| <a id="missed-progress-source-tar-gz"></a>`missed-progress-source.tar.gz` | 4,894,838 |
| <a id="motion-inventory-source-tar-gz"></a>`motion-inventory-source.tar.gz` | 1,431,137 |
| <a id="native-checkpoint-97239fe-proof-tar-gz"></a>`native-checkpoint-97239fe-proof.tar.gz` | 4,968,563 |
| <a id="negative-arrow-proof-tar-gz"></a>`negative-arrow-proof.tar.gz` | 991,967 |
| <a id="nested-else-proof-tar-gz"></a>`nested-else-proof.tar.gz` | 93,054 |
| <a id="open-claims-proof-tar-gz"></a>`open-claims-proof.tar.gz` | 3,192,196 |
| <a id="overdue-claims-proof-tar-gz"></a>`overdue-claims-proof.tar.gz` | 30,676,007 |
| <a id="parameter-bindings-proof-tar-gz"></a>`parameter-bindings-proof.tar.gz` | 2,210,911 |
| <a id="parameter-lookup-proof-tar-gz"></a>`parameter-lookup-proof.tar.gz` | 395,620 |
| <a id="partial-motions-proof-tar-gz"></a>`partial-motions-proof.tar.gz` | 7,117,009 |
| <a id="partial-name-lookup-proof-tar-gz"></a>`partial-name-lookup-proof.tar.gz` | 1,045,991 |
| <a id="payment-eligibility-source-tar-gz"></a>`payment-eligibility-source.tar.gz` | 112,004 |
| <a id="payment-returns-source-tar-gz"></a>`payment-returns-source.tar.gz` | 595,394 |
| <a id="physical-totals-proof-tar-gz"></a>`physical-totals-proof.tar.gz` | 468,400 |
| <a id="pratt-lazy-entry-proof-tar-gz"></a>`pratt-lazy-entry-proof.tar.gz` | 1,338,367 |
| <a id="promise-templates-proof-tar-gz"></a>`promise-templates-proof.tar.gz` | 295,766 |
| <a id="property-atoms-proof-tar-gz"></a>`property-atoms-proof.tar.gz` | 2,725,401 |
| <a id="property-source-proof-tar-gz"></a>`property-source-proof.tar.gz` | 99,800 |
| <a id="property-storage-integration-tar-gz"></a>`property-storage-integration.tar.gz` | 20,345 |
| <a id="property-storage-proof-tar-gz"></a>`property-storage-proof.tar.gz` | 40,348,447 |
| <a id="ra-jit-developer-source-tar-gz"></a>`ra-jit-developer-source.tar.gz` | 164,485 |
| <a id="read-frame-layout-proof-tar-gz"></a>`read-frame-layout-proof.tar.gz` | 1,627,849 |
| <a id="read-frames-proof-tar-gz"></a>`read-frames-proof.tar.gz` | 1,284,078 |
| <a id="reference-feature-audit-proof-tar-gz"></a>`reference-feature-audit-proof.tar.gz` | 8,018,241 |
| <a id="rejected-read-binding-source-tar-gz"></a>`rejected-read-binding-source.tar.gz` | 27,576 |
| <a id="rename-membership-proof-tar-gz"></a>`rename-membership-proof.tar.gz` | 56,736 |
| <a id="rule-invocation-proof-tar-gz"></a>`rule-invocation-proof.tar.gz` | 266,826 |
| <a id="runtime-parity-audit-proof-tar-gz"></a>`runtime-parity-audit-proof.tar.gz` | 159,318 |
| <a id="runtime-source-leaves-proof-tar-gz"></a>`runtime-source-leaves-proof.tar.gz` | 27,467,686 |
| <a id="same-day-controls-proof-tar-gz"></a>`same-day-controls-proof.tar.gz` | 4,505 |
| <a id="semantic-contracts-proof-tar-gz"></a>`semantic-contracts-proof.tar.gz` | 49,558,803 |
| <a id="semantic-rename-proof-tar-gz"></a>`semantic-rename-proof.tar.gz` | 1,976,068 |
| <a id="settlement-state-sharing-proof-tar-gz"></a>`settlement-state-sharing-proof.tar.gz` | 20,394,041 |
| <a id="short-occurrence-hash-proof-tar-gz"></a>`short-occurrence-hash-proof.tar.gz` | 354,548 |
| <a id="source-bindings-proof-tar-gz"></a>`source-bindings-proof.tar.gz` | 1,931,302 |
| <a id="source-context-proof-tar-gz"></a>`source-context-proof.tar.gz` | 235,176 |
| <a id="source-handle-proof-tar-gz"></a>`source-handle-proof.tar.gz` | 2,557,622 |
| <a id="source-ranges-proof-tar-gz"></a>`source-ranges-proof.tar.gz` | 29,629,822 |
| <a id="source-semantics-proof-tar-gz"></a>`source-semantics-proof.tar.gz` | 13,371,817 |
| <a id="span-source-cache-source-tar-gz"></a>`span-source-cache-source.tar.gz` | 2,168,134 |
| <a id="sparse-inference-source-tar-gz"></a>`sparse-inference-source.tar.gz` | 6,397,214 |
| <a id="statement-patterns-proof-tar-gz"></a>`statement-patterns-proof.tar.gz` | 2,066,759 |
| <a id="stock-split-proof-tar-gz"></a>`stock-split-proof.tar.gz` | 45,716,237 |
| <a id="tagged-selector-proof-tar-gz"></a>`tagged-selector-proof.tar.gz` | 28,251,117 |
| <a id="temporal-budgets-proof-tar-gz"></a>`temporal-budgets-proof.tar.gz` | 11,982,828 |
| <a id="temporal-watches-proof-tar-gz"></a>`temporal-watches-proof.tar.gz` | 674,369 |
| <a id="threaded-wasm-proof-tar-gz"></a>`threaded-wasm-proof.tar.gz` | 26,280,929 |
| <a id="typed-history-source-tar-gz"></a>`typed-history-source.tar.gz` | 17,291 |
| <a id="typed-noun-results-proof-tar-gz"></a>`typed-noun-results-proof.tar.gz` | 19,961,450 |
| <a id="unknown-components-proof-tar-gz"></a>`unknown-components-proof.tar.gz` | 716,323 |
| <a id="watch-subscriptions-proof-tar-gz"></a>`watch-subscriptions-proof.tar.gz` | 3,000,156 |
| <a id="weighted-ownership-proof-tar-gz"></a>`weighted-ownership-proof.tar.gz` | 11,163,671 |
