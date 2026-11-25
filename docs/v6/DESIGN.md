# Axiom v6: the formulation

This document is written after reading all of the checkpoint (`codex/axiom-rewrite-checkpoint`), v5's code structure and key modules, the canonical philosophy (`confirmed-direction.md`, `other.md`), the original notebook and request, and the theory briefs. The reading notes are in `docs/reading/`. This is the formulation the code implements; where the code and this file disagree, one of them is a bug.

## 0. What both variants got right, and the one thing neither changed

Both v5 and the checkpoint arrive at the same ontology:
- places with a class (asset, debt, outside) and a role (account, holding, tab, asset, issuer);
- the `?` and `market` parties;
- a purpose tree with capital and transfer roots;
- claims as parcels in per-party tabs;
- payments as a state machine;
- restricted ("tied") money;
- relator contracts with ACTUS-like loan schedules;
- literate laws citing statute, with tallies and dated params;
- "available to spend" with what-if withdrawals priced through the laws;
- a forecast as a fork of the fold plus a spending bootstrap;
- GUIs that write source, never state.

**That ontology is kept.**

Neither changed the *formulation*: one sequential fold over a fat event row, with laws as triggers fired inside it. Everything else in both codebases exists to work around that one choice:
- undo logs or World clones, for speculation;
- subscriptions with hand-computed `next_change` ("when must this check run again?");
- watch tapes, for peak, low and days;
- memoized window totals behind a Mutex;
- continuation compatibility checks;
- an agenda for timed laws;
- a task stack with flush barriers for derived flows;
- three expression contexts;
- a forecast that runs the fold once and subtracts noise afterwards, so path-dependent constraints are never checked per path.

v6 changes the formulation.

## 1. The formulation in one paragraph

A book is a set of **typed flows**: elements of a free module over (position × unit × modality). **Every report, tally, budget and law input is a linear view of that module, and a linear view of a time-sorted column is a prefix sum.** The only non-linear parts are **per-position** (which parcels leave, which claims a payment settles, what state a payment is in), so they decompose by position and run in parallel. Laws are **stratified definitions**:
- a tally is a filtered sum;
- a constraint is a predicate on a step function, checked at its change points;
- an obligation is a derived claim;
- a derived flow is another round of flows, with the strata fixed at compile time.

**Forecasting and what-if are the same computation over a lane axis**: 64 paths are 64 lanes of the same columns, so every constraint, budget and goal is evaluated per path with the same code. The engine is generic over its **knowledge algebra** (exact, unknown, interval, lanes) and monomorphized per use.

## 2. The type theory, and what each piece removes

Every item names the code it deletes from the earlier variants.

### 2.1 Knowledge is an algebra, and the engine is generic over it

```rust
trait Knowledge: Copy + Add<Output = Self> + Sub<Output = Self> + Neg<Output = Self> {
    const ZERO: Self;
    fn scale(self, ratio: Ratio, quantum: Quantum) -> Self;   // half-even, exact
    fn known(self) -> Option<Qty>;
}
```

Instances:
- `Qty` (exact quanta, i64);
- `Maybe<Qty>` (⊤ = a hole; ⊤ + x = ⊤, the Belnap "unknown" that absorbs);
- `Interval` ([lo, hi]: amount ranges, `assume growth in 2%..4%`);
- `Lanes<N>` (N Monte Carlo paths, `[i64; N]`, SIMD).

The linear stage, the law stage and the views are written once and monomorphized per instance.
- **Removes:** `Amount::Known | Unknown` special cases throughout the fold; `Value::UnknownAmount`; the separate forecast valuation pass; the post-hoc spending subtraction; the duplicated "trial" machinery (`Continuation::with_movement`, `TrialError`). A trial is one more lane.

### 2.2 Modality: actual, maybe, planned and hypothetical are one bitfield, not four mechanisms

A flow carries a modality: **actual**; **maybe** (the notebook's "a check uncashed is a maybe, not now": pending, `( … )`); **planned** (contract unfold, habits, budget allocations); **hypothetical** (a trial: a withdrawal, a GUI draft). A view is indexed by the modalities it admits (a mask), e.g.:
- *balance* = actual;
- *available* = actual − maybe-outflows − obligations ≤ 30d;
- *forecast* = actual + planned;
- *trial* = actual + planned + hypothetical.

A payment's lifecycle (settle partially, void, return) is a sequence of modality transitions of slices of one flow.
- **Removes:** `Mode`, the `Payment` / `Controls` / `PaymentState` duplication, `Projection`/`EventProgram` overlays, `Continuation` compatibility checks. **The "actual and hypothetical never mingle" law (confirmed-direction) is a mask, so it cannot be broken by accident.**

### 2.3 Time is the frontier of filed actions; "now" is a parameter, never ambient

From the notebook: *"Our model of time is contingent on a flow of actions. Constraints based on future events only apply once an action has been filed at or beyond that date."*
- The **frontier** = the latest day any actual flow, assertion or statement is dated.
- **Constraints are judged only up to the frontier**: missed-occurrence and overdue errors never fire past it, and a forecast is everything after it.
- `now` defaults to the frontier and can be overridden by the caller (CLI flag, GUI date picker). The kernel reads no clock.
- Every value is indexed by the day it is known (causality, in the sense of Bahr, Berthold and Elsman). Because every view is a prefix sum indexed by day, **a law evaluated at day d structurally reads only what is known at d**.
- **Removes:** `observation_start` heuristics, `temporal_origin`, the agenda's time origin, and the monitor's frontier bookkeeping. Backtesting is the same query with an earlier frontier.

### 2.4 Narrowing: one inference mechanism for holes, accounts, lots, claims and words

From the notebook: *"each new account creates a tighter view of the world … you need to specify accounts only in a world with enough ambiguity."* From confirmed-direction: *"the solver narrows holes by intersection: one inhabitant left is a unique answer; several is ambiguous."*

In a compiled book every candidate set (places, entities, lots of a position, open claims with a party, purposes) is finite and densely numbered, so **a type is a bitset**:
- intersection is AND;
- subtyping is `a & !b == 0`;
- inhabitation is popcount;
- the unique inhabitant is `tzcnt`.

Inference is a **narrowing cascade** of refinements, stopping at the first unique result. If refinements run out with more than one candidate, a declared **policy** picks (FIFO = the lowest acquisition rank), or the result is an **ambiguity diagnostic that lists the candidates and the word that would settle it**. The cascade is the same for:
- account from party (and party kind's default account);
- purpose from party kind;
- address words to an account (posting-list intersection = AND);
- `?lot` selection;
- claim settlement (codes, then exact amount, then oldest);
- statement reconciliation (amount, then ±3 days, then nearest);
- placement of declaration words into slots.
- **Removes:** six independent resolution algorithms in each variant.

A refinement is one of two steps (`axiom_core::narrow::Step`). A **`Must`** is a constraint: what it leaves is what may
be, and if it leaves nothing, nothing fits, which is said. A **`Prefer`** is a default, as CUE's `*a | b` is: it
narrows when it leaves something and otherwise passes the candidates on untouched. Settlement is
`[Prefer(code), Prefer(exact amount)]` then oldest-first; a contract occurrence kept on a day is
`[Prefer(due that day), Prefer(due before it)]` then first by day (the oldest owed, or the nearest coming); a pending
check settled by its code has no steps at all, and `Many` is the ambiguity "which of these two checks?". One
primitive, three questions, and the diagnostics for none and several come from the same place.

**Holes and statements are one system of equations.** Between two statements of a place, what the books moved must
equal what the statements moved. Every `?` amount on that stretch is an unknown in its equation, and a statement that
accepts its difference (`!`, `via market`) adds one more unknown, the gap, which takes whatever is left. A stretch
with exactly one unknown hole solves it, and the hole's other end has one unknown fewer: solving is **unit
propagation** over stretches. What remains is read off the residuals: zero agrees; a gap books the residual; anything
else is a mismatch on that stretch alone, judged from the statement before it as if it were right, so a mistake is
said once and never runs on into every later statement. The known part of every equation is a difference of two
prefix sums, so the whole system is one pass over the statements after one build of the positions.

### 2.5 Restricted money is a refinement of the unit

From the notebook: *"If you have grant money, you don't have money, you have a subclass of money dictated by the grant."*
- A position key is `(place, unit, tie)`; `USD{grant-x}` <: `USD`.
- Spending a tied amount requires the tie's permission. Permission is a **static predicate on the flow** (purpose ≤ grant purpose, before the deadline), evaluated as a mask before relief. It is not a speculative law run.
- Relief order prefers the spender's own tie, then permitted ties, then untied. That is a narrowing cascade over the position's tie set.
- The tie also says whose a flow is when it is not the owner's own: `for studio` on a flow, or a contract's `share 12%
  for studio`, ties that part to an entity the owner owns (a sole proprietorship), and its laws count it. Restriction
  and attribution are one coordinate, read by the kind of the entity it names.
- **Removes:** `permits_spend` (probe, rewind) and the "colour" sort.

### 2.6 Basis and holding period are in the type of a lot, not in a side table

From the notebook: *"If you would like the relative cost of a commodity to be fixed at the time of construction, you would just encode this into the type."*
- A lot is `ABC⟨basis b, acquired d, held_since h⟩`. Price (`@`) and cost (`{}`) are different coordinates and never one punctuation mark.
- Transfers between one owner's places carry the lot type unchanged. Realization (leaving the owner, an exchange, or out of a deferred account) is a **type change**: the lot becomes proceeds plus a `gain` value.
- Which lots leave is the place's policy (`select fifo | lifo | hifo`, the place's own, else its kind's, else its
  commodity's), narrowed by any lots the line names (`fidelity[2024-09-05]`). With no policy, lots that would realize
  differently (another cost a unit, another term) make the line ambiguous: it is said, with what each lot would
  realize and a fix naming each, and it relieves nothing. A default nobody wrote is never a basis for a tax.
- Money out of an account that keeps its basis (a 401(k), a 529) relieves lots the same way, and what took it out is in
  the gain: `sold` (units), `paid` (for what the kind `pays`, or a purpose under it: a 529's tuition, an HSA's bill) or
  `withdrawn` (anything else). A law of gains tests it (`when not taking is paid`), so `us` counts as a distribution
  what was withdrawn and no kind spells out what its own `pays` already says.
- An asset (a house) is lots of the base currency: its purchase and each improvement, each from its own day (a bill's
  day, if it was billed). Depreciation consumes from each part; a sale realizes the price, less the costs written under
  it (`- 26_968.75 USD #selling-cost of house`), against what is left.
- A law may `carry` a loss into lots (`us/securities`: a wash sale, IRC §1091). It is a law's effect on a
  per-position stage, so it runs inside the walk of the commodity's lots, in day order: each unit bought within the
  window, before the sale or after, takes the loss of one unit sold, and becomes a lot of its own (a piece) with that
  share added to its basis and the sold units' days added to its term (`held_since`, IRC §1223(3)); the units that
  replaced nothing stay as they were. The sale keeps its proceeds and basis and gains an `adjustment` (Form 8949's W),
  and the laws that watch gains read the taxable gain. The laws walk again only the commodities such a law admits, once
  each; the carried basis is kept in their outcome and never written to the book.
- **Removes:** `ParcelStatus`/`Carriage`/`plain` flag soup, and `realizes`/`stays`/`unbased`/`deferred` boolean logic. Each is a class or kind property read once into a per-place trait byte (v5's `traits`, kept).

### 2.7 Laws are stratified definitions over linear views

- A **tally** `count E as L when P` = Σ over flows f with mask P(f) of E(f), grouped by (owner, year). It is a linear view, so it is incremental for free (DBSP), computed by a masked SIMD sum, and **its provenance is its mask**, so `why` comes for free.
- A **constraint** `require A <= B [else REPARATION]` = a predicate on two step functions. Its violations are the **first crossings**, found by scanning the change points of A − B, which are the flow days in its mask. There is no subscription, no `next_change`, no agenda.
- `else` chains are reparations (Governatori ⊗). The last reparation of any constraint may be "recognize a loss" (the notebook: "resolve it to a loss").
- **Who a system's laws govern.** The entity that files lives in systems on days (`lives us/ca until 2025-06-30`), and a
  residence's system governs with every system it uses, for those days. A system the book `use`s that no residence
  names is rules, not a place (`us/securities`, `us/401k`): it governs on the days of the nearest system it builds on.
  Nobody writes `lives us/securities` to make the wash-sale law apply.
- **Where income comes from.** A state taxes its residents on all they earn and a nonresident on what is earned inside it, so
  every flow has a *source*: the system whose state it was earned in, else the residence. The source is a fact about the
  thing that earned it, written on a place: an employer `works-in us/ny` (a `system` slot, typed by the model's system id,
  with the declaration's diagnostics: the nearest names as choices), a business the same, a property `located-in us/pa`.
  Wages are sourced where the work is done, a business's income where it operates, rent and the gain on a sale of real
  property where the property is; interest, dividends and the gain on a security have no place, so they are sourced to
  wherever the owner lives on the day. A system a slot names is read though no `use` names it (the model's `systems_used`).
  Where it is read: the source is **a column of the flows**, not a field of the counts. A flow is sourced by the first of
  the asset it is `of`, the entity it is tied to (`for studio`), the place it left and the place it reached that carries a
  system (or whose owner does: a business's account), as of the flow's day; a gain by the place that realized it; a count of
  no flow (a law set for a day, asked of a place: depreciation) by the place it was asked of. `Sourcing` finds the column
  once, in parallel, and a book with nothing sourced anywhere holds none (every count is the residence's). A count carries its
  row, so its source costs nothing to copy and is read only when a law asks for a portion.
- **Which states file.** `Governing` has a *mode*: `Residence(stay)`, the days of a residence, as before, or `Source(year)`,
  a year in which income of the household is sourced to the system. A system whose residence touches a year files for it
  and governs on the days of the stay; a system the resident does not live in but earns in files a nonresident's return for
  each year of that income, and governs on every day of it (its flows laws count the payments it is sent). The two may
  hold of one system in one year (a part-year resident who earns in the state on the days away). A residence that names no
  `from` has always been, so the days it was home are counted from the first of the year; the project's own laws govern as
  long as the books do.
- **What a law reads of the part of the year and the source.** Three portions of the year's counts, told by where each
  fell and where it was sourced, for the system the law is written in. A portion applies to an **expression**, not to one
  tally, because a form's line is a sum of tallies and a state reads the same sum in several portions:
  `home(EXPR)`, every tally in it read as the counts on the days that system is home, whatever their source (a residence
  period's income);
  `here(EXPR)`, those and the counts sourced to it on any day (the return of a part-year resident or a nonresident: the New
  York State amount column, California's Schedule CA (540NR) column E, the Pennsylvania and Massachusetts source income);
  `sourced(EXPR, us/ny)`, the counts on the days that system is home that are sourced to another system (the *double-taxed
  income* a credit for the other state's tax is figured on). The nonresident period of a state that has two returns (New
  Jersey's NJ-1040 and NJ-1040NR) is `lines - home(lines)`, and its source income `here(lines) - home(lines)`.
  A **local** used inside a portion is read again from its definition, in the portion: lowering keeps what each `let` is
  defined as (`Law::lets`), so `let lines = tally(a) - tally(b) + …` is written once and read as `lines`, `here(lines)`,
  `home(lines)` and `sourced(lines, us/ny)`. A portion inside a portion, directly or in a local it uses, is an error that
  says which (`here(...)` reads inside `home(...)`), and so is an expression that reads no tally. The older single-tally form
  `tally(x, here)` is gone: one form is enough, `here(tally(x))` is as short, and it says what it applies to (writing the old
  one is an error whose fix writes the new). `days-home` is the days of the year the system is home (stays that overlap are
  counted once), `months-home` the calendar months of it in which it is home 15 days or more (New Jersey's rule),
  `days-in-year` 365 or 366.
  **A closing law's own counts are of the year, not of a day, and are in no portion**: a portion sums only what laws asked
  on days counted (a flow, a balance, the end of a month), so a tally that only closing laws count has no portion, and
  reading one inside a portion is a compile error (`Code::Portion`) that says to read the lines it is made of, which flows
  count; and a law of flows reads a running sum that keeps nothing of where each count came from, so it cannot ask for a
  portion either. A state that needs a line apportioned (a business's net profit, which a closing law counts) reads the
  flow-dated lines it is made of (gross receipts and costs). The portions are told from the store's counts, each of which
  holds its place in the order of firing and the flow or gain behind it; nothing is copied.
- **The method, for a state.** The tax is figured on the whole year's income as a resident's, then charged in the share that
  the state's own income is of it: the income percentage of New York's IT-203 line 45 and New Jersey's NJ-1040NR line 41
  (the New York State column over the Federal column, to four decimals), California's 540NR (the tax over the taxable income
  is the rate, line 36, and the deductions and exemption credits are cut by the share, Part IV and line 38). Pennsylvania's
  flat rate is applied to the income of the portion, and Massachusetts taxes the portion with the exemptions prorated by days
  (line 3) and by the share of the other days' income (line 14g). Income no line places is taken as earned evenly through the
  year, and a full year of residence reproduces the resident return exactly (the share is 1). The *credit for tax paid to
  another state* is the lesser of two figures in every state: the other state's tax on the income double-taxed (its tax times
  the share that income is of what it taxed) and the resident state's tax times the share that income is of its own. The
  other state's tax and base are the two tallies each state counts for the others to read (`us/states`), before its own
  credit, so that states that credit each other do not wait on one another.
- **Year-close laws** are stratum-2 definitions over tallies: scalar arithmetic per (owner, year), in topological order of tally dependencies, **computed at compile time**. A cycle is a compile error naming the cycle.
- **Derived flows** (`also`) feed a new round of flows. The derivation graph between laws is stratified at compile time (a law cannot read a tally its own derivations write); depth is bounded by the number of strata, not by a runtime counter.
- **Removes:** RuleMachine, the task stack, Flush barriers, lineage cycle detection, Subscription, ReachKey, `next_change`, watch tapes (peak, low and days are range min and max (v5's sparse table) over the prefix-sum column), three contexts.

### 2.8 Units are an abelian group in the checker, and a closed shape in Rust

Kennedy units appear in the language checker: commodities, measures (HR, MI, SQFT) and time (d, mo, yr) are generators, so `USD/MI × MI = USD`.
- In Rust, `Dim` stays closed (of, per, rate) as both variants had.
- Typed holes: `?fee : USD`, and `0`/`EMPTY` is the polymorphic zero.

### 2.9 Contracts are inductive terms with one unfold

Composing Contracts and ACTUS terms compile to a term with a **schedule** (`Dues`: O(log n) due-day arithmetic, kept from v5).
- An occurrence is (contract, ordinal).
- The residual = the term minus kept occurrences.
- A forecast = the unfold of residuals past the frontier, as planned flows.
- Loans are a compiled amortization unfold (kept from both variants). The payment is the annuity of the terms as one
  fraction of whole numbers, rounded once; each period's interest is rounded once; the last payment is what is left.
  A rate the lender changed and principal paid ahead are events in the same walk over days, never a second schedule.

### 2.10 Ornaments: beancount, ledger and hledger are projections

Every v6 transaction has a lawful forgetful projection to balanced postings (`forget`). The export round-trip tests are the interop contract. A v6 book can always leave.

- `axiom export beancount|ledger|hledger`: one transaction per written line that moved money. The owner's places are
  `Assets:`/`Liabilities:` by class; a party's end is `Expenses:`/`Income:` and the purpose's path, the party the payee.
  A lot is a posting at its cost and day, a sale one posting per relieved slice with the realized gain on
  `Income:Capital-Gains:Short-Term`/`Long-Term`, a move or split takes lots out and puts them back at their cost.
- Every transaction balances **exactly** by beancount's weight rule: a cost or price is written per unit only when units
  × it is the booked amount to the quantum, else as a total (`{{…}}`, `@@`). Statements are balance checks (beancount's
  dated the day after, since it checks at the start of a day); a statement the books disagree with is a comment.
- What a ledger has no place for (purpose, tie, covers) is kept as metadata; planned, pending and hypothetical flows and
  measures are left out, and the header says how many.
- Held to account by a reader of its own in the tests, and by beancount 3's `bean-check` on every example.

## 3. The engine, stage by stage

```
source → lines CST (lossless, memchr) → elaboration (names, kinds, slots, units, holes by narrowing)
       → COLUMNS: flows SoA sorted by (day, seq): day:u32, from:u32, to:u32, unit:u16, tie:u16,
                  modality:u8, purpose:u32 (pre-order id), qty:i64 (or lanes), source:u32
       → LINEAR STAGE: per position, prefix sums (balances); per (owner, purpose subtree, window)
                  sums via purpose-sorted index + prefix sums; tallies via masked sums
       → POSITION STAGE (parallel by position): lots (FIFO by rank query over cumulative quantity,
                  LIFO/HIFO by ring or heap fallback), claims settlement, payment modality transitions,
                  realizations → gains column
       → LAW STRATA: tallies → constraints (first crossings) → obligations → derived flows ⟲ (bounded)
       → VIEWS: flat typed tables of linkable nouns with source anchors (the checkpoint's Table)
```

- **FIFO relief is a rank query.** The k-th unit sold is the k-th unit bought, so disposal j consumes the acquisition range [Dⱼ₋₁, Dⱼ) of cumulative quantity. Its basis is B(Dⱼ) − B(Dⱼ₋₁), where B is the cumulative-basis curve: O(log n), with no per-parcel loop. LIFO, HIFO, specific-ID and ties use the sequential per-position fallback.
- **Accrual spreading** (`covers`, prepaid, depreciation, the notebook's "2025 purchase / stretch over 2026") uses **cumulative prefix rounding** (both variants' `Allocation`), so adjacent windows sum exactly. As a difference array it is two prefix sums.
- **Parallelism**: positions are independent in the position stage; tallies are independent per (owner, year, line); lanes are independent. Reading a book is parallel the same way: files parse, declare and read their dated lines each into a fragment of its own, joined in file order (line ids offset, codes re-interned), and the per-key stages (lots, ties, statement equations) run per key and join in key order. Scoped threads with an atomic cursor (v5 `par`), no Arc, no Mutex.
- **Memory**: columns are frozen once per edit. Scratch frames are reused, with no per-flow allocation. The incremental edit re-sorts one month chunk and recomputes prefix sums from that chunk forward (linear views patch themselves; position stages restart from the month checkpoint).

## 4. Budgets and prediction: the twist

- A **budget is a constraint on an integral**: Σ spending(purpose subtree, window) ≤ allowance(window), with rollover as a cumulative allowance (both variants).
- v6 adds what neither had:
  1. **The budget is judged on the forecast lanes, not only the actuals.** "Will I go over groceries this month?" = the share of lanes crossing.
  2. **Safe to spend** = the minimum over future days of (available − committed outflows) per lane, taken at a chosen quantile. It is the slack of the tightest future constraint (an LP-duality reading: the binding constraint's slack).
  3. **Allocation is a planned flow** in the planned modality (YNAB's "give every dollar a job" without fake accounts; Blais's "budgets are constraints, not accounts").
  4. Plan lanes (income, spend, keep, match) with routing policies (fixed, emergency up to a threshold, residual above a floor, invest) from the checkpoint web app become first-class plan objects, not contracts with `stock()` expressions.
- **Goals** are per-lane predicates. The output is the honest summary the web app already wrote ("k/n paths meet the threshold on D; m/n crossed by then").
- The **stochastic model**: block bootstrap of spending by purpose category (both variants), extended to income and price paths. Constraints and laws run per lane, so path-dependent breaches (overdraft, budget, 401(k) cap) are counted per path.

## 5. What stays from each variant

- From the **checkpoint**:
  - `jiff` for calendar correctness and `csv` for import (with the borrowed-record reader);
  - the OFX/camt tagged reader;
  - formats declared in-language;
  - the `Available` view;
  - the web views and Table shape;
  - literate laws;
  - cumulative-prefix allocation;
  - exact linear hole solving per unit;
  - the GUI-writes-source rule.
- From **v5**:
  - typed `Id`/`Arena`/`Run`;
  - the `Facts` CSR store for dated properties;
  - pre-order `Tree`, `Groups`, the `Sparse` table, `postings` intersection, `Dues`, `DaySet`, `placement`, scoped `par`;
  - the Joffe day arithmetic (kept as the hot path beside jiff);
  - `Qty(i64)` quanta with half-even `mul_div`;
  - the World/Record split;
  - the plan `traits` array;
  - the eval post-order arena;
  - the line-oriented memchr parser;
  - the date context from folders;
  - safe typed-transaction rendering;
  - edits as typed values.

## 6. Non-goals for v6.0

Scripting runtimes (Revo, WASM plugins), the web app, the LSP and CLI polish: frontends follow the kernel. Connectors are sans-IO feeds that emit observations (the `sync` sink model). A general SMT solver is out: the theories are exact linear arithmetic per unit, bitsets and intervals.
