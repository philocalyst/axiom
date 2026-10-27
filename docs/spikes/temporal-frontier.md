# Extrema borrow their winning history rows

Repeated `peak(self.balance, ever)` reads previously scanned each growing
history prefix. The temporal tape now keeps its winning row for the current
period, plus a saved winner at the continuation boundary. The original tape
remains authoritative; samples, captured locals and Days retain their existing
representation.

An extrema call has one fixed function and window. Its summary is empty, a
canonical row ID, or an instruction to scan. It can summarize only homogeneous
values whose existing comparison selects an unchanged operand without an
environment callback. Currency conversion, unknown amounts, incompatible
types, source errors and context-dependent calendar comparisons retain the
original scan. General expression minimum keeps its existing API and policy.

The winner retains its original value and row identity, including decimal
representation and precision.
Peak keeps the newest historical tie; Low keeps the oldest. The separately
evaluated current result is still combined last. A new month or year starts
with the immediately preceding sample as its carry, rather than the previous
period's winner. This also allows recovery when older unorderable samples
become irrelevant. Period bounds reuse the existing Jiff-backed `DayRange`.

Sealing and compatible completed-state reuse save the same derived summary.
Trial rollback restores that snapshot without scanning the prefix. A nested
rollback invalidates affected summaries; historical queries and unsupported
prefixes use the old loop. Rewinding below the saved boundary invalidates it
before row numbers can be reused. There is no new financial undo journal or
allocation per checkpoint.

The rejected general range index needed 24 extra bytes per extrema sample and
additional journal sealing allocations. This implementation adds 48 bytes per
extrema slot, including created asset-part slots, and 40 bytes to execution
headers, including watch-free instances. The measured 56-byte sample, query,
public Run and Snapshot layouts remain unchanged. Metadata adds an allocation
at initialization and cloning; its capacity can grow with slots. Recording,
sealing and warmed trial/part rollback in the one-slot controls have the same
allocation metrics across 1,000, 2,000 and 4,000 samples. Days initialization retains allocation counts
but requests slightly more temporary template storage. None of these results
establish whole-program zero allocation.

Private validation passes 214 kernel tests, 12 affected integration targets,
strict production/test Clippy and 4,896 direct scan/FX comparisons. Complete
results match for 24 raw Runs, 408 typed tables and 24 cold/prepared forecasts.
An actual continuation probe preserves all 96 trial results: over 16 trials
with a 2,048-row prefix, linked sample visits fall from 32,800 to zero for both
cold and compatible closed reuse. Counters are test-only and do not measure
elapsed time.

Matched optimized core drivers use the same compiler, dependencies, ThinLTO,
one CPU and one Rayon thread. One warmup and six alternating pairs across nine
profiles give 126 processes with exact complete result hashes and tallies.

| Receipts with one Peak/Ever read | Previous fold, s | Current fold, s | Whole-driver gain |
| ---: | ---: | ---: | ---: |
| 1,000 | 0.054634 | 0.007347 | 3.82× |
| 4,000 | 0.735399 | 0.027441 | 13.43× |
| 16,000 | 11.389207 | 0.105840 | 54.24× |

At 16,000 receipts the fold improves 107.61×. The complete driver includes
parsing and formatting/hashing the full Run; it is not the shipping CLI.
Ordinary whole-driver time is approximately unchanged, while its fold median
is about 6.3% slower. Days controls are recorded separately. These are finite
profiles, with raw repetitions needed to assess variation.

The actual Cargo-built CLI was then measured independently against the
previous routing release: same nine sources, CPU pinning, one Rayon thread,
one warmup and six alternating pairs. All 126 processes preserve complete Tax
JSON bytes, including source revision, and independently checked tallies.

| Peak receipts | Previous CLI, s | Current CLI, s | Speedup |
| ---: | ---: | ---: | ---: |
| 1,000 | 0.058965 | 0.013916 | 4.24× |
| 4,000 | 0.749190 | 0.043017 | 17.42× |
| 16,000 | 11.278491 | 0.153690 | 73.38× |

Larger ordinary and Days CLI controls stay near baseline. The 1,000-receipt
ordinary median rises from 8.63 to 9.31 milliseconds, with overlapping noisy
samples. Raw ranges and coefficients of variation remain part of the evidence.
This is a bounded workload improvement, rather than a general CLI speedup.

The change adds 201 readable shipping lines. It removes quadratic work for
qualifying frontier reads, without claiming arbitrary historical range-query
acceleration or progress toward the half-size source target. The composed
workspace and cross-host release validation is tracked in
[VALIDATION](../VALIDATION.md).
