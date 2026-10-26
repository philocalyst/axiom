# Adaptive cash storage spike

The isolated candidate removes parcel storage and generic relief work from positions that have only ordinary money. It preserves mixed-position behavior by promoting once into the existing parcel representation when identity, ties, tax basis or revaluation requires it. **This is a performance and allocation win, not a line-count win:** adaptive storage adds 227 production lines after the explicit report/split prerequisites; the complete proposal adds 269 versus the original pin.

Main was never written by this spike. Original source pin: `b5269f83f017e04968f98a61f5c392391caaa8f0`. The final baseline ledger SHA is `d12b5c3a4c87f46fc0ebf07afa89848c65de7ab057c1fe8da029fe3c6a8b666f`; final adaptive SHA is `8c57e2d1284a8c2f7947abc756c00c3f07366ec149ab1b1214b23f72d5e1c9e1`. Source archives, dependency hashes, every changed file hash, and exact patch replay are included. Both tagged optimized probe families assert their expected representation/layout before running.

The representation is `Contents::Cash(Option<Cash>)` or `Contents::Lots(Links)`. `None` means no surviving cash parcel; `Some(0)` preserves a historically present zero after debt and receipts net out. That distinction determines the cash parcel's insertion position on promotion, which can determine which existing parcel receives a rounded cent during revaluation. Once promoted, the existing linked ordering and relief algorithm remain authoritative.

`Cash` stores one numeric quantity and a `u8` basis scale. Its constructor checks that quantity and basis are numerically equal; its projection reconstructs the existing basis representation. This small compatibility field is deliberate: a transfer can leave quantity `20.00` with basis `20`, and a later full spend must retain Posting.basis `20`. It carries no provenance or lot identity. Struct alignment makes Position 48 B, versus 44 B for the rejected quantity-only adaptive prototype and 32 B originally. An explicit canonical money-output contract could remove this presentation metadata later, but this patch preserves existing financial strings.

`ReliefPlan::slices(position)` supplies financial source slices for arrival, chaining scalar cash with real parcel takes. `consume(position, &plan)` handles storage and undo. Deferred and zero-basis arrivals therefore retain the source basis even when the incoming valuation differs. Ordinary cash relief creates no candidate, share allocator or Take. The existing arrival and law machinery remains shared. Parcel capacity is deferred, then reserved once using the original event-count hint when the first tracked parcel is inserted; tracked books do not pay geometric growth for ten columns.

The canonical Lots report also collects a temporary vector of tracked Lot views before sorting (68 B per capacity slot). This is an explicit report-prerequisite cost, outside the fold allocation figures; adaptive storage itself adds no query sorting or query allocation beyond that frozen baseline.

The three exported patches are:

1. `01-cash-lots-boundary.patch`: plain cash belongs in balances; Lots exposes tracked parcels. The actual reference omits plain cash from Lots. Remaining rows have explicit semantic order: account/unit text, acquired date, provenance, tie identity, held date, wash mark, quantity and basis. This report correction is frozen before storage comparison.
2. `02-cash-split-face.patch`: base-currency plain cash retains face basis through a split. Includes a public regression contrasting base cash with foreign-currency historical cost. This correction is independently useful even if adaptive storage is rejected.
3. `03-adaptive-storage.patch`: the representation, deferred allocation, financial slices, consumption, and focused regression changes. Apply after the first two.

The pinned reference executable SHA is `553f353fbf647fa5211886f47f3fcbceed5059cad991121f273a04a9f7aeaf45`. All four valid reference fixtures completed check/balance/lots/gains/register with status 0; initial syntax/declaration failures are retained separately. In the cash split case the reference keeps checking 125 USD and savings 50 USD as plain money. Original rewrite cash instead retained checking quantity 125/basis 62.5 and manufactured savings quantity 50/basis 25. After a receipt of 100 and transfer of 60 it retained checking 240/basis 160 and savings 60/basis 40. Foreign EUR at a 1:1 quote legitimately keeps quantity 125/basis 62.5, savings 50/basis 25 and gain 12.5. The correction preserves that foreign behavior. The pre-existing reference/rewrite difference in whether register displays split history is outside this storage change.

**Exact proof:** 77 books produce **1,232 complete query tables**, 77 diagnostic sets and every non-storage Run field equal byte-for-byte against the corrected baseline. Full tracked inventories, including held-since dates, wash flags, basis and provenance, also match. `raw-table-byte-verification.json` independently verifies every complete serialized table set byte-for-byte. Only the documented Position storage fields and raw Parcels arrays/free links are excluded from Run comparison. Financial rows are never normalized, reordered or merged by the equivalence checker. The separate tracked-inventory projection sorts internal records to compare permitted storage-index changes. The corpus contains 17 original audit projects, 48 earlier envelope/control/reference books, and 12 added adversarial books.

`388` workspace/all-target tests, strict workspace/all-target Clippy and fmt pass. The five new functional tests cover all ten columns staying unallocated for ordinary transfers, historical-zero cent placement, repeated continuation promotion/rollback, epoch selectors under all five policies, and exact full-spend basis strings; the independent split test is additional. Four prior tests that summed raw cash parcels now assert signed cash plus tracked-parcel quantity/basis conservation. The failed-promotion compound fixture proves that a later overflow restores scalar cash and removes the earlier newly promoted destination. Existing asset, carry, return, debt, opening, envelope priority, mixed-unit and history tests remain in the suite.

| Optimized ordinary 10,000-transfer fold | Baseline | Adaptive |
|---|---:|---:|
| Allocations | 19 | 8 |
| Reallocations | 0 | 0 |
| Allocated bytes | 3,415,637 | 2,685,612 |
| Physical live parcels | 2 | 0 |
| Postings | 10,000 | 10,000 |
| Position size | 32 B | 48 B |
| Run size | 960 B | 968 B |
| Event size | 256 B | 256 B |

Allocated bytes fall by 730,025 (21.4%). On the 17 original books allocation counts are unchanged on 15, decrease 96→84 for agency, and decrease 91→90 for explore family. Household allocated bytes fall 87,473→82,865; agency 161,734→137,722. Fully promoted books generally add 64–512 allocated bytes from larger Positions; explore family adds 496 despite one fewer allocation. These are complete-fold allocation counts and bytes, not a peak-memory guarantee. See every raw record in `whole-book-allocations-raw.json`.

Uninstrumented release folds were pinned to CPU 0, using six alternating baseline/adaptive pairs, seven samples per invocation, with the same warmed immutable Book. The raw samples embed source SHA and layout. Iterations are 30 for ordinary and 100 for each real book. All builds had finished before sampling.

| Book | Baseline ms | Adaptive ms | Observed change |
|---|---:|---:|---:|
| ordinary | 13.962 | 11.732 | -15.97% |
| examples/04-freelancer | 1.752 | 1.787 | +2.01% |
| examples/05-family | 4.264 | 3.929 | -7.86% |
| examples/08-expat | 2.381 | 2.334 | -1.97% |
| examples/10-budgeter | 1.499 | 1.417 | -5.51% |

Ordinary improves in each paired median (8.4%–25.5%). Whole-book results varied between prototype rounds, so these measurements are observations from this machine, not speed guarantees. The prior quantity-only model and its timing records are retained under `quantity-only-adaptive/`; they are superseded by the final compatible model.

The rejected universal virtual-cash candidate is preserved with its real financial failures: two family books assign different per-provenance cents after cash is promoted at the wrong list position. Its 38-case comparison is `comparison.json` and source is `rejected-virtual-source.tar.gz`. Initial adaptive scale failures, the large deferred-arrival failure, weak first zero fixtures, and corrected counterexamples remain archived. One whole-book allocation capture accidentally linked the adaptive library for both versions through a shared Cargo target; it is explicitly marked invalid in `INVALID-SHARED-TARGET.txt`. Final measurements use separate targets and assert source/layout.

Large raw captures are losslessly gzip-compressed. `lossless-capture-compression.json` records compressed and decompressed hashes; decompress with Python gzip or `gzip -dc`. Complete financial row differences from original source to the explicit prerequisites remain in `adaptive-comparison.json` and the raw captures. Exact storage comparisons must not be confused with equivalence to uncorrected original output, or with a claim that the rewrite implements every reference feature.

For current-workspace reproduction, source `/workspace/toolchains/activate`, use the frozen workspaces `/workspace/axiom-sol-fungible-base` and `/workspace/axiom-sol-fungible-adaptive`, and keep distinct targets `/workspace/axiom-sol-fungible-target` and `/workspace/axiom-sol-fungible-adaptive-target`. `build-final.py base` and `build-final.py adaptive` build source-tagged release probes with locked offline dependencies, incremental disabled and two jobs. Dev/test debug info is disabled. `compare-final.py` regenerates exact evidence; `allocations.py` captures complete-fold allocations; `timing.py` repeats the paired uninstrumented samples. Source tarballs omit targets and caches. `patch-replay-verification.json` confirms that applying all three patches to the original files reproduces every final changed file exactly.

## Main prerequisites

Main first applies the two independently reviewable report/split corrections. The focused public regression passes: base cash preserves face basis while foreign currency retains historical basis and its 12.5 gain. Adaptive storage is integrated in the following checkpoint. The [compact portable proof](../evidence.md#adaptive-cash-source-tar-gz), SHA-256 `28d52dd5dd9f6fd7bef6bec3e69bfbac0317ff45b62a66a85458e193d64da2b4`, preserves five clean source snapshots, the 77 inputs, original compressed evidence and relative reproduction scripts. Fresh extraction passed six focused Cargo tests and the complete 77-case/1,232-table comparison. The original three inflated archives remain outside main; nested proof archives and generated web assets are excluded from this bundle.

## Main adaptive integration

The third patch applies cleanly after the report/split checkpoint while preserving main's sparse program, source bindings and builtin dispatch. Main passes 434 workspace tests, 341 serial kernel tests, strict Clippy and formatting. Financial source slices remain shared by arrival and consumption; pure cash skips candidates/shares/parcel creation. The isolated allocation/timing figures above retain their frozen source attribution. The ordinary main release allocation probe and combined WASM/browser rebuild follow the sampled-program integration.
