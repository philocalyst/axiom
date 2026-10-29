# Axiom

A Rust workspace for a smaller, embeddable Axiom. It includes a lossless parser, an economic kernel, native CLI and LSP, and a browser application running the same kernel in a WASM worker.

**This is an experimental implementation, not a feature-complete replacement for the Claude branch.** The native tests and browser checks cover the behavior described below. They do not establish compatibility with the full language or the existing example books. See [the compatibility audit](docs/PARITY.md) before using an existing book. The earlier implementations are preserved in Git history; their sample inputs and notes remain under `examples/legacy` and `docs/history/original`.

The reference is `claude/great-wozniak-pnqn7x-v5` at `fed4762467258d6f8be8957c4f4d894fd57c1b59`, the newest Claude branch by commit date when inspected. Uploaded demos informed the UI and API goals; their document instructions were treated as reference material.

The core compiles temporary terms into interval functions, binds compound flows through one conserved program, and compiles progressive schedules into quantized piecewise integrals. Varying forecasts fold history once, share immutable records, and reuse transactional branches. Expiry reveals the prior term; arbitrary rounded reporting windows conserve cents; identical forecast paths carry a count. See [the semantic example](examples/temporal.ax), [design](docs/DESIGN.md) and measured evidence below.

Dimensionless expressions use exact bounded rationals; posted amounts retain Decimal's 96-bit capacity. Scaling and allocation share one checked quantizer, with explicit commodity precision. A closed dimensional algebra represents prices and period rates directly and preserves dynamic currency identity. [Numbers and embedding](docs/NUMBERS.md) specifies the constructors, rounding and remaining dimension limits.

Legal programs preserve source order. Their dependency graph, dated residence and household bindings, and actual closing-date agenda compile before execution. A deriving law finishes with the other laws of its cause before offspring post. Grant permissions run the same interpreter inside a checkpoint and rewind it. Realization retains individual disposed parcels; law-directed wash-sale matching adjusts those same parcels, including partial replacements and holding-period tacking.

Statements retain their reconciliation windows. An ordinary discrepancy carries forward; `!` or `via` authorizes a real adjustment. Known pending payments elaborate through the same settlement transition for posting and inference. Posted exchange returns swap the actual original operands, while partial deferred exchanges allocate them cumulatively. Accounts and obligation tabs use typed financial places. Claims derive their remaining amount from stable parcel identities, sharing inventory, relief and dated histories with ordinary holdings. Reports, laws and forecast wealth read the same economic projection. Cash availability stays scoped to inventory. Legal judgments remain typed effects; an `owe` result does not invent a book liability.

Contract lines identify one nearest scheduled occurrence. A monotone per-contract frontier adjudicates earlier misses once, while grace and contractual deadlines jointly control discovery. Month days, annual dates and weekly weekdays are typed landings.

Loan advances, debt openings and installments are separate causal transitions. Funding installs cash and debt before laws run; reconstructed openings join the dated agenda and cannot leak into earlier state. Runtime field access follows values through local aliases and owner/kind chains. Expected installments compile separately from observed debt; forecasts, agenda, contract amounts and missed monitoring share their finite support. Full loan reset/index policy and static type-checking parity remain unfinished.

Physical assets retain one parcel and flat attributable cost components. Improvements change basis without adding quantity. Depreciation shares the existing exact cumulative allocator, and a sale closes its terminal service period before one aggregate gain. `parts` exposes original cost, remaining basis and provenance through the CLI and browser. Full asset, tax and language compatibility remains unfinished.

## Run

The tested toolchain is pinned in `rust-toolchain.toml`. Native builds need a C compiler, pkg-config and OpenSSL development headers. The browser build needs Node 20.19+ (22.12+ for Node 22), npm, and `wasm-bindgen-cli` **0.2.129**, matching Cargo.lock.

```sh
cargo run -p axiom -- -C examples/household.ax --today 2026-03-31 check
cargo run -p axiom -- -C examples/household.ax --today 2026-03-31 balance
cargo run -p axiom -- -C examples/household.ax --today 2026-03-31 --json lots
cargo run -p axiom -- -C examples/household.ax --today 2026-03-31 forecast --until 2027-03-31
cargo run -p axiom -- -C examples/temporal.ax --today 2026-05-31 --recognition accrual-rounded flow --from 2026-01-01 --until 2026-01-31
cargo run -p axiom -- -C /path/to/book lsp
```

For a new managed cloud task, `scripts/setup-cloud.sh` installs into `/workspace/toolchains` without changing HOME. In this task, activate the installed tools with `source /workspace/toolchains/activate`. This setup script is specific to that writable cloud layout.

```sh
scripts/build-web.sh
npm --prefix web run dev
```

Open the Vite address printed by the command. The browser supports `.ax` files, folders, source editing with current/draft financial preview, draft formatting and undo, ZIP export, and a persistent Git checkout in IndexedDB. HTTPS remotes need CORS support or a user-supplied CORS proxy. Credentials remain in memory. Fetch, commit and push are explicit actions; conflicts are exposed. Browser Git has been exercised against a local smart-HTTP remote; authenticated external remotes remain untested.

Open saved browser repository returns to that checkout after viewing plain files. Repository actions apply only while that checkout is open; session credentials survive clearing the token field. Authenticated clone/fetch/push and switching between files and the saved checkout have local browser coverage.

Horizon can add and archive [source-owned financial targets](docs/spikes/observational-goals.md). Review their ordinary source drafts, then Apply drafts atomically across all edited files. One undo restores the whole project edit. Cancellation preserves unapplied text. Source errors block browser Apply; an unmet financial requirement remains visible without preventing an otherwise valid source edit. Save/export and Git persist the same source records.

Import statement opens CSV, OFX or CAMT files as observations. Review normalized rows and proposed source, choose an authored destination, then add entries as one revision-checked undo step. Identical bank identities deduplicate; changed monetary facts fail for reconciliation. Save/export or Git persistence remains explicit. Native import exposes the same proposal with `import statement.ofx --account checking`; `--write journal.ax` appends it. Broader matching against independently authored payments remains unfinished.

The timeline uses one continuous zoom control, spanning days, **weeks**, months and years. There are no separate calendar-view modes. Rayon handles source parsing, inference and sufficiently large batches of independent statistical samples. Forecasts advance one causal financial continuation. The browser runs this kernel off the UI thread; an [optional threaded WASM build](docs/THREADED-WASM.md) adds a shared-memory pool while retaining serial fallback. Its measured costs do not establish a general speedup.

The LSP isolates multiple workspace folders, including nested projects, and preserves open buffers when folders change. It also supports a single `.ax` root and registers source-file watching when the client supports it. Imported shipped modules are inspectable and read-only. LSP definitions use `axiom:/systems/…`; clients can register a content provider that calls `axiom/source` with `{ "uri": "axiom:/systems/std.ax" }`, returning `{ "text", "languageId", "readOnly" }`. The server advertises this extension in its experimental capabilities. Plain LSP clients need that content provider to open virtual definitions; hover and ordinary project navigation use standard LSP methods.

## Embed

`axiom-kernel` needs neither a filesystem nor a clock. Hosts supply named UTF-8 files and the evaluation date. Disable its default features for a serial build; the default enables Rayon.

```rust
use axiom_kernel::{Day, Snapshot, Source, query::Query};

let at: Day = "2026-01-31".parse()?;
let book = Snapshot::new(vec![Source::new("book.ax", source)], at);
let diagnostics = &book.run().diagnostics;
let balances = book.query(&Query::default());
```

`Snapshot` owns immutable Sources with shared lazy span syntax, protects its cached inputs behind `book()`, `at()` and `revision()` accessors, caches evaluation in `OnceLock`, and returns typed, flat tables with source locations and anchors. Reports borrow names, units and revision metadata from the snapshot; `Table::into_owned` explicitly detaches a report that must outlive it. Dates stay typed in Rust and serialize as ISO strings in report cells. `Snapshot::on` shares the compiled program across dates; `Session::set_date` preserves source history. `Session` adds revision-checked edits and bounded undo. Money serializes as decimal **strings**. Other JSON dates are checked integer days since the Unix epoch; source dates are ISO dates. Source access uses `path()`, `text()` and `document()`; unchanged clones and editor reloads share parsed arrays. Cached arrays live as long as retained source versions. Symbol IDs belong to one compiled book and must not be reused after recompilation. Owned `Book` values and clones expose borrowed read access too; edit sources and recompile to change the graph. Standalone `Program::compile` and `Expression::compile` support independent queries.

Compiled expressions borrow one Book-owned arena and original source ranges. `Book::expression` returns an ExpressionView value; `Book::expressions` yields views. Retaining temporal reads from a standalone Program requires a named `program.view()` binding. Public Unknown/Unavailable error payloads are immutable `Box<str>`; [the arena report](docs/spikes/expression-arena.md) records the API migration and measured limits.

`Day` stores a checked native Jiff civil date. `date()` exports it infallibly; `from_date()` checks years 0001 through 9999. Calendar arithmetic uses Jiff, while the small financial `Span` preserves sequential month/day rules. [The calendar migration](docs/spikes/jiff-calendar.md) records wire compatibility, explicit import formats and allocation measurements.

`Book::scope_at(Location)` exposes borrowed active declarations and role-aware lookup for embedding editor services. Builtin `Signature` parameters carry expectations and required/optional/rest cardinality; checking, signature help and completion ranking share this metadata. Source bindings explicitly defer an overload-dependent identity instead of guessing it.

Parameter tables share one exact-key/as-of lookup. Dated rows take a year/date first; undated rows take named keys directly, including text-valued expressions. The same validated temporal shape guides evaluation, binding, dependencies, rename and editor hints. [Keyed tables and draft analysis](docs/spikes/keyed-parameters-editor.md) records the reference controls and storage costs.

WASM consumers can call `ledger.analyze(JSON.stringify(drafts))` to capture all unapplied authored drafts together. The returned `Analysis` owns its base and draft snapshots and exposes `at()`, `revision()`, `documents()`, `preview()`, `definition(path, byteOffset)` and `signature_help(path, byteOffset)`. Call `free()` when finished. Browser preview, F12/Definition navigation and signature hints reuse that capture; source revision and financial date jointly identify it. Navigation preserves drafts, including when inspecting read-only system modules.

Preview exposes `source_diagnostics` separately from financial execution diagnostics. Required singleton numeric members reuse their declared dimensions during static checking through the [same field selection as runtime](docs/spikes/member-facts.md). Unknown or dynamic receivers remain conservative.

`axiom_input::import_statement(&snapshot, text, "csv", Some("checking"))` returns typed observations and a compile-checked source proposal without executing or persisting it. It needs no filesystem or Git dependency and runs in native hosts and WASM. `read_statement` returns compact `Records`; `records.get(index)` and `records.iter()` yield borrowed row views. `into_owned` detaches the input owner once. Import account bindings use the same dated resolver as the kernel, including partial account addresses.

## Structure and evidence

- [`axiom-syntax`](crates/syntax/src/lib.rs): borrowed Winnow tokens, a flat indentation tree and source-range formatting; canonical output borrows the original bytes.
- [`axiom-kernel`](crates/kernel/src/lib.rs): declarations, compiled expressions, events, parcels, claims, rules, queries and forecasts.
- [`axiom-input`](crates/input/src/lib.rs): CSV/OFX/CAMT parsing, authored adapters, typed observations, identity checks and source proposals.
- [`axiom`](crates/host/src/lib.rs): filesystem projects, declared input globs, real libgit2 synchronization, CLI and stdio LSP.
- [`axiom-web`](crates/web/src/lib.rs): wasm-bindgen adapter; [`web/`](web/) supplies the worker, interface and browser Git transport.

Read [the design](docs/DESIGN.md), [financial foundations](docs/RESEARCH.md), [verification and allocation measurements](docs/VALIDATION.md), [remaining compatibility work](docs/PARITY.md), and [historical proof archives](docs/evidence.md).

The [workspace migration](docs/MIGRATION.md) records the root layout and where to find the earlier implementations. CI runs the native and serial kernels, CLI/WASM comparisons, browser editing and imports, and Git synchronization with a local smart-HTTP remote.
