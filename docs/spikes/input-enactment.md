# Statement financial enactment

The pure input preview now writes gross-plus-fee observations as ordinary itemized source, maps declared export categories to purposes and objects, and writes a uniquely supported closing balance as an ordinary assertion. CLI and WASM consume this same preview.

A 100 USD payout with a 3.20 USD fee retains its 96.80 USD normalized observation and writes a 100 USD header plus a `- 3.20 USD #fees` item. An outgoing net amount includes its `+` fee item. Explicit gross, fee and net facts must agree. The existing kernel flow binder and fold execute these sources; imports have no financial ledger. Literal itemized sources also use that binder to establish their bank identity, so reimport and full deferred settlement retain one lifecycle. Changed explicit fee facts conflict with an existing bank identity.

Named and inline formats accept a category column and ordered mappings together:

```axiom
format processor
  date date
  amount net
  gross gross
  fee fee
  category category
  category "Sales" is #sales
  category "Supplies" is #supplies
  object object
```

Category lookup trims whitespace and ignores ASCII case. Mapped purposes use the compiler's original source reference; objects must be one valid Axiom name. Unmapped categories remain available in normalized observations. Inline native adapters now consume the compiler-owned format metadata instead of scanning the source again.

Closing assertions use the latest day with a reported balance, retain only posted rows in the account's currency, and require one balance consistent with that day's reported movements. Input order can vary. Overlapping files count a repeated bank identity once; conflicting balances for that identity prevent an assertion. Pending and foreign currency rows cannot establish an account's closing balance. An existing same-day assertion prevents another one. Assertions count as additions and never create statement movements.

Frozen v5 CLI controls prove the gross/fee and closing behaviors. Before this change, the rewrite wrote only the net payout and omitted the closing assertion. The reference's world-level category test injects a Category field directly; its authored format lowerer accepts mapping lines but offers no Category selector, so the authored category example above completes a source route beyond the tested reference CLI. The native fee item uses its ordinary financial source semantics; `via checking` is omitted because native `via` names an entity.

Validation passed 81 pure input tests and 21 native statement tests, including the actual CLI preview/write/reimport path. Added cross-host coverage compares a processor import's complete pure, CLI and real WASM JSON and verifies its 96.80 USD result and duplicate import; the final fresh WASM gate runs this after integration. Existing known-as recognition and code-scope programs were audited and left unchanged; their 20 input recognition tests pass.
