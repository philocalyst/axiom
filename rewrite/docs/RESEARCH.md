# Financial foundations and limits

The strongest simplification is to distinguish economic facts, obligations, inventory and plans, then make their connections explicit. A feature belongs in one of those concepts before it gets a new engine. This is a design synthesis, not a claim of implementing every cited system.

## Primary material inspected

- **ACTUS Technical Specifications**, official repository [`actusfrf/actus-techspecs`](https://github.com/actusfrf/actus-techspecs), inspected at `94ef09e4992f79d573f84f41d8480f557365870e`. The annuity amount, ANN schedules and year-fraction sections use actual event dates and period fractions. That matters: a nominal monthly `annual_rate / 12` model cannot claim ACTUS equivalence. The current loan implementation is precisely that narrower monthly model. Before extending it, introduce explicit day-count, business-day and schedule conventions with published ACTUS vectors; do not add per-contract exceptions to `keep`.
- **ValueFlows**, the official [`valueflows/valueflows`](https://github.com/valueflows/valueflows) README and its linked specification. Its separation of resource, event, agent, process and commitment informed keeping parcels, flows and promises separate. Current code is not a ValueFlows implementation or interchange format. REA provenance alone does not establish ownership or accounting recognition.
- **Catala**, the official [`CatalaLang/catala`](https://github.com/CatalaLang/catala) README and `compiler/shared_ast/interpreter.ml` at `f32ea23ef35d1c55c874a5bc13788c8a7c26adfa`. The default evaluator (lines 977–1006) distinguishes a missing value, a false justification, one applicable exception, and conflicting exceptions. This is primary source code, not a claim to have retrieved the paper. Executable legal rules need explicit scopes, defaults, exceptions and explanations. The rewrite compiles shared expressions and retains rule effects and source locations. It does not yet implement Catala's semantics, complete defeasibility or conflict semantics. Ordered guards and conditional obligations are implemented; they do not reproduce Catala defaults.

The local reference branch's `LANGUAGE.md` and `DESIGN.md` were read as the compatibility specification. Its examples and tests are separate evidence from the papers.

## Literature informing the design

These references are inherited foundations from the existing design and established accounting literature. Full papers were not all independently retrieved in this environment. Requests for the Catala arXiv PDF and the Microsoft-hosted contract paper were denied by network policy (HTTP 403); this work does not claim to have read those PDFs.

| Foundation | Consequence for the model | Implementation boundary |
|---|---|---|
| William E. McCarthy, *The REA Accounting Model* (The Accounting Review, 1982) | Events connect agents and resources; account labels alone should not determine economic meaning. | One event representation, explicit parties and purposes; full relator ontology remains incomplete. |
| Simon Peyton Jones, Jean-Marc Eber, Julian Seward, *Composing contracts: an adventure in financial engineering* (ICFP, 2000) | Contracts should compose dated behaviors rather than duplicate posting logic. | Recurring promises elaborate into events; richer contract combinators and conditions remain incomplete. |
| Haig (1921) and Henry Simons, *Personal Income Taxation* (1938) | Consumption plus change in wealth offers a reconciliation identity, not a jurisdiction's tax code. | Gain and basis are explicit; comprehensive income reconciliation is not implemented. |
| Richard Thaler, *Mental Accounting and Consumer Choice* (Marketing Science, 1985) | A budget purpose is an analytical classification. It does not automatically restrict legal ownership. | Budget tallies are distinct from parcel ties; full virtual envelopes and legal draw-cost analysis remain incomplete. |
| Merigoux, Huttner, Protzenko, *Catala: A Programming Language for the Law* (ICFP, 2021) | Legal evaluation needs explicit dependencies and explainable exceptions. | Unit-checked compiled expressions and attributed effects; broad tax systems and conflict semantics remain incomplete. |
| Valid time versus transaction time | “True on this date” and “known as of this revision” answer different questions. | Events and prices have valid dates; source snapshots have hashes. An immutable bitemporal audit store is not implemented. |

## Where new features should go

1. **Asset depreciation and corporate actions:** transform parcels and basis through checked, reversible primitives; rules select recognition. Do not maintain a second inventory inside tax reporting.
2. **Tax and legal systems:** ship ordinary versioned source modules with jurisdiction, year and citations. Tables and defaults belong in modules; exceptions need explicit precedence and diagnostics. Do not bake a growing set of jurisdiction switches into the fold.
3. **Recognition and covered periods:** separate cash movement from recognition support. `Measure` now supplies cash, decimal accrual and explicit quantum-conserving accrual to `total`, flow reports and budgets. The rounded policy uses differences of a cumulative nearest-even allocation; it is an explicit deterministic choice, not a claim that a cited accounting standard prescribes the location of each penny. Broader legacy recognition and query semantics remain incomplete.
4. **Ownership and relators:** compile dated relationships and fractional interests once, then query their closure. The current owner set and kind intervals are a starting point, not a complete family/business/property ontology.
5. **Sync and reconciliation:** imports are observations with external identity. Amount inference must preserve ignorance when constraints cannot identify an answer. Git transports source history; it does not resolve economic disagreements.

Every addition needs a literature/source citation where applicable, an independent numerical or legal example, and an explicit invariant. Reusing a causal primitive is a stronger reduction than compressing a new special case into fewer lines.

The temporal overlay compiler is a direct implementation of valid-time defaults and exceptions, not a bitemporal database or full Catala semantics. It resolves date intervals and inheritance once, eliminating mutable override restoration from financial execution. Its interval sweep is checked against an independent pointwise precedence oracle. Loan reconstruction and recorded payments share one amortization step, so future ACTUS schedule/day-count work has one arithmetic boundary to replace. The local reference's `docs/v5/research/THEORY.md` was also reviewed as secondary design material; its paper-verification labels are not inherited as independent verification here.

The parcel-level wash-sale port follows the reference source tests and the shipped `us/securities` rule, which cites IRC §1091. It uses the existing inventory, keeps replacement acquisition and holding-period dates distinct, and records basis adjustments. The statutory text was not independently retrieved in this environment; the compatibility tests establish program behavior, not a complete interpretation of tax law. Likewise, the family example’s checked-in HOME/CRV outputs are stale relative to the current reference executable: its assets use units `house`/`crv`, and unquoted holdings are shown in their own units and excluded from value totals. Reference commands and actual outputs take precedence over those static examples.
