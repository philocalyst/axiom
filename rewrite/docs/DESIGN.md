# Design

## Compile time, project measures, fold causes

The semantic boundary is between a time-varying term, an economic fact and a projection. A temporary interest rate is a function of date, not a mutation to replay. A covered expense is one cash movement with a recognition support, not another ledger. A forecast is a partially evaluated event program with varying inputs, not a fresh scheduling problem per path. Those distinctions eliminate work before storage layout matters.

`Temporal<T>` compiles overlapping inclusive intervals by sweeping endpoints. Later starts win; equal starts retain source order. An expiry reveals the previous winner, including a gap. Point reads use binary search; segment iteration borrows constant runs without allocating or visiting individual days. `Book::property_segments` composes those runs with inheritance: a child value hides parent boundaries, while a future child override bounds the inherited run. `property_at`, schedules, waivers and termination use this same precedence. Typed changed values pass the same inherited slot constraints as declarations. Invalid changes are diagnosed before installation.

This replaces the fold's mutable property override map and its undo variant. Nested discounts, temporary loan rates and termination do not need restoration events. The same amount and active-state functions feed explicit occurrences, forecasts, agendas and missed-payment monitoring. Actual calendar changes remain unsupported; restating an unchanged cadence is accepted.

`Measure` separates occurrence from recognition support. `cash` projects an impulse at occurrence; `accrual` retains decimal proration for compatibility. The explicit `accrual-rounded` policy values the whole fact at occurrence, quantizes once in the reporting currency, and allocates a window by subtracting cumulative nearest-even boundaries:

```text
allocated[a,b] = cumulative(b + 1) - cumulative(a)
```

Adjacent arbitrary windows telescope to the quantized total, including refunds and one-cent amounts. No daily allocation array is needed. Quotient/remainder decomposition avoids multiplying a large currency total by a day count. Common quanta use native word division; extreme precision uses an exact BigInt fallback. Clipping precedes valuation, so an unrelated out-of-window fact cannot fail for missing FX. Realized gains remain impulses at disposal. Flow reports, budgets and the expression `total` share this primitive; the latter accepts an optional recognition argument. This does not establish full legacy query policy parity.

Facts fold in deterministic date/source order. A pure amortization step serves both pre-journal reconstruction and authored payments, using the effective rate on each due date. Control facts do not move the journal's observation start. Reconstructing earlier installments therefore cannot silently use a different rate or recast algorithm from ordinary payments. The model is still monthly nominal interest, not ACTUS day-count arithmetic.

An opening is a state, not a flow: it seeds balance and basis without firing flow laws. A debt is a signed position, not a negative parcel. A claim is an obligation with a residual, distinct from both a pending payment and a contract. These distinctions remove compensating special cases from reports.

`Holding` is an allocation-free projection of canonical inventory and claim residuals. Receivables are positive, payables negative; legal owner and direction remain part of row identity, so mutual obligations do not silently set off. A payment increases cash and decreases the residual instead of recognizing wealth twice. Balance, timeline, forecast net worth and law balance reads share this projection and its checked valuation. Named bank balances and cash availability retain their inventory boundary. A legal `owe` is a judgment recorded as a dated effect, not an instruction to manufacture a claim holding. This distinction removes a second liability path and agrees with the reference's tax results.

An authored contract line identifies one nearest owed day within its reach; equal distances choose the earlier. Each stream has a monotone adjudication frontier. A later kept day closes earlier unkept occurrences immediately, and scheduled discovery advances the same frontier. Its typed undo entry makes these transitions rewind with a forecast branch. A miss becomes a receivable only for an incoming promise with an explicit deadline. Discovery is the day after the later of grace reach and contractual deadline; ordinary receipts can then settle it before any same-day closing. Reach uses whole days (a month is 31), while a contractual span uses calendar addition. No per-due vector of matching receipts is built. Annual dates and named weekly weekdays share the typed landing representation with month days.

```mermaid
flowchart LR
  Files[Named UTF-8 sources] --> Syntax[Borrowed syntax index]
  Syntax --> Book[Owned compiled book]
  Book --> Terms[Compiled temporal terms]
  Book --> Fold[Ordered causal fold]
  Terms --> Fold
  Plans[Shared forecast program and sampled inputs] --> Fold
  Fold --> Run[Positions, parcels, claims, histories]
  Run --> Queries[Typed flat tables]
  Queries --> Hosts[CLI / LSP / WASM worker]
```

## Ownership and allocation boundaries

`Shares` is a cumulative integral over arbitrary decimal weights. It allocates quantities, basis, proceeds and replacement losses by differences of rounded boundaries. The ordinary fitted-coefficient path uses checked 64-bit arithmetic; wider inputs use checked 128-bit arithmetic, then an exact BigInt fallback. The arithmetic is shared by relief, delivery, market revaluation, realized slices and wash-sale matching. Independent rational-oracle tests cover partitions, refunds, last quanta and extreme magnitudes.

An ordinary statement observes rather than changes the ledger. It stores the actual balance, expected balance, discrepancy, prior statement and disposition. Only an explicit accepted gap posts a transfer through normal inventory and laws. Market growth arrives without basis; market loss leaves the relieved basis with surviving parcels. Known mismatches delimit inference windows without constraining unrelated holes. An unresolved amount leaves dependent statements unchecked rather than creating a false mismatch.

Pending occurrences have one settlement transition. The causal fold uses its posted flow and typed undo; inference uses that same flow's incidence. Partial direct exchanges allocate both quantities cumulatively. A claim write-off records the remaining obligation and its source without inventing a cash movement. Residual claims join inventory in the dated economic-holdings projection; complete accrual recognition remains unfinished.

Compiled expressions have stable `ExprId` handles. A compiler-local text cache shares parsing, then disappears; runtime instructions, properties and parameters index the existing arena directly. Invalid programs retain source and fail only when evaluated, preserving lazy error behavior. The evaluator borrows one invocation frame, so its subject, scope, amount and supplied occurrence cannot drift apart. Property expressions continue to observe the caller's scope and ordered locals; parsing deduplication does not freeze contextual values.

Field access evaluates its receiver, then projects from the resulting value. A local account alias therefore supports the same owner/kind chain as the original account; dates provide year/month, units provide kind, and asset components retain their dated properties. Debt-account fields present positive amounts owed while canonical inventory remains signed. This is runtime projection, not a complete static expression type checker.

Compound components retain effective endpoint and tail metadata instead of a complete header event. Draft parsing still applies inheritance and item-local basis rules once. Runtime binding selects the final shared code list before copying header fields, avoiding a redundant reference-count operation. In the measured 4,000-component book, `Part` shrinks from 304 to 176 bytes and compile allocation bytes fall by 524,288; fold allocation counts and bytes are unchanged. The explicit representation adds 68 production lines; `spikes/compact-parts.md` records that tradeoff and eleven complete-state comparisons.

Loan starts are separate from scheduled installments. A written advance posts one balanced debt-to-cash movement after staging its amortization state. Reconstructed and authored openings carry debt without inventing cash or a kept installment. Inferred openings enter the existing dated agenda, so preparing a future run cannot make debt visible to earlier laws. All starts use ordinary posting/opening and rollback primitives. Generated forecast advance intent and settled-loan monitoring remain unfinished compatibility work.

Rules use a flat instruction stream for guards, local bindings, checks and effects, including ranges for conditional reparations. Later false guards stop later instructions without erasing prior effects. Local values reuse a buffer. A flush barrier delays derived movements until every law of the causing flow finishes, then visits descendants before siblings without recursive Rust calls. Immediate self-offspring are ignored; repeated ancestor laws are diagnosed. The compiler orders legal writers before readers with a sparse dependency graph, binds residences and household ownership over intervals, and schedules actual closing days. These are implemented subsets of the reference semantics, not a complete legal language.

Posting validates its two commodity quantities once and passes those amounts to law selection. Machine events carry their parent alongside the event rather than maintaining parallel vectors. Timed asset components borrow the common calendar event and carry a distinct occasion anchor; counts, obligations and consumption retain their component causes without cloning that event per part. Complete retained Run states on three books match the preceding implementation byte for byte; `core-state-comparison.json` records the scope and hashes.

Restricted-fund relief probes the same program in a nested transaction, then rolls it back. Permitted ties precede ordinary funds, and refused ties come last; an internal transfer preserves ties. Actual spending fires laws for the quantities of ties that left. No separate hard-coded grant evaluator is needed.

Each disposed parcel creates an immutable realization with quantity, basis, proceeds, acquisition date and holding-period date. Gains remain per slice even when the posting also reports their aggregate. Wash-sale matching groups an acquisition across accounts before distributing replacement capacity. It splits partial matches, marks used shares, tacks holding periods, and keeps only unmatched future loss pending. All mutations use the same parcel columns and rollback trail; there is no tax inventory copied from physical holdings.

A unique physical asset has one parcel and a flat component table. The first capital cost acquires the unit; later costs add components, independent of the purpose's spelling. The parcel's cached basis equals the sum of component bases. Consumption writes both under one checkpoint; original cost remains unchanged. A component's source anchor and recorded/acquisition dates retain its attribution. Each law reads one component snapshot, so earlier consumption in that program cannot alter a later expression's input; the next program sees committed changes. Declared asset properties apply to the acquisition, while an improvement starts its own service clock. Legal title follows the actual cash-account owner, separately from flow attribution.

`StraightLine` precomputes integer service weights. Actual first-month fractions retain the month's day denominator; mid-month service uses half weights. The existing `Shares` primitive quantizes cumulative boundaries, and window subtraction conserves the whole life without daily arrays or prematurely rounded fractions. Before a sale, consuming month/year laws close the terminal partial period. The canonical asset position then becomes zero, so the ordinary closing skips it. The immutable agenda supplies the exactly-once clock; there is no parallel disposal flag to disagree with inventory. One shared realization operation handles both traded parcels and the physical unit. Components remain available for audit after disposal, and consumption records share their immutable prefix across forecasts.

The parser borrows the caller's text. Its two flat arrays hold tokens and indentation nodes; ranges replace recursive boxes, per-token strings and parent pointers with heap ownership. Each node's subtree endpoint skips descendants in constant time. Winnow handles lexemes; memchr scans line endings. Source bytes remain the lossless representation.

Compilation is the ownership boundary. `Source` owns `Arc<str>`; interning copies each distinct name into a packed arena once. A namespace tag is part of symbol identity, so the account `brokerage` and its kind cannot alias. The book owns all references and compiled programs; it does not retain a borrowing parser or fabricate a `'static` lifetime.

Evaluation allocates outputs and reusable scratch. Position lookup is indexed. Parcel columns separate quantity and basis scans from provenance; intrusive links connect a position's live parcels, and freed slots recycle. Unrestricted face-value cash can coalesce because date and origin do not affect its relief. Restricted or noncash parcels retain acquisition, origin and tie across transfers. Relief conserves the aggregate quantity and basis. FIFO, LIFO, HIFO, proportional and exact-size selection share that machinery.

A typed undo trail records mutations for an event group. If a later split leg fails, positions, links, free slots, claims, pending state and effects roll back together. Appended output arrays truncate to a checkpoint. There is no whole-ledger clone per transfer. The trail clears and reuses its capacity after successful groups.

The checkpoint also records the undo trail's own length. That makes marks nest: a failing compound can rewind inside a speculative path, then the completed path can rewind to the historical boundary. Append-only records use `Journal<T>`, with one immutable shared prefix and an owned append buffer. There is no mutable reference to a historical record. Postings, consequences, statements, realized slices, basis adjustments, write-offs, settlements and kept occurrences share their prefixes across forecast workers; claims and parcel state remain mutable and have typed undo operations. This ownership distinction removes history copies without introducing copy-on-write mutations of whole arrays.

Compound transactions compile to one conserved program. Line items, fees, discounts, shares, remainders, balance targets and contract withholding use the same binding operation. Literal parts stay literal when an occurrence changes its gross amount. Balance reads are captured before posting; target legs constrain the final balance through the same exact affine solver as journal inference. Simple bindings use stack scratch. Target solving uses the allocating exact fallback. Flow shape is recorded during compilation, not rediscovered by scanning the parts on every occurrence. Multi-code event metadata uses zero/one inline cases and a shared immutable slice for longer lists; every event clone avoids code-list allocations.

Parameter names resolve within their source module. Exact non-year keys select a sorted version run; binary search selects the latest applicable year and preserves later-source restatements. A progressive schedule retains that selected row as a typed handle. Its constructor fixes the unit and quantum and precomputes the piecewise integral at bracket boundaries. Runtime evaluation performs one bracket search and one partial-slice calculation. Completed slices are each rounded half to even, preserving the reference's cent semantics; summing an unrounded integral and rounding once would differ. Bracket syntax, sorting, year parsing and filing-status selection never repeat inside the tax calculation.

Cash balances and claim residuals freeze into one compressed sparse row store by counting and scattering, then coalescing same-day changes. A packed logical series identity survives a branch adding accounts: each immutable parent maps its own cash/claim row boundary. Historical reads use binary search; no claim-settlement replay is needed for a timeline bucket. Tables use one flat cell vector and row ranges instead of a vector per row. Cells borrow names and units through `Cow`, and dates retain their `Day` type with ISO serialization. `into_owned` is the explicit copy boundary for retaining a report past its snapshot.

This does **not** mean zero allocations. Syntax arrays, interned names, books, outputs, query strings, forecast paths and diagnostics allocate. High-scale HIFO comparisons may enter an allocating arbitrary-precision fallback. Immutable edits rebuild the whole book; they are not an incremental compiler. Allocation measurements include required outputs and report reallocations separately.

## Numeric contract

Authored amounts use `rust_decimal`'s stack-resident 96-bit significand and checked operations. Authored quantities must fit the commodity quantum. Currency boundaries round explicitly. Inference is a separate cold path using sparse exact `BigRational` equations, refusing underdetermined, inconsistent or subquantum results. HIFO compares costs by cross multiplication, with an exact fallback rather than rounding unit prices before ordering.

The general scalar and expression system is decimal, **not arbitrary rational arithmetic**. `1/3` rounds to decimal capacity. Full products of dimensional units are not implemented. These are compatibility gaps, not optimizations to hide. A future rational extension belongs at the scalar/program boundary, not in individual financial rules.

Prices have valid dates; a same-day quotation applies for the whole date and never before it. Missing valuation produces a diagnostic. Conversion uses direct/inverse quotes and an explicit reporting-currency bridge. There is no arbitrary graph route or invented zero basis.

Floating point is confined to statistical display and chart coordinates. Ledger values and percentile bands remain decimals. SIMD statistics calculate mean offsets from a common origin, then centered squared deviations, so rounding a large displayed mean does not erase a small spread.

## Parallel work without reordering causes

Native file parsing, independent inference units and distinct forecast batches use Rayon. Forecast schedules, identities, explicit-occurrence exclusion and event ordering compile once. With no varying stream samples, a single evaluated outcome carries the requested path multiplicity; 4,096 identical futures need one fold and one set of bands. Inference disabled also avoids evaluating history just to infer unused streams.

For varying paths, the historical prefix folds once. Its balance history freezes once, and each branch stores only future balance changes over that shared parent. A bounded set of parallel batches copies live mutable state, then each path applies future events and rewinds its writes. Scratch and append-buffer capacities survive the rewind. Historical parcel relief and posting are never replayed per path. Each branch merges authored future facts and sampled future events with two borrowed iterators. Single-outcome forecasts use the ordinary fold directly. General equivalence between different sampled futures is not implemented.

Each path has a deterministic counter-based seed, independent of worker scheduling. Reductions preserve stable input order. Financial transitions within a path remain sequential; parallelizing account mutations would break rules, settlement order and lot provenance. A full-replay oracle checks repeated branches across loans, partial settlements, returns, period rules and a failing compound, including observable histories and parcel provenance.

`wide` supplies portable vector arithmetic for summaries, and memchr supplies optimized scanning. Luna inspected actual release assembly: the default x86 target emits SSE2 operations on two XMM vectors for four doubles, not an assumed AVX instruction. The web build requests `simd128` and runs in a worker. WASM threads and cross-origin isolation are not required by this implementation.

## Editing, identity and hosts

A content hash answers whether source bytes changed. A source anchor answers which authored fact a result came from. Explicit codes anchor facts across amount and trivia edits; uncoded token fingerprints change when meaning changes. A bounded session can remap a unique edited fact by source/date/action/subject. Ambiguity remains unmapped instead of guessing. Matching is indexed, avoiding quadratic scans.

Revision-checked multi-file edits validate a candidate snapshot before installation. The LSP accepts incomplete buffers and leaves undo to its client. Disk writes use compare-before-replace and a sibling temporary file; they are atomic for one file, not a transaction across several files. Neither a source revision nor these snapshots constitute transaction-time/bitemporal history.

The LSP protocol thread accepts edits and cancellations while one worker compiles and evaluates immutable captured inputs. Requests retain their dispatched versions; diagnostics coalesce into one newest pending input and publish only for the accepted generation. Cancellation responds once and suppresses later completion, although active kernel evaluation runs to completion. Rename and fixes use versioned document edits when negotiated. Disk discovery still runs on the protocol thread, and pending requests are unbounded.

The native host uses libgit2; the browser host uses isomorphic-git with LightningFS in IndexedDB. Both expose conflicts and refuse divergent fast-forwards. Filesystem access, credentials, clocks and networking stay outside the kernel.

Shipped modules cache their parsed documents through `OnceLock`; a project's local module can override a shipped module. Immutable library sources retain file identities alongside authored sources. The browser's document reader includes both, while export and persistence include authored sources only. LSP library locations use `axiom:/systems/…`; clients can read them through `axiom/source`. Renames, formatting and fixes cannot modify a shipped document. A language client needs a content provider for that URI scheme to display virtual definitions.
