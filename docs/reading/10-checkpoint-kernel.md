# Reading notes 10: checkpoint kernel (`codex/axiom-rewrite-checkpoint` @60de130, `crates/kernel`)

The source is extracted at `$SCRATCH/codex-src/philocalyst-axiom-60de130`.

The workspace is version 0.6.0, edition 2024, toolchain 1.99.1, with a wasm32 target. Crates:
- **syntax**: a lossless document of nodes and lexemes with words(); `Edit` and `Span`.
- **kernel**: pure; "no filesystem, clock, network or UI reachable".
- **input**: CSV/XML and formats; it depends on `csv 1.4`, `xmlparser`, `aho-corasick` and `jiff`.
- **host**: CLI, LSP, git2 sync, project.
- **web**: wasm-bindgen; rayon threads behind a feature.

Kernel dependencies: bnum (I512), hashbrown, rust_decimal (maths), **jiff =0.2.37**, memchr, winnow, rayon (optional), blake3, smallvec, string-interner, wide (SIMD), num-rational, num-bigint. Dev: `time 0.3`, proptest.

**The deps the user calls crucial: `csv` (input) and the time crates `jiff` (kernel) and `time` (workspace, dev).**

`lib.rs`: `map()` is the one parallel hook, rayon `par_iter` when the "parallel" feature is on. Exports: `compile`, `evaluate`, `Run`, `Session`, `Snapshot`, `Day`, `Money`, `Quantity`, `EventId`, `PartId`, `RuleStepId`.

## model.rs (2178 lines): the compiled Book

- `Sym(u32)` packs a 3-bit **namespace** (Value, Kind, Purpose, Contract, Pattern) into the top bits and a 29-bit index. `Names` holds 5 string interners. The namespace is part of identity, so a party and a purpose can share a spelling.
- `Source { path: Arc<str>, data: Arc<OwnedDocument> }` parses lazily. `reuse_from(previous)` reuses an unchanged parse.
- `Location { file, span }`; `Anchor([u8;16])` is the stable identity hash of a source construct.
- `Diagnostic { code, severity, message, location, related, fixes: Vec<Fix{title, edits}> }`. There are 26 codes: Syntax, Duplicate, UnknownName, AmbiguousName, UnknownProperty, InvalidDate, InvalidAmount, UnitMismatch, MissingPrice, Overflow, Insufficient, AmbiguousLot, Assertion, LoanBalance, Inference, Law, Cycle, Missed, Overdue, OverBudget, Restricted, StaleEdit, Unsupported, WrongKind, MissingRole.
- `Sort`: Pattern, Account, Entity, Asset, Commodity, Measure, Purpose, Kind, Contract, Gauge.
- `MeasureAction`: Work, Use (ValueFlows effort).
- `Relief`: Fifo, Lifo, Hifo, ProRata, Exact. It is selected by the property `select` on the holding.
- `PurposeRoots(u8)` is a bitset of membership in four roots: income, spending, capital, transfer.
- `Definition { name, kind, sort, location, anchor, properties: Range<u32>, is_claim, is_debt, purposes, slots: Vec<schema::Slot> }`. Properties are one sorted `Vec<PropertyRow{subject,key,record}>`, with each definition holding a range into it (CSR-like), normalized after compile. Repeating slots keep runs.
- `Commodity { name, precision, measure }`.
- `Mode`: Opening, Posted, Pending, Planned.
- `Action` has 19 values: Opening, Acquire, Transfer, Compound(u32), Exchange, Assert, Price, Measure(MA), Claim, ClaimItems(u32), Settle, Void, Returned, Split(u32), Keep, Installment(StreamId), Change, End, Waive.
- `ExchangeKind`: Sell, Buy, Direct. `SplitRatio{numerator, denominator, presentation_scale}` keeps the authored counts exact.
- `Gap`: Refused, Unexplained, Via(Sym). It says what a balance assertion authorizes when the book and the statement differ (a pad-like policy).
- `Codes`: None, One, or Many(Arc<[Sym]>), the external ids or codes of an event.
- `Unknown([HoleState;2])` tracks the Main and Received quantity slots. A hole is Absent, Unresolved or Resolved, **so a resolved hole stays distinguishable from an authored zero**.
- `ComputedAmount { anchor, target: Quantity(slot) | Basis, expression }`: amounts that read live state.
- `Attribution { owner, purpose, object, payee, description }`, plus `purpose_from: PurposeFrom` (Written or inferred).
- **`Event`** (the authored motion row) is a fat struct: day, action, from, to, quantity, received, price, basis, acquired, attribution, purpose_from, tie, codes, mode, due, covers:(Day,Day), selector, location, anchor, source, cause, exchange, gap, unknown, reversal, waived, period_end. It is about 30 fields, with `Option<Quantity>` used throughout.
- **Calendar**: `Cadence { Days(n), Months(n), TwiceMonthly }`; `Landing { Day(0 = last), Annual{m,d}, Weekday }`. `seek` works from the anchor, and month-end clamping never shifts later bases. `Occurrences` iterates the union of landings; `preimage(due)` gives the bucket.
- **Loan** { principal, annual_rate, payments, originated, recast, reset: LoanReset{every, from, index, margin, cap, life} }. Reset clamps in the ACTUS RR style: per-period cap around the previous rate and life cap around the initial rate. `period_rate` is annual × months/12 or days/365. `rate_at` reads property `at` on the day.
- `Filed { day, system, year, owner, lines: [FiledLine{name, qty}] }` is a filed return asserting tallies.
- **Budget** { purpose, starts, terms: Temporal<BudgetTerms{allowance: Amount | Share{rate, purpose} | Expression, period: Month|Year, carries}>, recurrence: Option<budget::Plan> }.
- **Trigger** for rules: In, Out, Gain, Spend, Post, Month, Year, Always, Date(Day), By(ExprId). `Closing{month, day}` is the fiscal-year close.
- **Rule** { scope, anchor, name, subject, trigger, closing, steps: Range into `book.steps` }.
- **Instruction** is the flat law instruction set:
  - `When{test, unless}`, `Let{name, expr}`, `Budget(u32)`
  - `Check{test, read_period, message, warning, otherwise: Range}`: the else-chain is a range of steps
  - `Count{expr, name}` (a tally), `Owe{expr, to, purpose, due, penalty}`
  - `Derive(DerivedFlow{from, to: ParentFrom|ParentTo|Named, amount, purpose, object})`
  - `Consume(expr)`, `Carry{expr, unit, within}`
- **Parameter** { name, dimension: Option<Dim<Sym>>, rows: Vec<Scalar(Term)|Schedule>, shape: Dated|Undated, variants: BTreeMap<Box<[Sym]>, Vec<(Option<Day>, row)>> }. `row_at(day, keys)` uses partition_point over day-sorted versions, so restatement is later-wins on equal days. Dated params take their first argument as a date or year. Tax tables live here.
- `SourceFormat { name, fields: BTreeMap<String,String>, categories, inline }`: the CSV and statement mapping declarations. `CodeRule { known_as: Vec<PatternId>, on: Vec<Kind|Place|PlacesGlob> }` does identity matching.
- References and bindings feed the LSP (Declaration, Use, Qualifier, Implicit*, Local, Parameter, Input, Literal, LateBound, Unresolved).
- **Book** (the compiled graph, immutable after compile, enforced by `compile_fail` doctests):
  - address_names, sources, libraries (&'static std systems), scopes, imports, parameter_scope;
  - formats, source_specs, code_rules, patterns, names, base;
  - definitions: BTreeMap, properties, commodities, events: Vec<Event>, split_ratios, source_parts, source_index: OnceLock, against;
  - computed_amounts, **flows: Vec<flow::Flow>, parts: Vec<flow::Part>**, promises: Contracts, loan_schedules, budgets, filed, rules, steps, parameters;
  - references, lexical_scopes, diagnostics, relaxed;
  - expressions + code: expr::Arena;
  - **taxonomy: BTreeMap<Sym, Range<u32>>**, the pre-order intervals: `is_a` is interval containment;
  - owners, ownership, residences, governance, **terms: BTreeMap<(Sym,Sym), Temporal<Term>>**, the dated property amendments.
- Property resolution: `property_run(name, key, day)` walks the kind chain. At each level it checks dated `terms` first (`run_at(day)` gives a value plus the through-day), then the own property. It returns the **constant run end**, so `property_segments` iterates piecewise-constant segments (FRP stepper).
- Ownership: `owner(name)` reads property `owner`, defaulting to `me`. `flow_owner` takes the tie, then the owned from, then the owned to, then `me`. `claim_owner` prefers the creditor's holding. `custody(entity)` follows the property `via` to an Account. `motion()` rewrites endpoints to custody accounts and records the spender.
- `revision()` is a blake3 hash over (path, text) of all sources.

**Assessment:** the Book is a large bag of BTreeMaps and Vecs. Identity is by `Sym`, not by dense typed ids. `Event` is a wide Option-heavy row: many "phases" share one struct, the opposite of Trees That Grow. Kind inheritance is a pointer chase per lookup. Holes exist only on two quantity slots.

## scalar.rs, temporal.rs, schedule.rs, dimension.rs, linear.rs, valuation.rs, purpose.rs

- `Money = rust_decimal::Decimal` (96-bit mantissa, scale ≤ 28). `Quantity { value, unit: Sym }`. `rounded(precision)` is half-even. `decimal()` parses `_` separators, `a/b` fractions and `%` on a 64-byte stack buffer.
- **`Day(jiff::civil::Date)`**, transparent, years 1..=9999. Calendar arithmetic goes through jiff spans (`add_days` and `add_months` clamp month-ends). `since()` gives (months, days) for holding periods. `weekday` is Monday = 0. Serialized as epoch days. `FromStr` accepts only `YYYY-MM-DD`. **This is the "time dependency": jiff owns validation; Day is a domain wrapper.**
- `DayRange` (inclusive) has week, week_ending, month and year constructors. `Span { months, days }` parses `1y6m2w3d` (fractional when it is exact) and has `after(day)`.
- **`Temporal<T>`** (dated layers): `Layer { from, until, value, anchor, location }`. `compile` sweeps the edges with a BTreeSet of active layers and makes `cuts: Vec<(epoch_day, winner)>`, where the winner is the latest-starting layer. `run_at(day)` is a partition_point returning `(through, layer)`; `segments` gives constant runs with no allocation. **This is the FRP stepper/switcher with `until` revealing the layer beneath: a lex-posterior override.**
- **`Schedule`** (tax brackets) is a piecewise-affine integral with prefix `accumulated` per bracket, each slice rounded half-even (matching the reference's per-bracket rounding). `tax(income)` = partition_point + tail × rate. This is the progressive-tax primitive.
- `Dim<C>` is a **closed** set of shapes: Number, Of(c), Per(c,c), Rate(c, Month|Year), Any. Its times, over and plus are partial. **It is not a free abelian group, so units are deliberately limited.**
- `linear.rs`: exact sparse Gaussian elimination over `BigRational` (`BTreeMap<usize, Rational>` rows) for journal inference (`?` holes) and compound-flow targets. Inconsistent gives "balance equations disagree"; underdetermined gives "state it or add an independent balance assertion; a cycle cannot choose its own amounts"; a non-quantum value gives an error. **This is the existential-hole theory solver (exact arithmetic theory).**
- `valuation.rs`: `Liquidity` is Cash, Slow(Span) or Claim, from the property `liquidity` on the place or unit and from `deferred`. `value()` = run.convert to base, rounded.
- `purpose.rs`: `PurposeFrom` is Written, Contract, Entity, PartyKind, Definition or Derived. Provenance is part of equality. `classify` takes the written purpose first; otherwise the counterparty entity's `purpose` property, walking up kinds. **This is the "why does this flow have this purpose" provenance.**

## flow.rs (842 lines): compound flows (splits, fees, paychecks)

- `Amount`: Exact(Q), **Hole(unit)** (observed, needs evidence; never a budget guess), Expression, Share{ratio, of}, **Target(Q)** (a balance target, making the leg an unknown), All(unit) (everything available), Remainder.
- `Role`: Leg{incoming}, Carve, Add, Deduct, Discount.
- `Part` is an Event-like row: from, to, amount, role, basis, acquired, attribution, tie, codes, due, covers, selector, mode, plus a source_parent site.
- `Flow { parts: Range, implicit_remainder, valid, total: Option<Amount>, has_targets, has_legs }`.
- `bind_operands()`: all operands are read against **one pre-post inventory reading**. Holes are collected, not invented ("a missing input omits only its dependent component; no zero amount is invented").
  - Legs, carves and discounts are summed; rest = total − legs − carved − discount.
  - The Remainder (`...`) takes the rest. A multi-unit leg with a total becomes an implicit exchange leg.
  - Carve, Add and Deduct inherit the remainder's ends (Deduct swaps them).
  - With holes, the rest becomes a **`residual`** (affine in the holes, never posted until materialized).
  - Targets go to `bind_targets`, which builds exact linear equations, one per target account (Δbalance = target − current) plus the total row, and solves with `linear::solve_controlled`. A negative result is TargetDirection.
  - Zero motions are trimmed (cf. Numscript).
- `Bound::event()` materializes a motion as an `Event` (a full clone of the header), re-anchored by blake3(header.anchor, part.anchor) and with cause = header.
- `Event::amounts()` and `quantities()` give the outgoing and incoming quantities from quantity/received/price/exchange kind. `price × qty` is rounded to the price unit's precision and checked against the received amount (an Assertion error on mismatch).
- Errors: MultipleRemainders, Imbalance, UnitMismatch, TargetDirection, MissingRemainder, MissingTotal, AmbiguousUnit, Omitted(input), Inference(msg).

**Assessment:** this is a good design kernel ("one pre-post reading", holes give residuals, targets give linear constraints). But it is expressed as a 400-line procedural function with many special cases (exchange-in-split, carve vs leg, implicit remainder). The constraint view it approximates: **a split is an affine system in holes, targets and the remainder, conserving per commodity.** A typed elaboration (each part a linear term `a·x + b`, plus target equations) would replace the branches.

## ledger.rs, part 1 (lines 1–1100): positions, parcels, postings, claims, histories

- "The causal fold. It alone moves parcels; reports only read its result."
- `cost_order` compares basis/qty ratios by cross-multiplying mantissas, with a BigRational fallback (HIFO order).
- `PositionKey { place: Place (= recognition::CountedAt), unit }`. Relief policy: place `select`, else a claim is Exact, else the unit's `select`.
- `Position { key, balance, contents: Cash(Option<Cash{quantity, basis: Face(scale)|Zero(scale)}>) | Lots(Links{head, plain}) }`. **Plain money stays a scalar until something with provenance arrives, then it is "promoted" to a parcel list.** This is a good representation idea: the common case is a scalar.
- `Parcels` is a **structure of arrays**: position, quantity, basis, acquired, held_since, metadata{status: Known/KnownMatched/Unknown/UnknownMatched (wash-sale matched), carriage: Plain/Fresh/Part}, origin, provenance, tie, plus an **intrusive doubly linked list** next/prev per position, a free list, optional claim ids, and lazy reserve.
- Every mutation pushes an **`Undo`** record (Position clone, Parcel state, RestoreFree, RemoveFree) for checkpoint/rewind. Speculation is by undo log.
- `Lot` is a parcel view. `is_plain` means default provenance, so plain parcels merge.
- `Posting { day, from: Place, to: Place, primary: Quantity, anchor, cause: PostingCause, location, gain, basis, covers, attribution, provenance, detail }`.
- `PostingCause` (how a posting came to be): Source, Measured(MA), Controlled(PaymentId), Issued(ClaimIssue{claims: range, payment, course: Forward/Back}), Derived(anchor), Settled(pid), Returned(pid), Reversed(posting).
- `Realization { day, from, to, qty, basis?, proceeds?, gain?, acquired, held_since, origin, anchor, cause }`: one disposed slice, with **the holding period separate from acquisition** (wash-sale carry).
- `ClaimSource { anchor, debtor, creditor, amount, due, made, origin: Source{covers}|Opening|Generated{stream, recognized}, codes, attribution }`; `Claim { source, parcel: ParcelId }`. A claim *is* a parcel in a position, and `remaining` is the parcel quantity. Also `WriteOff`, `Settlement { claim, posting, amount, basis }` and `Kept { stream, due, day }` (a contract occurrence kept).
- `Effect { anchor, cause, day, occurred, year, owner, scope, kind: Count|Penalty|Owe, law, step, rule, qty, to, due, purpose }` is a law output (a tally contribution or an obligation).
- `TallyKey { owner, year, line, scope }`; `LimitRead`.
- `Histories`: per-series (position or claim) day-step records, `offsets`/`daily` CSR packed at freeze. `parent: Option<Arc<Histories>>` lets a **forecast branch store only changes after the immutable prefix** (persistent overlay). `at(position, day)` = partition_point.

## ledger.rs, part 2 (lines 1100–2200): payments, loans, Run, the fold skeleton

- `Payment { event: Event (cloned), state: Deferred{remaining, settled} | Posted | Returned | Voided, first_post }`. A deferred (pending) payment settles in parts. **The lifecycle is a state machine; observing it never mutates the source.**
- `LoanState { payments, rate, payment }`. `annuity()` gives the level payment. `reprice` recomputes on a rate change (ACTUS ANN). `advance` does one payment: interest = owed × period rate (rounded); the last payment pays everything; principal = total − interest.
- **`Run`** (the fold's frozen result) holds:
  - at, base, positions, index: BTreeMap<PositionKey, usize>, parcels (SoA), asset_parts;
  - Journal<…> of consumptions, postings, statements, realizations, adjustments;
  - pending_carries, claims, settlements, written_off, effects, limits, diagnostics, histories, payments;
  - **rates: BTreeMap<(Sym,Sym), Vec<(Day, Money, Anchor)>>**, tallies: BTreeMap<TallyKey, Money>, kept, omitted_inputs, loans, source_instances, amount_details.
  - `Journal<T>` is an append-only vector that can share a parent prefix.
- Provenance navigation: `SourceRef` is Plain, Compiled(site), Instance(id), Part(leaf), PartWithoutLocalCodes, Claim(id) or Posting(id). Methods: source_template, source_codes (header and local codes), source_group, source_day. **Occurrence-instance identity: (invocation, primary part) is a linear address over the Book's part arena.**
- `convert(q, to, day)`: a direct rate, else an inverse rate, else **triangulation only through the base currency** ("unrelated commodity prices cannot silently choose a route"). The rate is the latest quote ≤ day.
- `Undo` has 14 kinds: Reach, Position, Parcel, RestoreFree, RemoveFree, Payment, Rate, Tally, Loan, Check, Carry, Stream, AssetPart, Limit. `Checkpoint` holds about 25 lengths (truncation marks for every journal) plus the undo length.
- `ExecutionMemory`:
  - blocked, payment_match, payment, returning, changes, candidates, cursors;
  - **machine: laws::RuleMachine**, purpose totals, watches;
  - **agenda: calendar::Agenda**, checks (last statement check per position), unsolved;
  - progress per stream (`through`, `missed`), undo, controls;
  - occurrences: HashMap<(site, day), instance>, solutions (inference results).
- `Fold { control, book, selected: Selection, state }`.
- `oriented()`: a negative quantity flips from and to (except in an exchange).
- **Intraday order, `event_phase`**: Split = 0; Opening and Price = 1; Pending transfers = 2; Settle, Void and Returned = 3; ordinary = 4; Installment = 5; Waive = 6; Assert = 7. `event_order` = (day, phase, file, span.start). **The order within a day is a fixed phase lattice, then source position.**
- `evaluate(book, at)` = prepare, then execute(merge_events(program, projected)), monitor, report_overdue, freeze. Forecast overlays come in through `EventProgram` and are merged lazily.
- `inventory_before_controlled` re-folds up to an anchor to read inventory for dynamic quantities. **A refold per query is a quadratic risk.**

## ledger.rs, part 3 (lines 2200–3350): initialize, continuation, advance, event dispatch

- `initialize_controlled`:
  - The Run is built with capacity hints.
  - The purpose Totals are allocated only if budgets exist or an expression reads totals.
  - `watch::History::compile`, `Controls::new` (settle, void and return controls over the sources), `compounds`.
  - **Price events are pre-scanned into `rates` before the fold.** This is the one place where a later quote is visible.
  - The `calendar::Agenda` is compiled with deadline days.
- `prepare_reserved`: initialize, then `inference::resolve_with_controls_controlled` (the hole solver over the whole book). If solved, `solutions` and a ResolvedProgram replace events. `remember_unknowns` marks the positions touched by unsolved holes as `unsolved` (so later assertions can be reported against them).
- `bind_occurrence(header site, day)` memoizes the SourceInstance; its anchor is blake3(header anchor, epoch day). `source_event()` canonicalizes an event's SourceUse (Projected, Compiled, Bound, Instance, Part leaf, …) into a stable instance identity. **There is a lot of machinery for one concept: the identity of an occurrence = (template, day, part).**
- **`Continuation`**: an immutable historical prefix plus a reusable transactional branch. `with_movement(trial)` applies a current-day trial, judges the suffix and rewinds (used by "can I afford X today" and goals). `with_events(additional)` falls back to a full re-evaluation if the overlay touches the prefix (day ≤ through, a Price, a budget start, or changed controls). Otherwise it executes the suffix and rewinds to the mark. **This is checkpoint-and-rewind speculation.**
- `execute()` interleaves the event stream with `Observations` checkpoints: planned movements are materialized from the live Run (`observations.materialize(run)`), which is how forecasts read state.
- `advance_open`: for each event: `close_through(day)` (period closings and laws at day boundaries), sample watches, then a **group by (day, cause|anchor)** (a compound's derived children with its header). A group is atomic: on a fault, `rollback(mark)` and push a diagnostic. **An invalid group is rejected without poisoning the rest; the diagnostic carries the fault.**
- `rate()` inserts a quote with undo and invalidates purpose totals.
- `arrival_tie`: a tie to the owner or to a member of the owner's household clears to 0.
- `place_position` is BTreeMap get-or-insert.
- `land()`: a positive (or, for debt, negative) arrival at a claim place makes a Claim (ClaimSource from the event), otherwise a parcel push. `add_claim` puts the claim parcel at its initial place with basis = the converted amount if receivable.
- **`event()` dispatch** over Action:
  - Opening is a loan start (if the target is a loan contract) or an opening; Acquire is an opening;
  - Compound and ClaimItems go to `compound`; Transfer and Exchange are a Pending Payment or `post_controlled`;
  - Price goes to rate; Assert, Claim; Measure is a Measured posting (no inventory);
  - Settle, Void and Returned go to `lifecycle`; Keep and Installment go to `keep`; Split goes to `split`; Waive of a `^code` is a write-off; Change, End and Waive are otherwise no-ops.
- `computed_event` fills ComputedAmount slots (quantity, received, basis) by evaluating expressions **against live state**. `inventory()` = balance and available (balance minus a negative plain part).
- `compound_reading`: binds the flow with inventory, all_unit, expression and hole solutions. The contract header rotates first. Exchange cost = the sum of spending-purpose outgoing legs in the exchange (an economic cost attributed to the exchange, e.g. fees into basis).

## ledger.rs, part 4 (lines 3350–4500): compound posting, opening, relief, post, claims, lifecycle, keep

- Compound: payment legs and recipient support are grouped so a payment matched against open claims of a party is reduced per leg (`match_payment`, `reduce_payment`). ClaimItems become per-item `claim()`s.
- `opening`: the basis comes from an explicit basis (must be in base currency, ≥ 0), or 0 for debt, or the **observed market value** (a missing price is diagnosed; the basis is then unknown, never invented). Assets go to `acquire_asset`.
- `opening_with_basis`: a negative non-debt opening relieves first; a shortfall in base currency is `borrow_plain` (a negative plain parcel, an overdraft). A delivered quantity lands as a parcel, made "plain" if the basis equals face in base currency with no tie. Debt places carry negative plain value.
- **`relief(position, amount, event, spender)`, the lot selection:**
  - Selector override: `fifo|lifo|hifo|prorata|exact`, or a constraint given as year, acquisition day or code.
  - Candidates = linked-list walk filtered by the selector, sign and tie (restricted money: a parcel tied to an entity is spendable only by that spender, or if `permits_spend`).
  - For a claim place, candidates naming the payment's codes are preferred.
  - HIFO requires known basis.
  - **"colour"** ranks: 0 = own tie spender, 1 = permitted tie, 2 = untied, 3 = other.
  - Exact policy groups candidates by source group and prefers a group whose whole equals the amount.
  - Sort: colour, exact match, policy order (acquired asc/desc, cost_order), origin.
  - Take per colour group: ProRata uses `Shares` (exact proportional allocation with remainder distribution); otherwise greedy. The basis per take is a proportional share via `Shares`. Not covered gives Insufficient.
  - **This is O(n log n) per relief, with a sort per relief, a linked-list walk, and a HashMap.**
- `consume` subtracts takes (removing zeroed parcels); `consume_motion` also records `Settlement`s for claim parcels.
- `post_controlled`: tracked postings (with settle, void or return controls) get a Payment record. `post()`: source_event, then oriented, then motion (custody), then **`post_movement`, then `rules(event, movement)`** (laws fire after each posting).
- `post_movement`: `capital_asset` hooks (pre_disposal, sell_asset, capitalize_asset); `move_inventory` does the real work (in another part of the file); an inventory `Mark` before.
- `amount_detail`: a posting stores only `primary`; a MotionDetail side table is used only when the counterpart differs, the basis is unknown, or the gain is unknown. This is a compact row with a cold side table.
- `posting()` resolves PostingCause from the payment, control and reversal context.
- `observed_value`: "Pricing is observational: a missing quote is diagnosed and remains unknown. It cannot erase an accepted native quantity."
- `write_off(^code)`: relieves all claims with that code. Nothing found is UnknownName; all already zero is a warning.
- `claim(e)`: an opening claim is `add_claim`; otherwise post a Claim motion.
- `pay_claims`: a payment between an owned and a non-owned party relieves the open claim position `Place::Claim{owner, party, incoming}` (auto-settlement of invoices by party plus unit, by relief policy (Exact for claims), codes preferred).
- `lifecycle(settle|void|return)`: `controls.early(e)` handles returns before the source; `Payment::apply` emits a posting or voids; `post_payment`; `return_derivations` undoes derived effects. Errors: "only a deferred payment can be settled or voided", "this code does not name an earlier successful payment".
- `keep(e)` (a contract occurrence kept): resolve the stream, check the loan schedule, `resolve_stream`, push Kept, then post the occurrence body.

## ledger.rs, part 5 (lines 4500–5050, then tests to 6722)

- `keep` continued:
  - the occurrence direction comes from `stream.header.incoming`; the purpose and object come from the stream header; the payee is the party;
  - `active_at(contract)`: a waived or ended contract is rejected;
  - `covers` defaults to the stream's recognized period;
  - an `OccurrenceReading` carries the inputs, a factor (`stream_factor` = escalation or scaling) and omitted inputs;
  - the amount is Computed(expr) or `stream_amount(stream, due)`;
  - **Standing(bought)**: a standing buy (DCA) converts at the due-day quote into an Exchange;
  - **Loans**: the expected payment (interest, principal) comes from the LoanSchedule. The interest posts with purpose `interest` to the party; the principal posts to the contract, which is a debt position.
  - After posting, `contract_rules`.
- `split(e, ratio)` (a stock split): every position in that unit is scaled by an exact ratio through `allocation::cut` and `Exact::quantized_ratio`. Exact residual tracking; it refuses when precision would zero a nonzero lot.
- `resolve_stream(promise, due, found, kept)`: advances the stream's adjudication frontier. Each occurrence in (through, due] not kept counts as missed. **For an incoming stream with a deadline, a missed occurrence becomes a generated Claim** (`claim_missed`: anchor = blake3(contract anchor, due), ClaimOrigin::Generated{stream, recognized: due}, debtor = party, codes = the contract name). That is the receivable for rent not paid.
- `monitor()` (at the end of the fold): per stream, missed occurrences up to `at`, net of converted claims and kept ones, give a `Missed` warning "X has N missed occurrences since D".
- `annuity(P, r, n)` = P·r / (1 − (1+r)^−n) by exponentiation by squaring in Decimal; with r = 0 it is P/n.
- The tests (5050–6722) check **continuation equivalence**: a branch with `with_events` equals a full replay, observable as JSON over everything. A tape test covers history prefixes.

### Surface syntax seen in the tests (checkpoint language)

```
commodity ZZZ : security
  precision 0
account broker : brokerage
entity ann
2025-12-31 ZZZ = 1 USD                         # price
opening 2026-01-01
  broker 3 ZZZ basis 30 USD since 2025-01-01   # lot with basis and acquired date
2026-01-02 ann owes me 3 ZZZ ^invoice          # claim with code
2026-01-10 ZZZ split 1 for 2                   # stock split
law wash
  on gain
  when gain < empty
  carry -gain to amount.unit within 30d        # wash sale as a law
contract rent with landlord
  10 USD monthly on 1 from checking
  from 2026-01-01
contract loan with lender
  loan 300 USD on 2026-01-01 at 12% over 3m
  monthly on 1 from checking
law month
  each month
  count total(out, month) as spent
2026-01-01 loan                                # keep a contract occurrence
2026-01-02 me owes vendor 100 USD ^bill
2026-01-03 checking -> vendor (100 USD) ^check # (amount) = pending
2026-02-02 ^check settled 40 USD               # partial settle
2026-02-03 broker -> 14 ABC                    # compound with legs
  -> one 4 ABC
  -> two 10 ABC
2026-02-04 checking <- client 20 USD
2026-02-05 ^check returned
2026-02-10 broker 5 ABC -> checking @ 5 USD    # sell at price
2026-02-15 checking -> broker 2 ABC @ 5 USD    # buy
contract rent with tenant
  100 USD monthly on 1 into checking
  from 2026-01-01
  grace 60d
  due 1d
entity fund : envelope                         # envelope = entity with custody via
  via savings
2026-01-02 checking -> savings 200 USD for fund   # tie (restricted money)
2026-01-04 fund -> vendor 100 USD ^pay
2026-01-02 euros <- client ? EUR ^eur          # hole
2026-01-03 euros = 25 EUR                      # balance assertion
2026-01-20 me <- client 100 USD ^payment       # split receipt
  -> checking 60 USD
  -> vendor 40 USD #fees
```

## ledger/laws.rs (4632 lines), part 1 (lines 1–1200): the rule machine

- An `Occasion { at: Other | Motion(Place) | Purpose(Focus{purpose, object, owner, covers}), event, anchor, gain, realized, amount, depth }` is the input of a law invocation. The owner is resolved per occasion kind.
- `RuleFrame { binding (governance::Binding: rule, subject, from, until), input, occurrence, asset_part, terminal, phase: Current | Deadline | InventoryBefore, resume: Option<Arc<Subscription>> }`.
- **`Subscription`**: a suspended constraint (a check whose truth depends on future window reads). It carries the frame, event, step, locals, signature, inputs, period, `Reporting` (Ready, Window(from, until), Active: report once per failing window or episode), guards and reads (purpose windows). `fingerprint` and `equivalent` dedupe re-subscriptions. **Constraints are re-evaluated when their read windows change ("reach")**, a demand-driven re-check.
- `Check { test: Expression | Budget(u32), read_period, otherwise (else-chain range), warning, message }`.
- `RuleMachine { tasks: Vec<RuleTask{Flush | Law(frame) | Post{event, depth}}>, events: Vec<MachineEvent{event, parent: Lineage{parent, law}, before, motion}>, locals, made, fresh, before }`, with arenas reused across fires.
- **`fire(event, gain, selection: Flow | Reached | Contract | Timed)`**: an explicit stack machine.
  - Laws run; derived events (`made`) are queued as fresh.
  - A **Flush barrier** posts offspring in source order: descendants before siblings.
  - **Cycle rule**: a law may not derive from its own lineage, and depth ≤ 8. Otherwise `Code::Cycle` "derived flow lineage repeats a law or exceeds eight generations".
  - Derived postings go through `post_movement` and queue their own rules.
- `queue_rules` order (pushed reversed, so it runs): Out (leave), Gain (each realized slice), In (arrive), Post (touch: also projected per **purpose recognition pieces** to purpose and object bindings), Spend (per spent tie subject), Always.
- `queue_trigger`: bindings by `(trigger, place label)` and `(trigger, owner)`, deduped and sorted. Internal moves within the subject are skipped for In, Out and Post. Global (subject = 0) Post laws are deduped per (rule, subject) and window-overlap filtered.
- `queue_binding`: a global binding's subject becomes the owner (for purpose or budget laws) or the **household** (`governance.household(owner, day)`). An Out trigger reads `InventoryBefore`.
- **`permits_spend(subject, event)`**: a permission is the same Spend-law program run as a **Probe in a nested transaction, then rewound**. It is permitted iff no error diagnostic and no Penalty effect. ("No second expression evaluator or grant-specific policy exists.") Restricted funds and grants are a deontic check by speculation.
- `deadline_day(binding, expr)` evaluates a deadline expression at the binding start. `expression_quantity` and `occurrence_quantity` evaluate with Context, InputContext (contract inputs, missing input gives Omitted) and temporal origin.

## laws.rs, part 2 (lines 1200–2350): apply_rule, checks, effects, tallies, Context

- `apply_rule` is an **interpreter over the flat instruction list**, with a `next` program counter and `end`. On resume, it re-checks the captured guards, then jumps to the subscribed check step.
- **Check**:
  - Evaluated with `CheckRead` recording window reads.
  - On Commit with window reads, the check is **subscribed** (re-fired when a window's totals can change: `next_check` uses `totals.next_window`).
  - Limit reads are recorded in `run.limits[(step, subject, window from)]` (headroom reporting).
  - Pass: skip to the end of `otherwise`. Fail with an `otherwise` chain: fall into it (a reparation chain). Fail without one: a diagnostic, `Code::OverBudget` for a native budget, else `Code::Law`, with the message "`name: expr is false (amount, gain)`" or "counted X against allowance Y, over by Z".
  - Relaxed mode or a waived event makes it a warning. An error severity sets `blocked`, which is what vetoes trials.
- `When{test, unless}` is a guard; a false guard ends the law. `Let` binds a local (recorded to watches).
- **Count** (a tally contribution):
  - The quantity is converted to base at the event day.
  - `Measure::covered(covers)` is recognized per calendar year with AccrualRounded (spreading a `covers` period across years).
  - `add_tally(TallyKey{owner, year, line, scope})`, mirrored to the household for account, asset and gauge subjects.
  - An `Effect::Count` is pushed with anchor = blake3(rule, input anchor, place, subject, step, year).
- **Owe** (an obligation from law):
  - The quantity is rounded and the due date evaluated (it must be a date).
  - A penalty also emits an Information diagnostic ("owed" or "would be owed" when waived).
  - The `Effect{kind: Owe|Penalty, to, due, purpose = rule name}` has day = the recognized day (covers.0).
- **Derive** (a derived flow, the `also` lines): skipped on a reversal (returns reverse what was actually derived). The endpoints come from context; in an occurrence only the roles the book owns are kept. Anchor = hash(rule, input, place, step). Purpose and object are inherited from the occasion or written. The cause is set; it is pushed to `made`.
- **Consume** (asset component consumption, i.e. depreciation): requires an asset_part occasion.
- **Carry** (wash-sale loss carry): requires a realized parcel loss; it goes through `carry_loss` within a span.
- `BudgetReader`, and **`Context`**, the expression environment:
  - book, run, totals (purpose::Totals cache), inventory Read (with undo, for an InventoryBefore view);
  - motion, asset_part, event, frame, BudgetFrame, locals, depth, history (watches), captured values, read_start (temporal origin), checking.
  - `budget()`: passes = counted ≤ limit. The observed total comes from `purpose::Totals` over Window{Target::Purpose{owner, purpose}, from, until, AccrualRounded}. The carry (rollover) uses a cursor over prior segments.

## laws.rs, part 3 (lines 2350–3500): Context name resolution, totals, parameters, next_change

- **Context names** (`ContextName`, with availability per EvaluationSite: Budget, Deadline, OrdinarySource, Law(trigger)):
  - Amount (checked against the subject's declared commodity: a loan principal unit or an account's `holds`), Gain, Basis, Proceeds (from the realized slice), Held (since held_since);
  - Remaining (an entity's tied money, converted), Year, Month, Payee, Flow, Description, Balance, From, To, Subject, Owner, Purpose, Date.
  - **An unknown amount is the value `UnknownAmount(unit)`, not an error, so laws propagate unknowns.**
- `endpoint(DerivedEnd)`: `self`, `owner`, `from`, `to`, a property naming a role, or a bound name. In an occurrence, the owner, subject and members map to the occurrence's holding.
- Property access is dated: `property_at(subject, name, day)` gives typed_property (`in_dimension` from the slot range). Asset `cost` and `basis` sum over the asset parts. `in-service`.
- `field()`: on a Place (owner, kind, balance, basis); on names via `schema::named_field` (Inventory{basis, debt}, Owner, Kind, Age (from `born`), Parts, Property). `Date.year` and `.month`.
- **`next_change(text, role, after)`**: computes **the next day an expression's value can change**:
  - parameter version days;
  - residence boundaries;
  - date, day or today gives tomorrow; month gives the next month start; year gives the next Jan 1;
  - property segment ends (recursively through property expressions);
  - age gives tomorrow.

  `observe_cut` records the minimum into `CheckRead.next`. **This is how a subscribed check knows when to wake: a hand-built change-point analysis (an FRP "next event time") of expressions.**
- `parameter_value`: the date comes from `covers.0` or the event day; the keys are names; `row_at(day, keys)`. Missing gives "`name[day]`" Unknown. Scalar, schedule or expression values, then `in_dimension`.
- `open(code)`: the sum of open claims carrying the code, scoped by ownership share to the owner, converted to the owner's `currency`.
- **`total(target, window, [kind], [recognition])`**:
  - targets: purpose, In(subject), Out(subject), InKind, OutKind, Gain;
  - windows: week, month, year, ever (anchored at covers.0 for period-end and focus);
  - recognition: default, or AccrualRounded for budgets.
  - Window reads are recorded for subscriptions. It reads `purpose::Totals::read_through` (a cache) or `purpose::total`.
- `residence(entity, systems, window)`: a bool now, or `governance::residence_days` within month, year or ever. **The physical-presence-day count lives here.**

## laws.rs, part 4 (lines 3500–4632): builtins, InputContext, watches

- **Builtins**:
  - `stock(account, unit)`: inventory, refused if any prior posting has an unknown quantity;
  - `straight-line(cost, life, service, month|year, [mid-month])`: depreciation over covers;
  - `peak`, `low`, `days`: temporal, needing a law history (watch);
  - `open(code)`, `total(...)`, `tally(line, [year])`, `date(y, m, d)`, `min`, `max`, `abs`, `floor`, `ceil`;
  - `value(x, UNIT)`: conversion at the day, quantized;
  - **`progressive(schedule_param, income)`**: bracket tax via Schedule.
- Lookup order for a bare name: lexical locals, then context names, then dotted fields, then a subject property at the day, then **a tally line for (owner, name, year)** (tallies are readable as bare names), then a parameter in scope, then a constant.
- `matches`: Place against a kind, or a flow against a `^code`.
- `InputContext`: contract-occurrence inputs bound per AST node. A missing input is recorded as omitted, giving `MissingInput`, and the dependent leg is omitted.
- **Watches** (`crate::watch`): temporal reads (peak, low, days over windows) are sampled at clock ticks, dates and `next_watch_change` cut days. A history column per (site, owner, step), recorded under `Mutex` state. `sample_watches_through` walks change points. **This is a discrete-event simulation of behaviors, sampled only at change points.**
- Tests: subscription phases, kind arguments, **budget carry** (closed-kind allowances, recurrence borrowing historical prefixes, foreign allowance with quotes, parameter-row scope, last calendar segment, ordered overflow).

**laws.rs assessment.** The law engine is a hand-made interpreter with:
1. an explicit task stack and flush barriers (derivation order);
2. subscriptions with hand-computed change points (`next_change`) for constraints over windows;
3. permission by speculative rewind;
4. a separate watch system for temporal aggregates;
5. three contexts (Context, InputContext, BudgetReader).

All of this reconstructs, imperatively, what a **stratified dataflow over time-indexed streams** gives by construction: laws are functions of (event, state-at-day), constraints are predicates over window aggregates, and the "when to re-check" is the change-point set of the inputs.

## ledger/purpose.rs (962 lines): memoized window totals

- `Target`: Purpose{owner, purpose} (with is_a descendants), In(subject), Out(subject), InKind{owner, kind}, OutKind{owner, kind}, Gain. `Window { target, policy: Recognition (Cash | Accrual | AccrualRounded), from, until }`.
- `project(fact)`: a Purpose target uses `recognition::project`, which gives **Pieces** (owner, purpose, object, measure, sign) coalesced. Physical targets use the posting's measure at an end, with In and Out excluding internal moves (`within_subject`).
- `Measure { occurred, quantity, support: On(day) | Over{from, until} }` is recognized into a window by `recognize_with` (an accrual spreads `covers` across days with rounding; cash is on the occurred day). FX conversion happens at the day.
- **`Exact` accumulator**: an i128 sum at a common scale with an absolute bound, proving the addition order is exact (otherwise it falls back to an ordered Decimal read). This is a trick to keep incremental sums order-independent.
- **`Totals(Mutex<Cache>)`**: a cache of `Reading { through: Cursor (journal frontier), exact, observed, latest_fx, until, pending, active: SmallVec<[Fact;16]> }` per Window. Readings are advanced incrementally from the cursor; facts whose support extends past `until` stay `active`. Prefix maps are `Arc<BTreeMap>`, sealed per branch. There is an undo log with rollback, `invalidate(day)` on new FX quotes, and a **carry cache** for budget rollovers (CarryKey (budget, owner, start) → cumulative rows).
- `next_window` gives the next day a subscribed check can change.
- An unknown amount inside a window gives `Err(Inference)`, but `observed` tracks whether the window saw anything.

**Assessment:** about 1000 lines of a hand-built incremental view (Mutex, Arc, BTreeMap, undo) to answer "sum of a purpose over a window". In v6 this is **a prefix sum over a time-sorted fact column, per (owner, purpose-subtree)**: Σ over [from, until] = P[until] − P[from−1]. Accrual spreads are a second prefix sum of rates (a difference array: +r at start, −r at end+1, double-integrated), which makes it exact and O(1) per query after an O(n) scan. Purpose subtrees are pre-order ranges, so a subtree total is a range over a purpose-sorted index. No mutex, no cache invalidation.

## ledger/loans.rs (766 lines): compiled loan schedules

- Loan schedules are **compiled at Book time** (CSR `entries` + `offsets` per contract). Four streams are merged in (day, rank) order:
  - Reset days (`LoanReset::days`, an index parameter row giving the ACTUS RR clamp; a missing index gives a `Halt` entry);
  - Rate changes (segments of property `at`);
  - Pay(ordinal) on the scheduled days;
  - authored inputs: `Written(amount)` keeps a contract occurrence with an amount; `Prepay(amount)` is a movement into the loan contract.
- `prepay`: recast reprices the payment (ANN). Otherwise it **shortens** (the limit becomes the number of payments needed; NAM-like).
- A written amount above the normative payment is excess principal (a prepay); a short payment does not rewrite the schedule.
- `LoanEntry { day, kind: Pay(n)|Prepay|Rate|Halt, interest, principal, remaining, state }` is 96 bytes.
- `begin_loan`: Reconstructed (the opening balance from the schedule at the first observation), Written opening, or Advance (origination posts the principal from the contract to the holding).
- `ContractAction::resolve` maps a keep to the occurrence with the nearest due within grace (Ambiguous or Outside are errors).

**Note:** the schedule is a pure function of the terms and the authored inputs, and it is precomputable. **This is the right model** (an ACTUS STF/POF fold); v6 should keep it as an unfold of the contract term.

## ledger/transition.rs (574 lines): `move_inventory`, the physical transition

Guards:
- assets cannot be cash endpoints (use `of ASSET`);
- a gauge takes observations, not flows;
- a **measure** unit cannot be transferred;
- the same place with equal amounts posts but moves nothing;
- an ended account or owner is an error.

**Boolean semantics soup** (this is what v6 must replace with types):
- `growth` = from the special name `market` into owned (unrealized appreciation enters at zero basis); `loss` = owned to `market`.
- `unbased` = growth, or the target property `basis zero`. `deferred` and `target_deferred` = the property `deferred` (e.g. retirement accounts: moves between deferred accounts do not realize).
- `stays` = loss, or both owned by the same owner and not into debt.
- **`realizes` = from_owned && !source_debt && !loss && !(deferred && target_deferred) && (exchange || deferred || !stays)**: a disposal realizes gain when value leaves the owner, in an exchange, or out of a deferred account.
- `purchase` = an exchange whose outgoing unit is base.

Steps:
1. **Basis** = relief basis (plus a base-currency shortfall), or the observed value for debt or for incoming from outside.
2. **Proceeds** = the outgoing value for a purchase or buy, else the incoming value in base. The exchange cost (fees) is deducted from proceeds (and added to the basis on a purchase).
3. `realize(...)` produces Realizations per take (gain = proceeds share − basis).
4. **Spent ties** are accumulated (restricted money spent), which triggers Spend laws.
5. Departure: consume the takes; a shortfall becomes `borrow_plain` (an Insufficient diagnostic if not base); a loss rebases.
6. Arrival:
   - Into debt: relieve the debt parcels (pay down), the excess becoming a credit parcel.
   - Otherwise deliver the slices, **carrying lot identity** (acquired, held_since, origin, provenance, tie) unless realized or stated basis.
   - A plain base-currency arrival with face basis becomes plain cash.
   - **Arrival from a `restricted` source (is_a restricted, or property) ties the money to the source**: grant money!
7. **An exchange records an implied rate** (`rate(out_unit, in_unit, day, price)`), so prices are learned from trades.
8. `match_pending_carries` (wash-sale replacement shares).
9. The posting row has basis and gain; Issued claims; then `pay_claims` settles open claims with the counterparty.

## ledger/payment.rs (514 lines): the payment lifecycle state machine

- `Payment::apply(control)` transitions:
  - Void is allowed only if nothing is settled.
  - Settle(amount ≤ remaining) posts a proportional portion of the original amounts (Shares over the budget, so repeated partials sum exactly).
  - Returned (a full return, with no amount): a posted payment becomes Returned with a reversed posting (from and to swapped, `reversal`); a deferred payment reverses the settled part and restores the remaining.
  - **A return dated on or before the posted source voids it**: "Reference actual flows returned on/before their own day never happened."
  - Errors: ReturnAmount, Unit, Settled (void after settle), Voided, Remainder, SettledAgain, Unsettled, Repeated, PostedControl.
- `Controls`: settle, void and return events indexed by code; `early` (returns before the source); `posted_codes` (to tell wrong-kind from unknown code); `matches_additional` (continuation validity).
- **This is exactly the notebook's "a check uncashed is a 'maybe', not 'now'", modelled as a deferred state.** It is also confirmed-direction's settlement instruments as state machines (issued, presented, settled, returned). v6: a payment is a typestate `Pending<q> → Settled<q₁> + Pending<q−q₁> → Returned`, a monoid of partial settlements. A pending payment is money in the **`maybe` modality**.

## ledger/calendar.rs (446 lines): the agenda of timed work

- `Agenda`: a compiled, sorted `Arc<[Deadline]>` with a cursor `next` (rewinding only moves the cursor), plus `reaching` (subscribed checks keyed by ReachKey: day, step, subject, owner, order) and `groups` for dedup.
- Deadline kinds:
  - LoanOpening (a reconstructed loan at the first observation);
  - Law{window, binding} for timed laws: `on DATE`, `by EXPR` (deadline evaluated at compile), `each month` (month end, window = month), `each year` (Dec 31 or the fiscal `closing` day after the year);
  - Budget segments per owner;
  - Missed{promise, due} for incoming streams with a deadline.
- **Time origin**: `from` = the min of the first non-opening event day, residence boundaries and term segment starts. Timed laws run only from there up to `at`. **The book's own first observation starts time, and `at` (the evaluation day) ends it.**
- `close_through(day)`: interleaves due subscriptions (`reaching`) and agenda deadlines in calendar order; each runs in a checkpoint and rolls back on fault.
- `occasion(binding, window, day)` is a synthetic `Keep` event with `period_end = true` and `covers = window`; its anchor = hash(rule, subject, window).

## ledger/fulfillment.rs (377 lines) and reconciliation.rs (268 lines)

- **Fulfillment**: in a compound receipt from an outside party, "recipient support" groups legs by (source group, party, unit, owner), so payment legs relieve that party's open claims **only for the realized amounts** (posted, not an exchange, known). `match_payment` gives the remaining payable against claims. This is complex bookkeeping for "a payment from X settles X's invoices, FIFO or by code".
- **Statements** (balance assertions `ACCOUNT = AMOUNT`): Statement { day, account, expected, actual, difference, previous, disposition: Matched | Refused | Unchecked | Adjusted{counter} }.
  - If an earlier flow has an **unresolved hole**, the assertion is `Unchecked`, with an Information note "statement not checked: an earlier flow has an unresolved amount". **Open-world: absence of knowledge stops the check rather than producing a false error.**
  - `Gap::Via(counter)` (`!` / `via`) **authorizes an adjustment posting** to the counter account. `Gap::Unexplained` gives an Information "accepted unexplained gap". Otherwise Refused, with a diagnostic listing the postings since the previous statement and the **new vs total difference** (a carried difference is not re-reported). Loan disagreement is checked separately.
  - A gauge assertion simply sets the gauge value (an observation series).
- `rebase(position, amount)`: add basis (a revaluation) proportionally across lots (Shares); a plain parcel loses its plain status.

## ledger/program.rs (323 lines) and carry.rs (320 lines)

- `EventProgram` overlays are borrowed `&[Event]` or a `Projection { after, first, events: Iterator<Event>, observations }`. Planned events must come after `after`, be Planned, and be Transfer or Installment.
- **`ScheduledEvents::materialize(run)`**: a producer that reads the live fold (e.g. a sweep that moves a balance). `Observations::observe(run, day)` at checkpoints lets the forecast sample state. **This is how forecasts compute "what if" sweeps and goals: a coroutine-like producer interleaved with the fold.**
- `Selection`: a borrowed subset (prefix, or explicit ids) of the Book's events. `observation_start` is the first observation-establishing event.
- **Wash-sale carry** (`carry` in a law, `on gain when gain < 0`):
  - A loss slice becomes `PendingCarry { owner, unit, sold, held_since, within, quantity, amount, from (origin lot), law, cause }`.
  - `match_carry` finds replacement acquisitions (same owner and unit, a different origin, not already matched, within ±window, newest first). It adds a proportional loss to their basis, `held_since = min(old, sold lot's)`, and marks `KnownMatched`.
  - Unmatched remainder waits for future acquisitions (`match_pending_carries` on arrival) and expires after the window.
  - Records `BasisAdjustment`.
  - **The §1091 wash-sale mechanics, written as a law-triggered effect.**

## ledger/assets.rs (324 lines) and amount.rs (285 lines)

- **Physical assets** (a house, a car) are a commodity whose own unit is the asset symbol, quantity 1, in a position `Place::Account(asset)`. `AssetPart { asset, source, kind: Acquisition | Improvement, recorded, acquired, cost, basis }`.
  - A **capital purpose flow `of ASSET`** (purpose root `capital`, object = the asset) capitalizes cost: an improvement adds basis, the first flow acquires.
  - `sell_asset` relieves the unit, realizes and records a rate (asset → base = proceeds).
  - `consume_asset_part`: depreciation consumes the part's basis (bounded by its remaining basis).
  - `pre_disposal` runs the consumption laws through the disposal day (terminal), giving a partial-period depreciation.
- **Known vs unknown amounts**: `Amount = Known(Q) | Unknown(unit)`, where an unknown keeps its unit. `Amounts{outgoing, incoming}`, reversed for returns. A posting stores `primary` plus an optional `MotionDetail` (counterpart Same | Known | Unknown{end, unit}, basis knowledge ×2, gain_known). Sizes: **Posting 172 bytes**, Lot 76, ParcelMetadata 2.

## ledger: claim_metadata.rs, completed.rs, returns.rs (and the remaining small files)

- `report_overdue`: open receivable claims with `due ≤ at` are grouped by (position, provenance, origin, acquired, held_since, tie, wash, carriage), giving the warning "**X still owes N UNIT, D days past its due day**". `ClaimTerms { payee, due, from, location }` are reconstructed from the source template or the generated stream.
- `CachedExecution`/`Completed`: the session keeps the completed fold's memory and two checkpoints (open, before today's closing laws; closed). A forecast continuation reuses it if it is **compatible**: same revision hash, same start, no planned events in the prefix, controls, rates, solutions, unsolved and agenda prefix equal, same prepared diagnostics. Otherwise it re-prepares. This is about 150 lines to answer "can I reuse the prefix state?".
- `returns.rs`: a return of a payment also **reverses the law-derived flows** caused by the original posting (walking the derived-parent chain), rather than re-evaluating the laws.
- Not separately noted (read, small): holdings.rs (holdings iterator), inventory.rs (Mark/Before for the InventoryBefore read via the undo log), motion_history.rs, realization.rs (`realize`: gain per take = proceeds share − basis), reconciliation/loan.rs (a statement against a loan schedule), laws/dependencies.rs (`Inputs::check` proves which locals and period a check depends on, for the subscription fingerprint).

## forecast.rs (915 lines) and forecast/projection.rs (350): the forecast model

- **`streams(book, run)`: recurring-habit inference.** Group historical motions by (from, to, payee, out unit, in unit). Need at least 3. Take the median gap; snap the cadence to 7, 14, 30 (monthly), 91 (quarterly) or 365 days within 15%. Reject if the gap deviation exceeds interval/10, or if the last occurrence is more than 1.5 intervals ago. Reject if the place is now empty and nothing else has touched it recently. The steady side (lower median-absolute-deviation spread) gives the amount (median); the other side follows proportionally. The landing day is the median day of month. Output: `Stream { from, to, unit, interval, median, last, cadence, landing, template: Event }`.
- **`Spec { until, paths=128, seed, infer=true, scenarios: Vec<Source>, owner }`**. Scenarios are **source overlays** (files replaced by path), recompiled.
- Algorithm:
  1. Band dates are month ends from `at` to `until` (≤ 100 years).
  2. Contract program = `schedule::program` (installments).
  3. **ONE deterministic continuation fold** over the contracts plus `Habits` (a ScheduledEvents BinaryHeap of inferred streams, materialized live; `coverage::habit` skips a habit already covered by a contract; slow or debt rooms cap the amount at the available balance), observing liquid and worth per date.
  4. Obligations (law `Owe` effects) due before each date reduce `committed`.
  5. **Stochastic part**: `Variable::history`: per **top-level spending category** (purpose subtree under `spending`), monthly recognized totals over the full history (≥3 months), excluding habit streams, generated claims and contract-covered pieces. Each path draws **one month per category, iid, uniformly (xorshift)**, scaled by days/month-days: a block-of-one bootstrap. `spent[path]` accumulates. Parallel (rayon) above 1024 paths.
  6. **Bands**: values = committed − spent[p]; low = p10, median = p50, high = p90, with mean and deviation via **`wide::f64x4` SIMD moments** (floats only for display).
- Valuation: liquid = cash-liquidity holdings (free of ties) plus non-loan debt; worth = all holdings. **A foreign unit's value grows by the property `grows X% yearly`, compounded monthly.** Prices are frozen at today's quote.
- **Assessment:** the stochastic model is spending-only and iid by month (no autocorrelation, no income uncertainty, no price paths). The deterministic fold runs once and the noise is subtracted afterwards, so **a constraint breach that depends on a path (overdraft, a budget) is not evaluated per path.** That is the gap v6's lane design closes: 64 paths per SIMD lane through the same fold.

## forecast/goals.rs (554 lines); coverage.rs and schedule.rs (skimmed)

- **Goals are entities** of kind `forecast-goal` or `forecast-fi-goal` (std library kinds) with properties:
  - `target` and `due`;
  - metric: liquid, worth, account (+ `account`), or invested (securities);
  - **FI goal**: target = Σ monthly `forecast-plan-line` entities × 12 / `withdrawal` fraction (the 4% rule).
- Per date: observed value, `first_observed` (first day reaching the target), coverage Deadline | OffGrid | Horizon | Cancelled | Unavailable(code), attained.
- **Per-path samples** for liquid goals: attained (now), ever_observed (a running OR over the path's history), evaluated. Hit vectors are `Vec<bool>` per goal × path. **v6: this is a u64 lane mask with popcount.**
- coverage.rs: a habit or piece is "covered" when a contract already schedules the same flow, so contracts beat inferred habits and there is no double counting.
- schedule.rs: `program(book, after, until, scope)` generates the planned `Installment` events of all contracts (streams × occurrence days, scoped by owner).

## budget.rs (412 lines): budget semantics

- Surface: `budget PURPOSE (ALLOWANCE) monthly|yearly [carries]`. The allowance is:
  - `Amount(Q)`;
  - `Share { rate, purpose }`, e.g. 10% of #income in the same segment;
  - `Expression` (may read `total(…, month)`, params, `quota[year]`).
- `terms: Temporal<BudgetTerms>`, so a budget changes over time (lex posterior).
- `segment(day)` is the period window, extended or cut where the period or carry terms change. `carry_start` is the start of the contiguous carrying run.
- **`read()`**: counted = purpose total (the purpose subtree, AccrualRounded) from the carry start (or segment start) to the segment end.
  - Carrying: **limit = Σ allowances of every segment since the carry start** (rollover: unspent allowance accumulates, overspend reduces), each converted at its segment end. Otherwise limit = this segment's allowance.
  - It returns `Comparison { counted, limit }`; passes iff counted ≤ limit. An overrun is a **warning** `OverBudget` "counted X against allowance Y, over by Z", once per window.
- `Plan::compile` proves an allowance expression is "closed" (it reads only week, month or year totals, params, constants, subject, owner, date, year, month), so carry rows can be cached. Its periods bitmask decides how far a new fact can reach.
- **Assessment:** a budget is "a limit on a window total of a purpose subtree, with optional rollover", i.e. a **constraint on an integral**. This is YNAB-like (envelope rollover) without the to-be-budgeted pool: **there is no "available to spend" invariant (income − Σ allowances) and no forward projection of the budget against the forecast.** v6's twist: budgets are constraints evaluated on the forecast lanes as well as the actuals, and "safe to spend" is the minimum future slack.

## query.rs (1575 lines) and query/*: the report API the web app and CLI consumed

- **`Query { view, target, target_namespace, from, until, at, pixels, value, owner, recognition }`**. `View` has 18 values: Balance, Register, Flow, Available, Budget, Limits, Tax, Lots, Parts, Gains, Claims, Agenda, Contracts, Why, Diagnostics, Timeline, Streams, Planning.
- **`Table { revision, title, columns, cells: Vec<Cell>, rows: Vec<Row{cells: Range<u32>, anchor, location}>, diagnostics }`**. This is a flat cell arena with row ranges, no per-row Vec. `Cell` is Text, Amount{value, unit}, Date, Number, Duration, Empty or Name{name, namespace} (a **linkable noun**: click to navigate). Money crosses to hosts as text. Every row links back to its source anchor and location, so the GUI can jump to the line.
- `pixels` lets the timeline downsample to screen width.
- `owner` scopes a view to one entity's share (`ownership::Scope`, fractional ownership).
- **View `Available` ("Available to spend"), columns Holding | Liquid in | Value | Cost | Net | Because:**
  1. "Money in hand": cash-liquidity holdings (by `liquidity` property), in a basket by unit, valued today.
  2. "Held for ENTITY": tied parcels (grants, envelopes) are reserved.
  3. "Pending DATE to X": the remaining outgoing of pending payments is reserved. An unknown pending amount makes the total unknown, with a diagnostic.
  4. Law obligations (`Owe` effects) due within 30 days are reserved, e.g. "estimated-tax to irs by D".
  5. Debts (claim rows) due within 30 days are reserved; receivables show as "Coming in: X by D".
  6. **= "Available to spend"**.
  7. **For every slow holding (liquidity Span, e.g. a 401k or brokerage) and owner share: a hypothetical withdrawal today**, moving the holding to the largest base-cash account, is run **through the law engine as a trial** (`Continuation::with_movement`). The difference in owed effects (baseline vs candidate, through the year's closing horizon) gives the **cost**, "driven by early-withdrawal 1000 USD, income-tax …". A blocking law (e.g. a restricted account) gives "blocked: …". Net = value − cost. The total row is "If everything were drawn today".
- **This is the notebook's "the ultimate aim of a journal is to tell you how much money is available to spend", plus "liquidity = hops", priced through the laws.** It is the single most valuable product insight in the checkpoint. **v6 must keep it: available = in hand − held − pending − obligations ≤ 30d; withdrawal cost = Δobligations under a trial.** In v6 a trial is a lane, so all draws are evaluated in one SIMD pass.
- **View `Planning` ("Spend / Keep")**: entities of kind `forecast-plan-line` with `lane` (income | spend | keep | match), `monthly`, an ordinary contract named `<line>/payment`, `policy` (fixed | emergency with `threshold`, or a `floor`), and `security` (where kept money is invested). **This is the forward budget: lanes are plan categories, with routing policies** (emergency fund up to a threshold, then invest).
- **View `Limits`** ("Limits in YEAR"), columns Who | Limit | Window | Counted | Cap | Room left | Used%: from `run.limits` (every check comparing a counted total against a cap, e.g. 401(k) deferral, IRA, HSA). **Headroom is a first-class report.**
- Other views: Balance (by holding, optionally valued), Register (postings with running balance), Flow (by purpose), Tax (tallies by line), Lots, Parts (asset components), Gains (realizations), Claims (open with due), Agenda (scheduled occurrences and their state), Contracts, **Why** (the provenance of a target), Diagnostics, Timeline (net worth over time, downsampled), Streams (inferred habits).

## recognition.rs (1158 lines): Cash vs Accrual, and purpose pieces

- `Recognition`: **Cash** (on the occurred or paid day), **Accrual** (exact pro rata over the covered days), **AccrualRounded** (prefix-rounded). `Measure { occurred, quantity, support: On(day) | Over{from, until} }`.
- **`allocated()`: exact day allocation by cumulative prefix rounding.** In integer minor units, `Allocation{quotient, remainder, days}.prefix(elapsed)` = round-half-even(total × elapsed / days). A window's share = prefix(until) − prefix(from). **Adjacent windows always sum to the total exactly** (there is a BigInt fallback). This is the right primitive for spreading (`covers`, prepaid, subscriptions, the notebook's "2025 purchase / 2026 stretches it") **and it is a prefix-sum formulation: SIMD and parallel friendly.**
- `Fact` is Posted(post), Claim(claim) or WrittenOff(i). `Piece { origin: Claim | Cash{post, claim} | Posting | Off, purpose, object, owner, measure, direction In|Out, change: Recognize | TakeBack, anchor, location }`. `project(fact) → Pieces`:
  - In accrual books an invoice (claim) recognizes the purpose when issued, and its later cash settlement does not double count.
  - In cash books the settlement recognizes it.
  - A write-off takes it back.
  - **The entity property `books accrual` selects the owner's recognition** (seen in the tests: `entity me\n  books accrual`).
  - `coalesce_occasions` merges pieces of the same occasion.
- `CountedAt` (= Place): Account(sym) or Claim{owner, party, incoming}. Claim tabs are positions keyed by (owner, counterparty, direction): **receivables and payables are per-counterparty positions.**

## inference.rs (819 lines): solving the `?` holes

- Operands are header slots (`Header(event, Main|Received)`) or parts (`Part(id)`) whose amount is `?`. They are **grouped by unit and solved per unit in parallel** (`crate::map`). Each unit is one exact linear system: incidence rows per position between balance assertions (`ACCOUNT = AMOUNT` statements), using `linear::solve_controlled`. An "opaque" position (one with relief or an exchange that is not linear) is excluded.
- A negative solution is the error "an inferred payment cannot be negative; reverse its arrow explicitly".
- `ResolvedProgram` overlays the solutions onto the authored events (Cow) without mutating the Book.
- This is **Ellerman's network view** (briefs §7.3): unknowns between assertions are determined iff they form a forest; otherwise the message is "underdetermined: state it or add an independent balance assertion; a cycle cannot choose its own amounts".

## The syntax crate (about 1,200 lines)

- **A lossless, flat syntax index.** `Node { span, indent, tokens: Range<u32>, parent: Option<NonZeroU32>, end (subtree end) }` per **line**, nested by indentation. `Lexeme { span, kind: Word | String | Punctuation }`, with text recovered from the source on demand. Siblings are skipped by `subtree_end` in one step. Printing is the original slice. `Issue { span, message }`.
- winnow handles the token parsers. `style.rs` is the formatter; `control.rs` has Cancellation, Control and Never (cooperative cancellation with `checkpoint()` everywhere).
- **This structure is good and should be kept**: the language is line- and indent-structured (beancount-like), so a flat CSR of lines with parent links is the whole CST.

## The remaining kernel modules (read at the level of structure and doc headers; mechanisms already characterized)

- **governance.rs**: "who a law governs". `Residence` = an additive interval union (`lives us/ca from … until …`). Membership is dated and single-valued (person → household). `Index { places: (Trigger, Sym) → bindings, owners: (Trigger, owner) → bindings, contracts, timed, … }`. `household(person, day)`. `residence_days(entity, systems, window)` gives physical-presence counts.
- **ownership.rs**: **static fractional title** `OwnerShare { owner, share: Ratio }` (joint accounts). `Scope { book, owner }` → `owns`, `quantity` (pro rata share of a holding) and `scoped`.
- **schema.rs**: kinds declare **slots** (`has NAME RANGE [optional] [one of …]`, cardinality including repeating, weights); "inherited slots can be narrowed but never widened" (**a subtyping rule: covariant refinement of slot ranges**). `Range` is Kinds | Literals | Dimension | … . `filling_at` gives the dated fillings of repeating slots.
- **placement.rs**: **"A word is forced only when every capacity-respecting placement agrees. One covering matching leaves alternating paths to every possible placement."** Account declaration words are matched to slots by **bipartite matching**, and a word is placed only if it is forced. **This is the notebook's "specify only when ambiguous" inference rule, implemented as matching theory: an inhabitant is unique iff it lies in every maximum matching.**
- **addresses.rs**: account declaration words fill roles once; spellings are identities; dated name binding.
- **against.rs**: `against` links a transaction to an earlier one (a refund or reimbursement), carrying `transaction_purpose` and `reimbursed_purpose` (a refund recognizes against the original purpose).
- **pattern.rs**: **compiled PEG programs** (possessive choice and repetition) for statement recognition (`known-as` memo patterns), with captures. `code` rules: `code KNOWN-AS on KIND|PLACE|GLOB`.
- **provenance.rs**: typed ids (EventId, PartId, RuleStepId, SourceSiteId, SourceInstanceId, SourceLeafId, BankId(u128)). "Compiled clause identity and runtime transaction identity are separate."
- **watch.rs**: the temporal tape (peak, low, days) sampled at change points.
- **session.rs**: `Snapshot` (owns its sources, book, lazy run, revision); `Session` (undo and redo, `replace_checked(expected_revision)`, `ProjectEdit`), `preview(path, text)`, `on(at)`.
- **editor, rename, references, lexical, modules**: LSP and editor projections (definition, signature help, semantic rename proven by recompilation, references, scopes, the module closure of `use`).
- **journal.rs**: `Journal<T>` = append-only with a shared sealed prefix (`Arc`) plus an owned tail, for simulation branches.
- **allocation.rs**: **"A money total is an integral over cumulative weight. Taking differences of rounded boundaries conserves its quanta."** `Shares::new(total, whole, precision).take(weight)` is cumulative-prefix rounding (the same principle as recognition).
- **depreciation.rs**: straight-line as a cumulative weight over calendar boundaries; adjacent windows telescope (MidMonth or Actual conventions).
- **expr/** (about 4,700 lines): `Value` (Scalar, Number(value, unit, precision), Any, Date, Duration, Age, Name, Subject, Unit, Place, Text, Bool, Empty, Zero, UnknownAmount, Flow, Schedule) and `Dim`; a parsed `Program` with calls, name uses and `temporal_read`; `Environment` trait; `Builtin` with arity and literal-argument metadata; `ReadPeriod` (Day, Week, Month, Year, Tally, Ever); `CheckEvaluation { passes, comparison }`; `Comparison { counted, limit, floor }`.
- **compile.rs** (5,853 lines): the language-to-Book compiler (keywords: base, use, system, kind, has, entity, account, asset, commodity, purpose, contract, loan, law, param, budget, format, code, pattern, opening, filed, lives, `on`, `each`, `by`, `always`, `when`, `unless`, `let`, `count`, `owe`, `derive`/`also`, `consume`, `carry`, `require`, `warn`, `split`, `settled`, `void`, `returned`, `waived`, `covers`, `due`, `every`, `rising`, `indexed`, `resets`, `cap`, `life`, `prepay`, `deposit`, `share`, `prorated`, `input`, `optional`, `many`, `some`, `relaxed`, `sync`, `now`, …).

## Checkpoint verdict (for the v6 design)

**Strong ideas to keep:**
1. Kernel is clock-free, filesystem-free and network-free; "today" is an input.
2. Plain cash stays scalar until provenance arrives (promotion).
3. Exact cumulative-prefix allocation (recognition, shares, depreciation, splits) conserves quanta.
4. Unknown amounts are first-class values (`Amount::Unknown(unit)`, `Value::UnknownAmount`) that propagate; checks against unresolved positions are `Unchecked`, not false.
5. Holes are solved per unit by exact linear algebra between assertions.
6. Payments, checks, settlements and returns are a state machine; pending is "maybe".
7. Tied (restricted) money, with spending permitted by a law probe.
8. **Available to spend**, including priced what-if withdrawals.
9. Literate laws citing statute, tallies, dated params, reparations (`require … else owe …`), the residence jurisdiction chain.
10. Loan schedules compiled as ACTUS-like unfolds.
11. Inferred habits plus a bootstrap of spending; goals with per-path samples.
12. The GUI writes source only; views are flat typed tables with source anchors.
13. Formats declared in-language; CSV via `csv`, OFX and camt via a streaming XML reader.
14. **Bipartite placement: a word is placed only if it is forced.**

**What makes it 60k lines** (what v6 must dissolve):
1. One fat `Event` row used for every phase, with about 30 Option fields and Cow clones.
2. Identity plumbing (SourceUse, SourceRef, SourceSite, Instance, Leaf, Anchor hashes) reconstructed in several places.
3. Booleans deciding semantics (`market`, `deferred`, `stays`, `realizes`, `plain`, `restricted`).
4. A hand-made incremental cache (`purpose::Totals` with a Mutex), subscriptions with hand-computed `next_change`, watches, agenda, and continuation compatibility checks: **five mechanisms for "what changes when"**.
5. An undo log with 14 kinds for speculation.
6. A law interpreter with three contexts and a task stack.
7. BTreeMaps keyed by Sym everywhere; property lookup walks the kind chain per read.
8. Forecasting runs one deterministic fold plus post-hoc noise, so path-dependent constraints are not checked per path.
