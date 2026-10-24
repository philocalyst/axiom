# Expression dimensions

`dimension::Dim<C>` is the closed algebra `Number`, `Of(C)`, `Per(C,C)`, `Rate(C,Period)` and `Any`. Period is Month or Year. It does not admit arbitrary products or intern compound commodity names.

Addition, ordering, equality, min/max and caps require matching dimensions. A scalar multiplies any numeric dimension. A price `Per(USD,MI)` multiplied by `Of(MI)` gives `Of(USD)` in either order. Dividing `Of(USD)` by `Of(MI)` gives an exact natural price; dividing dollars by that price gives miles. Matching dimensions divide to a scalar, except `Any/Any`: two dynamic amounts need not share a commodity. Rate shapes scale by numbers and cancel matching rates; they do not multiply by durations or other amounts.

A typed parameter supplies a price dimension without manufacturing a commodity:

```axiom
param mileage USD/MI
  2026 0.70 USD/MI
```

`mileage[2026] * 44 MI` is 30.80 USD. `1 USD / 3 MI` remains an exact price, so applying it to 3 MI gives 1 USD. Explicit `value` conversion rounds to the target quantum; cross-commodity Any comparisons convert the left side into the right quantum, while sums convert the right into the left quantum. Amount-producing multiplication/division rounds once, half even, in the **result** commodity's precision, through the existing allocation primitive. Prices and period rates retain bounded exact Scalar values. The standard MI has zero precision; a new declared commodity starts at precision 0 unless its own/inherited precision or existing built-in registry entry supplies another precision. Existing built-in currency metadata is retained by an unqualified redeclaration.

Ordinary compound amount literals such as `0.70 USD/MI` are accepted as rows of the matching declared parameter; ordinary law literals and posted quantities require one commodity. Posted Quantity, parcels and account unit identity remain unchanged. Slots can declare a compound dimension and store a natural scalar. Property and temporal-property lookup preserve that declaration; this repairs an observed reference datum bug where such values compile but read back as unset.

A generic flow amount and unknown-owner receiver amounts retain `Any`. Use `value(amount, USD)` before mixing such a value with a concrete dollar amount. Contract primary inputs and account laws with one explicitly accepted commodity retain that known unit. Local aliases preserve an unknown-owner subject's identity and dimensional status; an explicitly named account retains its concrete owner currency. This is runtime dimensional checking in the existing expression interpreter, not a new static type checker: a fault is reported through the existing evaluated-law path.

Written `empty` is a separate neutral value, `Value::Zero`. It joins amount dimensions and remains distinct from a missing `Value::Empty`, which cannot be used as money or silently coerced to zero. Existing scalar-zero/concrete-amount compatibility and scalar conversion at explicit financial boundaries are retained. Unit tokens cannot bind locals; the original reference rejects `let USD = 7` during parsing.

Value grows from 24 to 32 bytes. `Value::per`, `rate`, `dynamic`, `in_dimension` and `dimension` expose the typed construction/inspection boundary. Per values carry two symbols and their precisions directly in enum fields; no symbol bit packing, symbol limit, eager unit-pair table, heap allocation or new Environment hook is needed. `Value::Subject` carries a receiver whose owner currency remains dynamic; callers comparing identity receive the same identity as Name. An embedding Environment continues to return typed unit values for commodity names. Dynamic cross-commodity arithmetic uses its existing `value` builtin for conversion.

This algebra matches the original reference's core/unit.rs. Runtime checking does not replace all reference compile-time Ty inference or contextual expected-unit checking. In particular, conversion requirements on some financial consumers are still enforced by the existing constructor/consumer APIs rather than a complete static source checker.
