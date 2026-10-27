# Sealed frontier extrema spike

**Ready for root integration:** exact patch `candidate.patch`, SHA256 `08e48713093f575c0bc45b39c4162a0ab15898d1340e8c9d8ef53e0e472499f1`. Main was never edited. Root-owned tests/fixtures are separate. The earlier REPORT.md is the historical, uncompiled +214-line checkpoint; this document and `final-source-pins.sha256` describe the final +201-line implementation and completed evidence.

The change replaces repeated full-history extrema folds with a context-free current-frontier winner where runtime types prove that safe. It borrows the existing canonical sample by row ID. Historical, incompatible, errored and unsupported reads retain the original scan and Environment behavior. It does not add an amount ledger, per-sample index, arbitrary-environment memo, Value VM or public financial API.

## Final implementation and source cost

| Shipping source | Added | Removed | Net |
| --- | ---: | ---: | ---: |
| expr.rs | 31 | 5 | +26 |
| watch.rs | 195 | 23 | +172 |
| ledger.rs | 3 | 0 | +3 |
| Total | 229 | 28 | **+201** |

Counts include comments/blanks and exclude cfg(test) additions. Rustfmt passed on isolated copies. This is an increase in source, not progress toward a half-size claim. The rejected per-row journal design remains separately sealed in `/workspace/axiom-temporal-order-audit/`; it was never integrated.

The existing Query Site fixes function/window. A sparse metadata Vec contains each configured Peak/Low column and each created Peak/Low **part slot**: this complete count is C_ext. Each entry stores one current Fold and one branch Fold, each Empty/Winner(row ID)/Scan. Canonical Sample, Ends, capture accessors, linked values and Days traversal retain their old representation. There is no per-sample metadata growth; however, a book creating one extrema part slot per sample can still pay 48 bytes of metadata per part slot. No lazy-index machinery was added to hide that cost.

`Value::stable_order` accepts only the proved homogeneous Scalar, same-unit Number, same-observed-unit Any, matching Per/Rate keys, Date, Duration and Zero-only domains. It shares existing numeric/calendar payload ordering after the original coercion/dimension/FX checks. General minimum still takes Environment. Exact rationale, successful mixed-type non-associativity examples and representation counterexamples are in the temporal-order audit REPORT.md and FRONTIER.md.

New samples prepend to the historical fold: Peak retains the newest historical tie, Low the oldest. Current is still taken separately and last by the original minimum. A new month/year seeds from the immediate carried sample, rather than the old bucket aggregate; DayRange::month/year supplies the canonical inclusive bounds, including December9999. Even a Scan prefix can recover at a new bucket when that immediate carry lies before from: the original loop then cannot reach older poison. This recovery was independently reviewed and directly tested with older future/error poison. Ever never resets this way.

Queries whose latest sample is after until use the original scan. A latest sample strictly before from is the single carried observation, even when older dates are unsorted. Otherwise a certified frontier summary supplies the historical winner. Unsupported values, errors and key mixtures keep Scan; nested rollback can conservatively leave affected columns on the old scan for the rest of that bucket/path. There is no lazy prefix-rebuild promise during a path.

State::seal and compatible ExecutionState::branch_boundary call the same state boundary routine. It may rebuild an invalid summary once at that boundary, then saves the actual branch frontier. Repeated rewind to that frontier restores saved summaries without scanning the prefix. Rewinding below it clears the saved frontier Option before numeric row IDs can be reused. Shared Journal prefixes remain immutable and financial rollback/Mark ownership stays canonical.

## Semantic gates

All builds were private direct rustc/clippy-driver invocations using exact existing dependencies, one compiler at a time; no Cargo/shared-cache write or production edit. Commands, non-secret build environment, source pins, status, stdout/stderr, artifact size/hash and retirement records are under `evidence/`.

- **214 native kernel tests pass**, including actual prepared open/closed continuation controls and new raw sign/scale/precision/current-tie, saved-frontier, rollback-below/reappend, and bucket-recovery tests.
- **Strict production and test Clippy pass.** One initial test-only single_match lint was corrected to if let; no failed functional check was suppressed.
- **100 affected integration tests across 12 targets pass:** actual root `temporal_watches` (15, including root's independently calculated six-extrema fixture), subscriptions, temporal API, semantic contracts, dimensions, semantics, context values, lexical/source/claim contexts, temporal budgets and dimension allocations.
- **4,896 direct comparisons** across Peak/Low × month/year/ever × eight date/anchor frames × callback success/failure × current Results match the retained scan, including callback sequences. Case data covers Scalar fractions, Per/Rate precision ties, incompatible Per keys/Rate periods, Money, Any/FX, Empty, Zero/scalar mixtures, UnknownAmount, source errors, Bool, Date, Duration/Age, current-last, out-of-order dates and isolated part slots. Separate tests compare serialized decimal bytes for signed-zero/scale/precision ties.
- **24 complete raw Run pairs, 408 complete typed tables and 24 complete four-path forecasts match exactly** between immutable current-routing baseline11b5 and candidate. Every driver process also checks cold versus first-consumer prepared forecast equality. Corpus: three root-fixture dates, 18 temporal fixtures, and no-watch/Days/captured-local controls. Raw outputs are retained, not replaced by selected tally comparisons.

The 24-case forecast comparison is not misrepresented as 4 financial Continuation trials: forecast paths are later analytic sampling. The following focused probe exercises the actual repeated financial API instead.

## Actual repeated Continuation proof

Identical test-only hooks count the common linked `State::values` visits in baseline/candidate; candidate additionally counts rows visited by rebuild. A common ledger boundary hook confirms the compatible closed-resume path actually hit. These hooks exist only in private instrumented copies under cfg(frontier_trial_probe), never in candidate.patch.

For each prefix128/512/2048, the probe constructs a real cold sealed Continuation and an actual completed-cache compatible closed Continuation. An annual captured-local law also exercises closing state. After one warm trial, it repeats **the same Continuation** 16 times with different genuine incoming events. Exact independent math is asserted for old-year triangular tallies and next-year N+quantity; canonical provenance checks run throughout; raw Run and canonical financial hashes match baseline/candidate for all six cases and all **96 trials per variant**. Cold/closed canonical results also match each other.

| Prefix receipts | Baseline linked visits over 16 trials, cold and closed each | Candidate linked visits | Candidate rebuilt rows |
| ---: | ---: | ---: | ---: |
| 128 | 2,080 | 0 | 0 |
| 512 | 8,224 | 0 | 0 |
| 2,048 | 32,800 | 0 | 0 |

The counter tuple is `(linked samples visited, candidate rebuild rows, compatible branch hits)`. Construction/rebase counters are separate from repeated trials; the closed branch marker is exactly1 during rebase and0 during trials. The parser finds the marker anywhere on a Rust test output line, retaining the first cold128 case. `compare-trials.py` independently verifies all six cases/96 raw and canonical hash lists. These are measured operation counts, not elapsed-time claims. Baseline/candidate test ELFs were hashed and retired after success.

## Measured native memory and allocations

Compiler-measured native64 layouts:

| Type | Baseline B | Candidate B |
| --- | ---: | ---: |
| Sample / Ends / Query / Value / Mark | 56 /16 /40 /32 /24 | unchanged |
| State | 96 | 136 |
| History and Option<History> | 112 | 152 |
| ExecutionMemory | 936 | 976 |
| ExecutionState | 2,104 | 2,144 |
| Fold execution wrapper | 2,144 | 2,184 |
| Continuation | 2,448 | 2,488 |
| Run / Snapshot / Checkpoint | 1,168 /1,200 /224 | unchanged |

The new winner Fold is16 bytes and metadata Extrema entry48 bytes. The extra State header is40 bytes. **Watch-free execution wrappers also grow40 bytes**, because Memory contains inline Option<History>; absent watches do not remove that fixed layout cost. No WASM layout measurement or zero-watch-memory claim is made.

In paired instrumented baseline/candidate probes at 1,000/2,000/4,000 samples, capture and Days component allocation statistics match in every stage. Record growth, sample sealing, 10,000 warmed record/rollback cycles and 1,000 warmed new-part/rollback cycles also match for extrema. Warmed and new-part repeated regions have zero allocation/reallocation calls in both versions. Canonical rows remain56 bytes and there is no added per-row allocation stream.

One extrema column adds one initialization allocation (192 bytes of Vec capacity in the component probe) and one clone allocation (48 bytes), independent of sample count. Actual History initialization at C_ext1/4 adds one allocation and224 bytes; at8 it adds448 bytes and one additional reallocation while growing the metadata Vec. Days initialization allocation counts match, but transient template tuples add32 bytes at1/4 queries and64 at8. Those bytes are not concealed as unchanged allocation volume.

Whole-fold examples from the exact preservation driver:

| Control | Allocation calls old→new | Bytes allocated old→new | Reallocation calls old→new |
| --- | --- | --- | --- |
| No watches,64 receipts | 8→8 | 24,648→24,648 | 0→0 |
| Days,64 receipts | 18→18 | 35,912→35,944 | 4→4 |
| Captured local +Peak,64 receipts | 24→25 | 50,368→50,592 | 10→10 |
| Root six-extrema fixture,2026-12-31 | 18→19 | 19,268→19,716 | 9→10 |
| Asset parts fixture | 39→40 | 12,018→12,434 | 3→4 |

The asset-parts case adds a192-byte metadata reallocation as created part slots expand C_ext. The root six-extrema delta remains448 bytes at each of three observed dates. These are bounded allocator observations, not RSS/peak-memory results or a blanket zero-allocation claim. Raw measurements and complete paired statistics are in `evidence/measurements.json` and preservation-comparison.json.

## Matched optimized timing

Baseline kernel is protected immutable e440; candidate kernel uses the identical opt3/cgu1/embed-bitcode=yes/parallel/18-dependency recipe. Both drivers use the same source and identical ThinLTO flags. These are private native kernel drivers, **not a rebuilt shipping CLI or WASM speed claim**.

CPU0, Rayon1; one warmup per variant/case followed by six alternating baseline/candidate pairs. All nine cases and **126 total runs** complete with exact independent tally math, complete Run hash, posting/effect identity equality. Whole-driver time includes process startup, source read, compilation, fold, complete Run formatting/hash and output. Fold time is measured around evaluate only. Raw per-run JSON, commands, stdout/stderr, sources and hashes are retained in timing-evidence/; no samples were removed.

Actual source: an account `on in` law counts `value(peak(self.balance, ever), USD)` for N same-day one-dollar receipts. Expected total is N(N+1)/2. No-watch and `days(true, ever)` controls use the same receipts.

| Peak receipts | Baseline fold s | Candidate fold s | Fold ratio | Baseline whole s | Candidate whole s | Whole ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | .054634 | .007347 | 7.44× | .064775 | .016978 | 3.82× |
| 4,000 | .735399 | .027441 | 26.80× | .765627 | .057004 | 13.43× |
| 16,000 | 11.389207 | .105840 | 107.61× | 11.500170 | .212043 | 54.24× |

These are finite homogeneous-frontier results on a shared host. They do not establish a universal100× improvement, overall-project speedup, or source reduction. The source work bound changes from increasing historical-prefix scans to constant summary work per change/query for one qualifying column; sparse slot lookup adds O(log C_ext). Historical/mixed/error reads can retain the old asymptotic cost.

Ordinary controls, medians in seconds:

| Control/N | Baseline fold | Candidate fold | Baseline whole | Candidate whole |
| --- | ---: | ---: | ---: | ---: |
| No-watch1k | .001452 | .001303 | .010340 | .008648 |
| No-watch4k | .004447 | .004741 | .024674 | .024982 |
| No-watch16k | .017232 | .018318 | .085546 | .085804 |
| Days1k | .005841 | .005543 | .015082 | .015704 |
| Days4k | .022021 | .022156 | .052820 | .052156 |
| Days16k | .089745 | .087219 | .200731 | .199064 |

**The no-watch fold median is about6.3% slower at16k (and6.6% slower at4k).** Whole-driver medians are about0.3% and1.2% slower respectively. We have not attributed that difference or claimed all ordinary paths are performance-neutral. At16k the no-watch fold ranges overlap: baseline16.467–18.365ms, candidate17.102–19.129ms; coefficient of variation4.73%/4.17%. Days16k fold ranges83.512–92.854ms versus80.931–101.406ms, CV3.58%/7.36%; whole medians200.731/199.064ms, CV4.02%/14.67% (candidate maximum280.383ms). Small1k controls are noisy; the no-watch baseline whole CV is28.63%. Full ranges/CVs for all cases are in timing-evidence/variance.json. Peak16k fold CV is1.85%/5.18%, whole CV1.86%/3.32%.

## Exact identities and integration boundary

- Final patch: `08e48713093f575c0bc45b39c4162a0ab15898d1340e8c9d8ef53e0e472499f1`.
- expr.rs: `1f2f70846bef53fd602fa524000fb3461a4ccdafe929b78b65dbaab51803d168`.
- watch.rs: `8e7241ff3911ff1e0e913cc4b85d5efde0f75d27dc1bcf7d0e8656558af87ea8`.
- ledger.rs: `b6d40555c84290b31c2a2ff0e0cf74c80864ce4386bf1e7544d0992add009f0a`.
- Optimized baseline kernel: `e440f53495fba9cd5f077e3d448802d9d99967a937cf07ba6e87f344d1311add`, untouched.
- Optimized candidate kernel: `a8f5d0249d347d7490133273ee59e1dae7e478e2ae290eadd4051afb4f9b8fd5`,42,628,620 bytes.
- Baseline driver: `6c3cc1989d7818d52820dd07a973356823740f415386a7d041231d23d04df890`,6,957,600 bytes.
- Candidate driver: `1709b88c9bdc586770fc7f7ccbe4bb7a099464afd3b95e86f111c395ac08438f`,6,964,760 bytes.
- Shared driver source: `5eda63839744f777e86236df12a11ac9bc0bc77fee9341c2e8163136908f5390`.

The private debug rlib was verified-gzipped before retiring its uncompressed copy: original62,441,740 bytes SHAcded823cc43abcb89fd9558fca0bbb8fd0d666b5c36b9c370fa650ae71b6e224, original mode0600; archive9,481,185 bytes SHA4c01894608653746825bfc0199149126f382c78af43a9b1f54cb83cf6a1b211f. Streaming decompression reproduced original hash and size. `evidence/debug-archive.json` records that proof. All old baseline artifacts were protected. Unique optimized candidate/driver bytes and hashes remain available; any subsequent space-saving archive must likewise verify exact decompression.

Root should apply only the exact final patch above, then run its full native/serial/browser/WASM matrix once. Those post-integration gates have not run in this spike. Root's pre-change browser fixture/harness baseline is separate evidence, not a candidate cross-host pass. No further experiments or main changes were made after timing.
