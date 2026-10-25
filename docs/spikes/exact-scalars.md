# Exact scalars with one quantizer

Dimensionless expressions use the existing `num-rational::Ratio<i64>` through a private-field `Scalar` wrapper. Checked construction widens, reduces and narrows; callers cannot inject an invalid denominator. `FromStr`, `Display`, a const integer constructor and immutable term accessors form the embedding API. Arithmetic delegates to the dependency's checked operations, with checked i128 reduction for reducible intermediate overflow. It adds no evaluator or environment hook.

Amounts retain Decimal's independent 96-bit capacity. Amount/scalar arithmetic and proportional allocation share `allocation::cut`, including signed nearest-even rounding. Coefficient normalization preserves fractional input until multiplication: `.005 USD * 2` becomes `.01 USD` at precision 2. Common fitting inputs use native arithmetic; the exact cold fallback remains for wider coefficients. Same-unit amount division yields a bounded exact scalar.

The final quotient/remainder formulation performs two native divisions instead of four. For positive divisor `d`, truncating `q = n / d` makes `q*d` lie between `n` and zero, including `MIN / 1`; `n-q*d` is therefore representable. Luna checked actual optimized assembly and independent MIN/96-bit boundary tests. Repeated timing samples overlap, so this proves an instruction reduction rather than a repeatable speedup.

## Financial and API boundaries

Scalar numerator and positive denominator must fit signed 64-bit integers after reduction. Amount capacity is independent. Each amount operation quantizes once at its commodity precision; grouping scalar operations first can therefore change a cent, as in the actual reference. `docs/NUMBERS.md` specifies the public contract and deliberate constructor migration.

The reference rejects the unchanged huge-rate fixture's scalar literal at source. The rewrite now does too, retaining the last valid rate and unaffected loan rows. A separate bounded-rate fixture still exercises genuine financial repricing overflow and arena rollback. Original fixture bytes were preserved. Canonical `0 / i64::MIN` deliberately returns zero; reference rejects that intermediate reciprocal. Long written decimal coefficients may also reduce successfully where reference's lexical i64 parser rejects them. These are disclosed choices, not universal reference equality.

Loan recurrence rates, flow shares, progressive declaration fields and posted `Quantity` remain Decimal. Full reference Per/Rate/Any dimension algebra is a separate unfinished change. This patch supplies exact scalar values and explicit unit precision, not arbitrary dimensional products.

## Evidence

- Two independent BigRational property oracles cover scalar operations and signed 96-bit amount scaling/division across precisions, plus fixed ties, cancellation, zero, percentages, MIN and subquantum cases. Test-only arbitrary precision does not enter ordinary scalar evaluation.
- Actual reference effects establish grouped versus left-associated dollar thirds, even/negative ties, division and JPY quantization. Both source fixtures pass the actual reference.
- The frozen candidate matches validated v2 on all 49 complete book objects. Against the pre-scalar baseline, 44 match exactly, three differ only in Decimal trailing zeros and two are intentional fixture changes. The full source and raw output hashes remain in the original evidence package.
- Main integration passes **313 workspace tests, 267 serial kernel tests**, strict Clippy and formatting. The single three-way merge retained canonical account binding, kind/local priority and typed entity-role literals while classifying resolved commodity names as units.
- Main's real native/WASM proof matches **94 source/date cases, 470 complete tables, 94 forecasts and 94 diagnostic objects**. The separate 101-table standard suite and 22 addressed-family tables pass too. `exact-scalars-cross-host.json` records the merged proof and raw output hashes; object equality does not imply identical JSON key ordering.

`Scalar` is 16 bytes and `Value` remains 24 bytes. Value alignment changes from 4 to 8; a local entry grows 28 to 32 bytes and a temporal layer 60 to 64. Actual expression nodes, programs, property references, rule frames and context retain their measured sizes. Whole-book fold allocation counts remain unchanged in the paired experiment; some retained local/temporal storage grows. No blanket memory or speed reduction is claimed.

Ordinary, subquantum and full-capacity scaling probes all measured zero allocations. Frozen v2's `.005 * 2` used BigInt code but also measured zero heap allocations; the native normalization reduces its measured time, not its allocation count. Paired whole-book timings are noisy and support no repeatable general speedup. The focused production change adds 338 lines before main's merge adjustments.

`exact-scalars-source.tar.gz` contains the complete frozen baseline, patches, portable variant builders/probes, original fixtures, smaller raw measurements and assembly evidence. Its manifest explicitly lists the large raw full-book/native/WASM files omitted from this compact copy. The original complete package remains `/tmp/axiom-sol-scalar-review.tar.gz`, SHA-256 `8dc2e9032722b33b44fa58f2e5791c6ac13b2263cbd2ca1efe034cd914093687`; the portable probes regenerate those outputs. Failed ENOSPC attempts are preserved and excluded from passing check counts.
