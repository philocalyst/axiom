# Numbers and amounts

Dimensionless expression numbers are exact, reduced rational numbers with a signed 64-bit numerator and a positive signed 64-bit denominator. Zero is always `0/1`. Fractions, percentages, locals, properties, parameter cells and numeric builtins use this representation. For example, `1/3 + 1/3 + 1/3 == 1` and `min(1/3, 2/3) * 3 == 1` are true.

Amounts keep their existing 96-bit Decimal capacity and commodity identity. Multiplying or dividing an amount by a number quantizes the result **once per operation** at that commodity's precision, rounding ties to even. The number is never approximated as a Decimal first:

```text
1 USD * (1/3) * 3      // 0.99 USD
1 USD * ((1/3) * 3)    // 1 USD
0.01 USD * 1/2        // 0 USD
0.03 USD * 1/2        // 0.02 USD
3 JPY * 1/2           // 2 JPY, at precision 0
```

Dividing two amounts of the same commodity produces an exact bounded number. Adding or comparing amounts still requires matching commodities; the existing numeric-zero compatibility is retained. Counts and other financial consumers explicitly convert numbers at their target commodity boundary. Date and parameter-year components must be exact integers. Loan rates explicitly convert to the existing Decimal amortization representation; that financial recurrence has not been replaced.

Scalar bounds are checked after reduction. `9223372036854775807 / 2 + 9223372036854775807 / 2` therefore succeeds, while a scalar whose reduced numerator or denominator exceeds the bound produces a capacity error. A large Decimal amount remains valid even when that same literal would exceed scalar capacity. In particular, a 96-bit Decimal scalar or an irreducible denominator such as `10^20` is no longer silently rounded into the scalar domain.

The reference engine uses the same bounded rational domain, but its written decimal parser additionally bounds the lexical mantissa to i64. The rewrite retains its wider Decimal literal reader and checks the reduced scalar result, so a long written numerator that reduces to a bounded scalar can still be accepted. Neither implementation promises arbitrary precision numbers. At one reference intermediate-limit edge, the rewrite deliberately returns canonical zero for `0 / (-9223372036854775807 - 1)`; the reference rejects it because it first tries to construct a reciprocal whose denominator cannot fit. Negating or taking the absolute value of the minimum i64 scalar still fails when the final positive result cannot fit.

Amount scaling and proportional allocation share one checked quantization primitive. It does not round the input before multiplication: `0.005 * 2` at precision 2 yields `0.01`.

The ordinary evaluator uses the existing num-rational checked operations without allocating. A checked i128 reduction handles intermediate overflow before narrowing back to i64. Scaling and allocation retain native i64/i128 fast paths; full-capacity intermediates use the shared bounded I512 primitive with no heap allocation in the audited controls. Posted quantities, balances, histories and public Quantity storage remain Decimal. [The width and rounding proof](spikes/bounded-decimal.md) states the supported pipeline; genuinely unbounded inference still uses BigInt/BigRational.

## Embedding

Environment receives original spelling and the parser-selected namespace in one borrowed `Callee`; see [the embedding migration](spikes/callee-dispatch.md).

Scalar is a transparent private-field wrapper around the existing rational implementation. `Scalar::new(numerator, denominator)` widens, normalizes and reduces signed i64 terms before checking the final bounds; zero denominators cannot enter a value. `FromStr` parses exact values and `Display` delegates to rational formatting. `from_integer` is const; read accessors expose only immutable terms.

Unit name resolution returns `Value::unit_value(symbol, precision)` so amount literals have explicit commodity precision. Amount values use `Value::amount(quantity, precision)`; callers must supply the commodity's declared precision (0 through 28). `Value::scalar(i64)`, `Value::parse_scalar(text)` and checked `Value::scalar_decimal(decimal)` construct dimensionless values. `Value::Number` carries precision, so direct enum-pattern users must update their patterns deliberately.

`Value::money()` reads an amount; `Value::integer()` requires an exact integral scalar. `Value::quantity(fallback_unit, precision)` is an explicit financial boundary for a bare numeric result. Min/max, abs, floor/ceil, comparisons and `up to` retain scalar values rather than converting them through Money. Money.scale is not used as a substitute for commodity precision.

The closed [dimension algebra](DIMENSIONS.md) carries exact prices (`Per`), period rates and dynamic amounts (`Any`) in the same interpreter. `Value::per`, `rate`, `dynamic`, `in_dimension` and `dimension` expose their checked boundary. Written `empty` is neutral; a missing value remains an error at monetary consumers. No runtime unit interning or unrestricted product algebra is needed.
