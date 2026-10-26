# Check split and reset behavior against actual v5

The valid whole-share reverse-split fixture exposes a transition difference: reference parcels 3 and 5 become 2 and 2 while retaining bases 30 and 50 USD. Source `1dc1680` keeps 1.50 and 2.50. A later two-share FIFO sale therefore realizes 10 USD instead of 20 USD, with a different holding-period allocation. Aggregate remaining holdings alone conceal the error. Precision-one and integral-doubling controls agree in both engines.

The separate loan controls already match literal index resets, periodic/lifetime caps and a same-day lender override. Both engines reject the tested computed index rows. With a missing future index, the rewrite preserves the valid earlier financial prefix and reports at the actual query date; v5 reports eagerly during source preparation. That is a diagnostic-phase difference, not absence of reset arithmetic.

This audit executes nine inputs and 84 subprocess records using pinned `1dc1680` and v5 binaries, with actual implementation/test provenance. It establishes the narrow split gap and the listed loan controls; it does not claim every corporate action or loan convention is implemented. The split correction remains separate work, including explicit treatment of fractional dispositions and exact cancelling totals.

[The proof](../evidence.md#corporate-loan-audit-proof-tar-gz), 7,937,954 bytes, SHA-256 `c1dc936995267cb6eaaeb5182879480d50262f4e59833cd4ea7d9fdc6eee43ea`, verifies 208 entries and preserves complete raw/parsed results, source pins, primary excerpts and both actual executables.
