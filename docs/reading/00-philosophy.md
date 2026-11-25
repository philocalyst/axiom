# Reading notes 00: the philosophy (canonical `confirmed-direction.md`, `other.md`; v5 `briefs/theory.md`, `docs/v5/research/THEORY.md`)

These are working notes for the v6 rewrite. Each file under `docs/reading/` records what a source actually says, so the design can be checked against it.

## confirmed-direction.md: "a proof-producing economic constraint system"

Pipeline: immutable evidence → typed observations → candidate facts → **explicit resolution by constraints, policies, decisions** → accepted world → book-specific recognition → journals, lots, taxes, budgets, forecasts, reports. The journal is a surface and a projection, not the ontology.

Constitution (the non-negotiables):
- Evidence is immutable. Corrections supersede; they never rewrite.
- Nothing is silently invented. An unknown is a **typed hole** until uniquely inferred or explicitly decided.
- No magic balancing account. A hole may be requested, but the solver shows what it inferred and why.
- Rules derive; they do not mutate.
- **Absence ≠ falsity.** Absence counts only inside an explicit **completeness claim** (source, scope, interval).
- **Ambiguity is a useful result.** Conflict is not corruption.
- Identity ≠ equality: OccurrenceId, ContentHash and ExternalId are separate.
- Quantity, cost, quote, value, basis and proceeds are distinct types.
- Units are mandatory except for a **polymorphic zero**.
- Time is multidimensional: occurred, effective, authorized, captured, settled, due, observed, recorded, recognized, valid, superseded.
- Account categories are book-specific interpretations (outputs of a recognizer).
- **Actual and hypothetical worlds never mingle.** Budgets and forecasts live in named scenarios.
- Everything is explainable: why, why-not, what is missing, what conflicts, what changes if I choose.
- One event feeds many books (cash, accrual, tax, management, personal).
- The semantic core stays small. Product behaviour lives in versioned policy packages.
- **Forecasting resembles an effect system**: assumptions and observations are explicit capabilities and inputs; evaluation is pure.
- **Closed reproducibility**: a close recomputes from pinned roots **without network access, current time or mutable external state**. (This is the user's "agnostic to current time".)

Statement axes are orthogonal: polarity, world (actual or scenario), force (descriptive, required, permitted, prohibited, preferred), phase (observed, resolved, accepted, recognized⟨book⟩), temporal scope, provenance, authority.

Phase-indexed types: `Raw → Observed<T> → Candidate<T> → Accepted<T> → Recognized<Book,T> → ReportValue`.

**Four-valued truth (Belnap):** positive and negative support give Unknown, Proven, Refuted or Conflict. Results have three axes:
- Truth: Neither, TrueOnly, FalseOnly, Both.
- Multiplicity: None, Unique, Multiple.
- Completion: Complete, OpenWorld, ResourceLimited.

Statuses: Proven, Refuted, Unknown, Conflict, Ambiguous, Conditional, Blocked, Incomplete, Unsupported. Incomplete is never cached as false.

Decisions are first-class data: subject, selected, rejected, scope, authority, rationale, effective_during, supersedes. A named policy is a machine-made decision with a proof. A default is never an invisible branch.

Ontology:
- Entities have time-scoped, fractional and conditional roles: legal or beneficial owner, custodian, controller, debtor, creditor, payer, payee, trustee, beneficiary, tax owner.
- Instruments: currency is one family. A venue quantum can be stricter than the instrument quantum.
- **Positions, not balances, are primitive**: beneficiary, custodian, venue, instrument, qty, rights, encumbrances, lot, validity. Nominal, settled, available, withdrawable, collateral, basis, market and spendable balances are all views.
- Accounts split three ways: material (a contract boundary), virtual (a named query), book account (a recognition category).
- Events replace transactions. Families: Transfer, Exchange, Issue, Retire, Acquire, Dispose, Accrue, Settle, AttemptSettlement, FailSettlement, Reverse, Refund, Charge, Allocate, Encumber, Release, Reclassify, Adjust, Measure, Observe, CorporateAction. A transaction is a coherence boundary over an event graph.
- Obligations are first-class (debt is a claim, not negative money). Payment and satisfaction are many-to-many.
- Settlement instruments (check, card, ACH) are state machines derived from events. "Cleared" is not a boolean.
- Quote, Consideration, AcquisitionCost, Basis, Valuation, Proceeds and GainLoss are separate types. `value(position, unit, time, policy)` returns unique, ambiguous, conditional on a route, unavailable, stale, in conflict, or out of tolerance. Triangulation keeps its path.
- Lots are objects. A disposal names a lot, a lot set, or a hole `?lot`. The output is conditional results per candidate ("gain blocked by LotSelection").
- **Liquidity is a graph query** whose answer is a Pareto frontier.

Rule classes (each is visibly distinct):

| class | may it create accepted facts? |
|---|---|
| derive | no |
| check | no |
| select | gives a decision proof |
| recognize | gives recognized facts |
| reconcile | no; it proposes links |
| optimize | scenario only |
| import | observations only |

Check severities: invariant, acceptance, error, warning, advice. Truth and severity are separate.

Logic: typed first-order, stratified negation and aggregation, positive recursion as a least fixed point, temporal recursion with a horizon, **recurring plans as generators, not recursive clauses**.

Types:
- nominal ids, structural rows, **set-theoretic** types (`Currency | Security`, `MaterialAccount & ControlledBy<me>`, `Instrument & !Expired`);
- refinements (`Quantity<USD> where value >= 0`);
- units, phase types;
- gradual holes `?account : Account & Holds<USD>`. **The solver narrows holes by intersection: one inhabitant left means a unique answer; several means ambiguous.**

Solver: one coordinator over several theories (unification, relational closure, exact arithmetic, temporal, units, valuation, graph, contract state, optimization). It works with canonical goals, tabling, cycle classes and proof DAGs (hash-consed, checkable), and answers prove, explain, why-not, alternatives, minimal-evidence, impact-of, and repair (bounded abduction that only suggests).

Budgets and forecasts:
- **Budgets and recurring activity are "scenario event generators plus constraints over intervals"**.
- `scenario { inherit accepted; expect …; constrain spendable >= 5000; assume growth in 2%..4% }`.
- Forecast flow: fork the world, instantiate bounded plans, add assumptions, derive paths, apply constraints, optionally optimize, verify exactly, then compare with actuals and link realized to projected.

Vertical slice (the acceptance test of the whole architecture):
1. Two buys and an unspecified lot.
2. Conflicting quotes: the gain is conditional per lot, recognition is "blocked by LotSelection", and valuation is ambiguous.
3. A FIFO policy collapses it, with a proof.
4. A conflicting specific-ID decision gives a conflict scoped to tax-us.
5. Changing one quote recomputes only valuation.

## other.md: "content-addressed inductive forms"

- **Form** = data type + surface grammar + refinement + ornament + importer target + elaboration + query relation + interpretation boundary + migration unit.
- Compose by sum (alternatives), product (facets `&`), and **ornament** (`refines`, with a lawful `forget` projection). Law: `interpret_generic(forget(rich)) = interpret_rich(rich)`.
- Types: **"inductive set types"**, which combine:
  - set-theoretic gradual types (Elixir, Castagna; lazy BDDs),
  - inductive families (sealed constructors),
  - row-polymorphic records,
  - content-addressed nominal identity (Unison),
  - decidable refinements (linear arithmetic, units, finite sets, intervals, bounded aggregates),
  - phase-indexed values (Trees That Grow).
- Unknown states are distinct: `Option[T]` (known present or absent), `?x : T` (required, not yet known), `dynamic(T)` (external, so far only within T), `Choice[T]` (several valid), `Conflict[T]` (none satisfies). "A missing fee is not zero."
- **CUE lesson**: types and values in one lattice. Independent evidence (PDF, JSON, bank, user) combines by **meet**, which is associative, commutative and idempotent, so it is order-independent. A disagreement is a conflict, not "last importer wins".
- Judgment kernel: `Judgment[mode, proposition]` with modes Observed[source], Actual, Required, Permitted[actor], Assumed[scenario], Recognized[book].
- **Interpretations replace mutation plugins**: `interpret Book.IFRS for Payment.Settlement`. The interpretations are folds over the inductive value, giving no plugin ordering. A book pins its interpretation set, and coherence is checked (overlap, uncovered constructors, cycles).
- Contracts are an inductive calculus (Zero, Transfer, Both, Scale, At, When, Until, Choose, Repeat). Each output is **one fold**: cashflow schedule, accrual, budget commitment, liquidity, PV, tax schedule, scenario simulation. **Multiple uncertainty interpretations of one contract**: exact schedule, interval, scenario vector, distribution, Monte Carlo samples, stress lattice.
- **Budgets are interpretations.** Authority is a bounded permission (deontic, `count actual + committed`, `breach hard`), Target is a preference, and Forecast is a scenario result. Blais: budgets are constraints on changes or balances, not fake accounts.
- Money types: `USD` is a unit of account; `JPM.USD` is a deposit instrument; `Invoice[USD]` is an obligation; `Book[EUR]`; `EUR[EU.HICP@2026-01]` is a purchasing-power measure, a measurement type rather than a currency.
- Tax: literate dated rules, `default … except …` (Catala), elections as explicit choices, forms as typed documents whose boxes are proof-bearing queries, filing as a close, three versions (definition identity, effective time, knowledge time).
- Relational lenses: editing a report cell ("State: paid") offers the valid causes (match a payment, record one, credit note, write-off, correct the invoice). Derived state never becomes mutable truth.
- Progressive strictness: plain, suggest, typed, controlled, closed.
- Laws: surface round trip, forgetful coherence, order-independent evidence (∧ is ACI), no silent non-monotonicity, explicit ambiguity, proven output, closed reproducibility, plain export.
- Beancount design history (cited): parsed vs booked types; pre-booking plugins; source rewriting; budgets as constraints; typed custom directives.

## v5 theory (briefs/theory.md, research/THEORY.md): what is already adopted

- ValueFlows: four flow kinds (EconomicEvent, Commitment, Intent, Claim), accounting vs onhand quantity, effortQuantity (work, use), 19 actions.
- ACTUS: terms → schedule of typed events, POF/STF, observers `O^rf`, `O^ev`. PAM, ANN, NAM, LAM, UMP; RR clamps.
- PJE Composing Contracts; Bahr–Berthold–Elsman's 7-constructor core (`Zero | Let | Transfer | Scale | Translate | Both | If e within d`) with **causality and horizon proofs**; CSL obligations with blame and deadlines; POETS residuation as monitoring.
- Defeasible deontic logic: Nute, Maher (linear time), Governatori FCL `⊗` reparation chains, Catala. Canons: posterior, specialis, superior.
- Kennedy units; Fowler temporal patterns; FRP stepper and integral.
- UFO relators and roles; ISO 20022 role names; XBRL OIM facts.
- Pacioli group (set-off as normal form); `ledger-semantics` Lean oracle ("no compositional pricing algebra"; pricing stays outside the core).
- DBSP Z-sets and linearity (which views are linear); stratified Datalog with lattices as the semantics; provenance semirings for `why`.
- Lenses and CRDT/local-first: git as the system-time axis; a merge driver by stable id.
- v5 **rejected**: linear types in the user language, session-type checking, a DBSP runtime.

## What these imply that the first v6 direction doc under-used

1. **Hole narrowing as set-theoretic types over a finite universe.** In a compiled book every type over entities, positions, lots and purposes denotes a finite set, so represent it as a bitset. Then:
   - intersection is AND;
   - subtyping is `a & !b == 0`;
   - inhabitation is popcount: 1 is Unique, more than 1 is Multiple;
   - FIFO selection over acquisition order is `tzcnt`.

   This is type theory and SIMD as one mechanism.
2. **Belnap FOUR as a bitset pair (P, N)**: Conflict = P∧N, Unknown = ¬(P∨N). Paraconsistency costs two words.
3. **CUE meet for evidence**, an ACI lattice. Evidence fusion is a commutative idempotent monoid, so it parallelizes and is order-independent by construction.
4. **One inductive contract with many folds.** The fold is generic over its algebra (exact, interval, scenario vector, MC lanes, provenance), monomorphized. SIMD lanes are a product algebra.
5. **Effects and observers for time**: "now", quotes, indices and the scenario are handlers. Evaluation is pure and never ambient.
6. **Causality typing (Bahr et al.)**: an observable has the time it becomes known, so a rule or forecast cannot read the future. Advancing "now" is partial evaluation (residuation).
7. **Completeness claims** scope closed-world negation, so absence is typed.
8. **Ornaments with forget** give beancount, ledger and hledger export by projection; the projection laws are the interop tests.
