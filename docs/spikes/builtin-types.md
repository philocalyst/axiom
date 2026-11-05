# Builtin operand facts

Builtin signatures now describe numeric, scalar, amount, date, duration, nominal,
unit and schedule operands. The existing expression analysis checks these shapes
in every retained branch, including laws with no occurrence. Editor argument
expectations read that same descriptor. Numeric runtime guards reuse the pure
predicate after checking unavailable values; evaluation order and branch laziness
remain unchanged.

Facts retain resolved symbols when available. This distinguishes an actual Kind
from a same-spelling ordinary value and permits window and recognition checking
through local aliases. Literal argument roles continue to precede ordinary locals;
`month` in a total remains a window even beside a numeric local called `month`.
Authored totals retain the existing union of possible roles until execution has
evaluated their selector and earlier operands. This preserves missing-input and
later-operand error priority for otherwise ambiguous arity and policies.

Required singleton member slots contribute their declared shape through the
existing shared field selector. Optional and repeated slots, unknown receivers,
inapplicable intrinsic spellings, and dynamic `self.cost`/`self.basis` stay deferred.
Different symbols can join to a nominal namespace without claiming which symbol
will execute. Unknown target units likewise never choose a concrete currency.
Successful amount-returning builtins retain that shape without claiming a unit;
arithmetic with their unknown currency remains deferred. Known schedule rows and
literal numeric table rows retain their actual shape; expression rows defer.

This strengthens source admission for proven incompatible shapes; in particular,
a numeric total window is now rejected statically even though the historical
runtime fallback treated it as `ever`. It does not execute arithmetic, validate
calendar numbers, prove scalar zero, infer prices, or prove the contents of an
unknown nominal value. Those remaining cases retain their runtime checks. No
retained model fields or caches are introduced; Fact and expression layouts have
explicit regression assertions.
