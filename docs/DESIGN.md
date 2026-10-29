# Design

Axiom compiles named source files into a financial program. One causal fold executes that program; CLI, LSP, imports and WASM consume its typed results. The important boundaries are authored clauses versus actual motions, obligations versus payment controls, and physical quantities versus recognition policy.

## Source, program and execution

`Source` owns UTF-8 bytes and a shared lazy syntax index. Tokens borrow those bytes; syntax nodes and lexemes store checked ranges. Unchanged editor reloads and snapshot clones share the same parsed arrays. Formatting operates on syntax without compiling a financial snapshot.

`Book` owns symbols, definitions, expression programs, temporal terms, contract streams, compound parts and source bindings. The compiler produces a binding when its grammar resolves that name. Navigation and rename consume the binding tape; they do not run a competing name scanner. Expression parsing is shared by `ExprId`, while evaluation still observes the caller's scope, ordered locals and supplied contract inputs.

Winnow drives expression precedence over the existing borrowed token cursor; operand and domain lowering share that cursor and flat node arena. Clean cached token windows avoid lexing again; uncertain windows retain the original syntax/error adapter. The temporary expression interner stores IDs in a `hashbrown::HashTable`. Equality and resize hashing borrow the program's canonical source; no second string key is retained. Lookup borrows end before insertion can grow the program arena. Complete and parsed expressions share this index, preserving exact source spelling, cached errors and occurrence-specific bindings. Book owns one node vector and generated-text pool; authored records refer to original file slices. Borrowed expression/program views use the same evaluator as standalone owned Programs. Failed appends and duplicate prefixes discard unpublished nodes without adding another representation.

Static shape checking uses the evaluator's numeric dimension, boolean, ordering and arity contracts. It reads the same borrowed nodes and authored bindings without evaluating dormant arithmetic or financial state. The arena's child-before-parent order permits backward reachability marking and forward inference in one reusable Fact vector, with no traversal stack. Independent static errors follow source-construction order. Unknown contextual types defer; runtime preserves its lazy branches and data-dependent checks.

The parser records each call target once. Typed signature descriptors supply argument cardinality, expectation checks and editor hints; const-derived bounds avoid interpreting static descriptors during builtin arity checks. Runtime-selected overloads refine later roles after the selector evaluates. Source binding keeps uncertain roles explicit rather than assigning a false local/Kind identity. The same potential-value projection governs capture and dependency analysis.

Compiler-authored lexical rows expose borrowed `ScopeView` declarations and role-aware lookup. Local type facts use one lazily seeded sorted vector for compilation, not a retained per-use value table. Completion consumes the borrowed scope and uses one request-local set for visible names. A rejected law restores its source context before a sibling is compiled.

Address words fill declared roles through capacitated matching. One covering assignment and alternating reachability identify all feasible placements, so a single arbitrary matching never decides an ambiguous role. A temporary transpose indexes relevant words during pruning; it adds no retained role authority.

Inheritance intervals follow declaration order within each tree. The compiler borrows definitions as edges, and the resulting preorder also orders statistical purpose dimensions. Symbol interning does not determine seeded category sampling.

Book records can retain several parsed argument roots in that same node arena. Two descriptors fit inline without growing every Node; a separate cold error node preserves formation errors while ordinary expression users keep their earlier errors. Schema cardinality follows commas between root extents, so quoted text and nested calls stay intact. Relative spans relocate through each source use, independently of expression interning. Slot declarations consume their complete range and cardinality before publishing bindings. Generic weight validation remains separate unfinished work.

Raw properties occupy one canonical vector, with definition ranges indexing their own rows. Declarations append before stable last-write normalization; commodity precision then resolves against the complete graph. Inferred address roles form a second output batch before address binding. Borrowed own-record views, inherited reads and temporal winner logic share those rows. This removes per-definition property trees without a second builder/frozen representation.

The completed declaration-validation pass derives static claim/debt classification and independent purpose-root bits in existing Definition padding. Repeated fixed semantic reads use these values; general taxonomy queries, raw properties and dated legal membership retain their own semantics. No partially computed fallback or mutable classification cache survives compilation.

`Book` exposes borrowed collections and scalar accessors, including when owned or cloned. The compiler alone builds its indexed arenas. Editing source and recompiling produces a new graph; standalone expression programs do not mutate the compiled graph. `Snapshot` shares a compiled `Book` and revision through a private `Arc`; each dated view owns its own lazy execution cache. `Snapshot::on` shares the program without allocating, and `Session::set_date` preserves source undo/redo. Restoring an older source revision keeps the current financial date. Hosts supply files and an evaluation date, so a kernel call needs neither filesystem access nor an ambient clock.

Overdue warnings are terminal historical projections of canonical claim parcels and terms. They are published after the prepared checkpoint and rewound before forecast continuation. Full acquisition identity governs returned-piece grouping. Generated origins prove that a missed occurrence became a claim, avoiding another reported/converted flag. Flat temporary indices support grouping and earliest remaining-miss recovery.

Execution owns a `Run` and its replay memory; a temporary `Fold` borrows the book, selection and control. The first consumer selects retention: an ordinary run caches only its result, while Available or Forecast can retain the prepared prefix. Reuse checks preparation, including rates, solved operands, controls and the agenda. Changed preparation uses the cold fold. Open, closed and monitored checkpoints are distinct; a financial result cannot substitute for the execution state that produced it.

Cancellation is an administrative completion result. Compilation and execution build locally and publish into their existing `OnceLock` only after completion. The generic `Never` control leaves ordinary callers free of a callback. The LSP keeps one analysis worker, a replaceable diagnostic view and bounded logical requests. Edits interrupt an attempt; accepted older requests retain their captured source versions and retry after current work.

Runtime helpers forward a `Control + Copy` value unchanged. Ordinary execution supplies `Never`; the public cancellation boundary borrows its sticky token once. Borrowing that generic value again at each helper would create distinct evaluator types and duplicate optimized financial code. Keeping the original type preserves static polling with two concrete evaluator forms.

`EventSelection` borrows a prefix or ordered canonical IDs without changing that graph. Preparation, inference, controls, calendars and continuations retain original source identities even when events are excluded. Temporal origins use the selected observations. Independent provenance checks validate the formerly mutating continuation fixtures against the complete graph before comparing financial results.

```mermaid
flowchart LR
  Source[Source bytes and syntax] --> Book[Compiled book]
  Book --> Fold[Causal fold]
  Inputs[Observed and generated events] --> Fold
  Fold --> Run[Positions, parcels, controls and histories]
  Run --> Projection[Typed projections]
  Projection --> Hosts[CLI, LSP and WASM]
```

## One financial inventory

A `PositionKey` is a typed `Place` and a commodity. A place can identify an account or an obligation tab with its owner, counterparty and receivable/payable direction. Display names do not establish financial identity. A receivable and payable between the same parties therefore remain distinct.

An unrestricted position containing only face-value or zero-basis plain cash uses scalar storage. Provenance, restrictions or nontrivial basis promote that same position into linked parcel columns. Missing cash and a surviving zero are distinct states. Relief, delivery, overdrafts, transfers, disposals and restricted grants share this machinery.

A `Claim` retains its creation descriptor and a stable `ParcelId`. Its remaining amount comes from the parcel; there is no independently updated claim residual. Settlements and write-offs change the same inventory and record their causal relationships. A closed claim's slot remains available for historical queries. Generic card debt stays scalar and does not acquire fictitious positive lots.

Compound fulfillment separates declared recipient support from realized consideration. Typed physical source endpoints choose the title; only actual ordinary posted amounts relieve its claims. A transient sorted index stores common outside consideration once and recipient receipts separately, preserving source order and commodity identity. Authored attribution remains available to laws and recognition. Exact aggregate values guide relief preferences without narrowing a valid transfer merely to compare it with a parcel.

Observed quantities survive missing prices and insufficient holdings. An unpriced receipt retains its native commodity and reports `MissingPrice`; a shortfall retains signed plain inventory and reports `Insufficient`. Invalid endpoints and arithmetic faults roll back their transaction. Distinguishing these outcomes preserves evidence without turning a malformed operation into an observation.

Work and usage retain a typed observation cause in the existing record stream. Their canonical pieces preserve native quantity, action, owner and object, with no financial endpoints or counted direction. Financial projections exclude them before valuation; an observation report selects them before the same canonical projection. They do not dispatch monetary flow laws. A currency unit alone therefore cannot turn a measurement into cash.

Outgoing and incoming amount knowledge are independent. Known ends use ordinary relief and delivery; unknown ends retain their commodity without a numeric posting. Parcel metadata carries basis knowledge through the same inventory, including wash status, transfers and rollback. Basis, gain, proceeds, asset costs and settlement basis are optional facts. Numeric consumers receive a typed inference failure; physical quantities and quoted market values can remain available. Complete exchange reconciliation and some fractional inference remain unfinished.

## Authored clauses and actual motions

`SourceSiteId` identifies a compiled event, part, stream or rule instruction. `SourceRef` identifies a compiled clause or a dynamic invocation. `MotionRef` borrows one actual posting, its two commodity operands, its authored template and its source date. A source anchor is presentation identity, not a join key for reconstructing a posting.

Static source descriptions derive from checked primary arena ranges. Parts retain their actual parent; their leaf identity derives from the canonical part index and travels with transient bindings. `source_sites()` borrows a derived iterator and `source_site()` returns a small description by value, without a retained descriptor array.

A compound flow is one conserved binding program. Its parts retain the fields that can differ from the header. Literal amounts, percentages, remainders, targets and supplied occurrence inputs bind against the same pre-post reading. Independent unknown parts remain sparse operands; they do not become zero. Inherited source metadata and actual resolved money remain separate.

The binder resolves an ordinary implicit component's activity owner after its normalized endpoints, before pending/control storage. Lexical owner overrides and enclosing contract/law contexts remain explicit. Outside activity stays one outside movement, with no synthetic owner cash; fulfillment title can differ from activity attribution. Self movements retain source occasions and two register ends while recording one unchanged inventory history. Typed derived ends refer to the parent's from/to side or a named endpoint through one execution path.

A `Payment` owns its committed lifecycle and the direct identity of its first posting. Deferred settlement, voiding and returns use this one transition in execution and inference. A full posted exchange return swaps the actual original pair without repricing it. Partial deferred exchanges use cumulative allocation. Law offspring have their own causality and do not become owned by the parent's payment control.

`MotionHistory` combines deferred portions once per reader. Ordinary books allocate no aggregation map. Repeated forecast/statistical readers retain the borrowed view instead of searching every posting suffix for each payment. Import reconciliation reads the same typed motions directly and admits physical account endpoints explicitly.

Claim acquisition metadata and the first clause governing a claim at its current place are different relationships. A lazy index now resolves latest/different static sources and first transaction/place clauses through borrowed event/part identities. Bare runtime keeps remain separate from actually written flow declarations. `Claim::terms` borrows the latter through acquisition provenance, including authored zero/unresolved clauses that never post. A moved parcel gets terms only when its acquisition transaction addressed its current place. Generated contract claims retain the original scheduled deadline. Single-clause transactions resolve directly; only composite transaction bindings enter the index. Claims and Agenda share this projection, without a per-claim metadata table or fold undo state.

`open(^code)` reads each matching canonical claim parcel, allocates it to the exact terminal legal owner, converts to that owner's currency and rounds before summation. Carried source codes and plain-cash carriage remain distinct. The builtin catalog marks its argument as a source-code binding, so expression evaluation and editor navigation share the same grammar-owned classification.

## Recognition and legal execution

A `Measure` separates occurrence from recognition support. Cash policy uses the occurrence day; accrual uses the covered interval. Rounded accrual values and quantizes once, then subtracts cumulative nearest-even boundaries. Adjacent windows telescope to the original quantized total, including refunds and one-quantum amounts. Clipping precedes valuation.

The generic measure retains support even when its Amount is unknown. Window clipping precedes numeric knowledge and FX conversion, so an unrelated or earlier window does not invent a zero operand or discard a later dependency. Known and unknown legal projections use the same coalescing path.

The canonical fact cursor visits standalone claims, actual postings and write-offs. A claim issued by a posting is represented once. Full reports and incremental purpose windows use this same enumeration. `Origin` preserves the actual relationship among claim creation, settlement, reversal and write-off. Financial counting can undo an original operand while a legal law observes the actual reverse movement.

Purpose roots retain their nominal identity when reopened; their declarations can add laws, properties and slots. The shared recognition projection counts capital acquisitions as outgoing-positive value, including between places of the same owner. Marked returns reverse that recognition. Transfer-volume and explicit-owner policies remain separate choices in this same projection.

Budget terms are temporal values: literal, shared-purpose or computed allowances can change, expire and carry over dated windows. Compiled temporal segments reveal the previous term after expiry. Incremental totals memoize projections and cursors, with a common-scale absolute bound proving that reordered accumulation stays exact. When that proof fails, the canonical ordered reader supplies the answer. Cache updates rewind with the transaction and share a sealed prefix across forecast branches; ordinary books do not initialize this cache.

Completed carry allowances reuse dated sequential prefixes only when parsed dependency analysis proves them closed. The existing totals cache owns the recurrence and undo. Finite support and FX reach conservatively invalidate earlier cells; live or opaque dependencies keep ordered evaluation.

Rules use one flat instruction machine for guards, local bindings, checks, effects and reparations. A false guard stops later instructions while preserving earlier effects. Derived movements wait until the causing laws finish, then execute through an explicit task stack. Permission probes checkpoint and rewind the same fold. Dated residence/household bindings, dependency ordering and actual closing dates determine occasions. Legal obligations remain typed effects; `owe` does not manufacture a book holding.

Accepted financial children retain their actual Posting or Claim parent in the source-instance arena. Returning a payment follows its recorded depth-first family and reverses accepted operands through the ordinary inventory transition, preserving source identity and actual return dates. It does not evaluate Derive again. Legal guards, counts and checks still observe the return; deferred settlement cycles use their existing retained intervals. Additional actual source rows carry this relationship without a second child graph.

All accepted instructions occupy one primary arena. Rule headers retain ranges; canonical `RuleStepId` values also identify source sites, captured locals, temporal watches, limits and resumed Checks. Relative reparation offsets remain within the borrowed rule slice. Rejected rules are compacted before IDs are finalized, and dependency permutation moves the primary instructions in place. Owning-header lookup is derived from ranges only when needed.

An outgoing occasion borrows first old physical position and parcel values from the existing transaction undo range. Guards, checks and effects share this before-movement view, while obligation tabs remain at their current creation or settlement phase. Occasions retain the actual watched financial place and owner; purpose flows retain their exact moving owner.

One borrowed `Invocation` constructs expression contexts for a law. It fixes the event, frame, component input, original inventory phase and control, then borrows live execution state afresh for each instruction. A Count followed by a tally read sees the new tally while an outgoing guard still sees its original physical inventory. Resumed guards explicitly select current inventory and their captured local prefix.

Historical watches borrow the existing expression machine and retain only changing evaluated values and successful actual local bindings. Their shared sparse tape rewinds with transactions and shares forecast prefixes; no local initializer or financial history is replayed. Direct residence days use inclusive interval unions over the existing facts. Captured receivers select their actual property and residence successor cuts through the expression environment. Dense changing nested queries can still be quadratic.

An entered Check can retain its actual locals and guard prefixes for later supported windows and semantic cuts. The same instruction machine resumes the Check and its reparation. A finite dependency proof permits equivalent closures to share future work; opaque inputs remain distinct. Actual executed reads determine successor scheduling. A resumed obligation reports or repairs once in its proved window, with rollback through the existing agenda undo. Ordinary source invocations retain their own execution.

## Contracts and forecasts

Contracts own flat, individually identified streams. A regular schedule and each input-driven clause have separate cadence, amount, header and body. An actual contract line selects its nearest occurrence; equal distances choose the earlier one. A monotone per-stream frontier records adjudicated misses, with typed undo. Grace reach and contractual deadline jointly determine discovery.

Expected loan support is a finite immutable amortization program. Funding, reconstructed openings and installments have separate intent. One recurrence supplies expected payments and reconstruction; actual debt remains ordinary signed inventory. ACTUS day-count and reset/index policy parity are unfinished.

Forecasts advance one financial continuation through the projected events and live habits. Its immutable historical prefix and transactional suffix serve the shared committed/worth projection. Independent statistical paths retain their own seeded random state and accumulated sampled spending; they do not replay financial laws. Rayon samples sufficiently large batches over paired mutable RNG/spending slices. Each path retains its original random sequence and rounding; the ordered summary follows sampling. Native hosts enable this seam through their existing parallel feature. The optional threaded WASM artifact uses the same seam after initializing a wasm-bindgen-rayon pool; ordinary browser builds remain serial. SIMD summarizes floating-point statistical bands, while monetary arithmetic remains exact decimal/rational arithmetic.

The forecast planner retains one calendar cursor per contractual stream and merges their next dates. It materializes events on demand, preserving written-keep exclusions and source order. Borrowed overlays and generated projections implement the same preparation/execution interface: the first projected date still establishes calendar closings, while ordinary overlays retain complete payment-control dependencies. Workers reset cursor buffers through `clone_from` and rewind the existing transactional suffix. Calendar traversal retains one active forward iterator instead of nested front/back flatten slots.

Live habit producers read the state after earlier authored and contractual events, before inclusive closings. Calendar coverage, termination, inventory caps and owner scope use that same financial continuation. Statistical category draws consume its observations without posting more movements or replaying laws. Growth, committed cash and worth remain separate projections. Mixed-unit histories retain commodity identity. The [policy proof](spikes/forecast-policy.md) and [aligned category audit](spikes/forecast-category-order.md) distinguish reference controls, input-policy differences and preservation checks.

Available captures an open prefix before today's closings. Baseline and withdrawal trials advance and rewind that same continuation. Typed unavailable costs remain unavailable even when physical quantity and market value are known. Claims share one borrowed parcel/terms projection with the claims report. A projection-first Available query retains a compatible open prefix and closed result through the execution cache. If an ordinary run already published its minimal cache, or preparation/date differs, the continuation uses its cold capture path.

## Numeric and host boundaries

`Scalar` stores checked exact rationals; posted quantities use Decimal's bounded 96-bit coefficient. One quantizer and cumulative `Shares` allocator serve money, relief, basis, proceeds and wash-sale matching. Fitted cases use checked native arithmetic; bounded extreme intermediates share a transient I512 coefficient and narrow only at the output boundary. Unbounded inference retains BigInt/BigRational. Splits preserve both authored counts in a sparse primary pool and quantize canonical components without update vectors. The dimensional algebra preserves commodity identity through prices, rates and contextual units. [NUMBERS.md](NUMBERS.md) specifies rounding and constructor guarantees.

Typed flat tables borrow names and revision metadata from a snapshot. Named cells carry their namespace alongside the displayed full name; exact typed Why queries power browser Lens traversal without guessing identity from text. `into_owned` explicitly detaches a report. Native money serializes as decimal strings; Rust report dates remain typed and serialize as ISO dates. JavaScript renders these results and does not implement financial arithmetic.

Inventory report projections accept a `Place`, and only the selected-owner adapter derives its legal title. Quantity, basis and history changes therefore cannot accidentally select ownership through different display labels. Lots reads canonical parcel basis, held dates and source codes, then uses the shared dated valuation operation. No report owns another basis ledger or valuation cache.

Calendar durations remain month/day values inside a typed cell and on the wire. Rust streams their display without allocating a string per parcel; the browser only formats those fields. A lone provenance code borrows its stored text, while a composite note owns its displayed string. Adding duration cells leaves the measured native cell layout at 40 bytes; that is a target-specific observation, not an ABI guarantee.

The native host owns filesystem discovery, libgit2 transport, CLI and LSP. The pure input crate owns real CSV/OFX/CAMT adapters and revision-checked proposals. WASM exposes the same kernel and input APIs to a worker; browser Git uses isomorphic-git and IndexedDB. Persistence and synchronization remain explicit host actions.

`Session` applies versioned byte edits and bounded undo. The LSP captures immutable request versions, checks UTF-16 boundaries, isolates nested/multiple roots and preserves open-buffer precedence on reload. The browser offers files, folders, editing, imports, export and Git, with continuous timeline zoom including weeks. Optional browser multithreading uses two artifacts, browser capability/isolation checks and pool initialization before constructing the Ledger. Full demo interaction parity remains unfinished.
