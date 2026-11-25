# Reading notes 12: how the checkpoint web app actually worked (`web/src`, `crates/web`)

## Architecture

- A Vite single-page app. **The whole kernel runs in a Web Worker as WASM** (`crates/web`, wasm-bindgen; an optional threaded build via `wasm-bindgen-rayon` when the page is cross-origin isolated). The worker holds one `Ledger { session: Session }` and answers `{id, method, args}` messages with JSON strings. **Money crosses as decimal text, never a JS Number.** Numbers are used only for drawing axes.
- `Ledger::new(today)`: the **"today" date is chosen in the UI** (`#today`, defaulting to the browser's local date) and passed in. `set_date` changes the book date while preserving the edit history. The kernel itself has no clock.
- WASM methods:
  - `load(sources)`, `replace(path, text)`, `replace_checked(expected_revision, …)`, `apply(expected, edits)` (optimistic concurrency by revision hash);
  - `sources()`, `documents()` (including read-only system modules for navigation), `query(json)`, `diagnostics()`;
  - `preview(path, text)` gives `{diagnostics, before: Balance table, balance: draft Balance table}`;
  - `format(path, text)`;
  - `import_options()` (formats plus declared accounts), `import_preview(text, format, account)`;
  - `source_preview(name, outputs)` (the output of an external script, supplied by the caller: "browsers never run commands"), `apply_source(proposal)`;
  - `forecast(spec)`, `undo()`, `redo()`;
  - `Analysis` (draft analysis: `analyze`, then calls captured against an analysis id).
- Persistence:
  - open files or a folder (File System Access API, writing back per file);
  - export a zip (fflate);
  - **a git repository in the browser** (`git.js`, isomorphic-git style, with a configurable CORS proxy and token): clone, commit, pull, push.

## The views, as named for users (`model.js`)

| UI name | kernel view | what it shows |
|---|---|---|
| **Pulse** | available | Available to spend, with what-if withdrawals (see the kernel notes) |
| Ledger | register | postings with running balances |
| **Spend / Keep** | planning | plan lines: income, spend, keep or match lanes; routing policies |
| **Allowances** | budget | budgets vs counted |
| **Limits** | limits | legal caps, counted, room left |
| Positions | balance | holdings |
| Holdings | lots | lots with basis and acquired date |
| Cost components | parts | asset parts and depreciation |
| Realized gains | gains | realizations |
| **Docket** | claims | open claims (owed to or by) |
| Agenda | agenda | scheduled occurrences and state |
| **Promises** | contracts | contracts |
| Flow | flow | by purpose, with a recognition toggle (cash or accrual) |
| Tax | tax | tallies by line |
| Recurring | streams | inferred habits |
| **Horizon** | forecast | bands (committed liquid, worth, p10, median, p90) plus goals |
| **Attention** | diagnostics | everything needing attention; click jumps to the source span |

## Interaction model

- **Time navigation**: a zoom slider maps exponentially from 2 days to 100 years (`zoomDays`); earlier and later pan by a third. A **net-worth timeline** is drawn as an SVG polyline (the `timeline` view, downsampled to `pixels` = chart width). Register, flow and gains are filtered by the visible range.
- **Nouns are links**: any named cell opens a **Lens** dialog = the `why` view for that `(namespace, name)` at the chosen date. **Every row carries `data-file`/`data-start`** so clicking jumps the editor to the line.
- **Attention panel**: the top 12 diagnostics, deduplicated, clickable to source.
- **Editor**: a textarea-based editor with byte/caret mapping, draft analysis (live preview of diagnostics and the before/after balance), propose-then-apply edits with revision checks.
- **Bank import dialog**: choose a file; the format is guessed from the extension (OFX/QFX, camt.053 XML, CSV); choose an account (or use the file's account column); preview the draft (reconciled against the existing run); **apply = append the generated source text** to a chosen file.
- **Forecast dialog**: until date, paths, scenarios. "Projecting independent paths…" is cancellable. It renders the bands table and goal markers on the timeline.
- **Goals and plans are authored by the GUI as source text** ("Source is the record"):
  - `goalSource` → `use planning\nentity goals/g-<uuid> : forecast-goal\n  name "…"\n  target N UNIT\n  due D\n  metric liquid|worth|account|invested\n  [account A]`. Archive = `DATE goals/g-… now active false`.
  - `planSource` → `entity plans/p-<uuid> : forecast-plan-line` (lane, monthly, policy) **plus a contract `plans/p-<uuid>/payment with PARTY` whose amount is an expression**:
    - **fixed**: `(plans/p-….monthly) monthly on N from|into HOLDING #purpose`, optional `rising X% yearly`;
    - **residual** (on day 28): sweep above the floor, `max(stock(holding, U) - value(floor, U), empty)`;
    - **emergency** (on day 27): `min(monthly, max(threshold - stock(party, U), empty), max(stock(holding,U) - floor, empty))`, i.e. top up the emergency fund to the threshold;
    - **match**: the employer match lane;
    - `buy SECURITY for (…)` invests the kept money (a standing buy).
  - `growthSource` edits a `grows X% yearly` line in place by span, with a three-way check that the span did not change under a draft.
  - **FI scenario** (`fiSource`): FI target = monthly Spend × 12 / withdrawal fraction. The UI states honestly "This is an assumption, not a safe-withdrawal result."
- Goal summary language: "Threshold met at deadline"; "Deadline between checkpoints, no exact deadline result"; "k/n sampled paths meet the threshold on D; m/n crossed at an observed checkpoint by then"; "Committed stock first met the threshold on D; it may later fall". **The honesty about what is and is not known is part of the design.**

## What v6 keeps from the web app

1. "Today" is an input chosen by the user (the time-agnostic kernel).
2. Views are queries returning flat typed tables of linkable nouns plus source anchors.
3. **The GUI writes source, never state**: goals, plans, imports and rate edits are text proposals checked against a revision (a lens put with resourceful alignment by span).
4. Pulse (available to spend), Allowances, Limits, Docket, Promises, Horizon and Attention are the product's core screens.
5. Plan lanes (income, spend, keep, match) with routing policies (fixed, emergency threshold, residual floor, invest) are budget-as-plan. In v6 they become first-class budget and plan objects rather than contracts with `stock()` expressions encoded by the GUI.

## The input crate (`crates/input`, about 3,700 lines): **this is where `csv` is used**

- "External syntax becomes typed observations before any journal text is written. A statement observes a signed flow; an unrecognized party stays `?`."
- `Statement { format, date_layout, categories, account (bank id: an observation, never an Axiom name), unit, records: Records }`. `Records` is one owned text with compact row spans (`Row<Cow<str>>`).
- **CSV**: `csv::ReaderBuilder::new().has_headers(..).trim(Trim::Headers)`. Duplicate headers are rejected (case-insensitive). A `Plan::bind(format, selector)` maps fields to columns by 1-based index or header name (optional or required). Rows are read with `read_record` into a reused `StringRecord`; there is no per-row allocation beyond Cow.
- **Tagged (OFX, camt.053)**: an `xmlparser` tokenizer plus a frame stack that validates nesting and **adapts OFX 1's omitted leaf closings without a DOM**. `TagPath` suffix matching selects fields.
- `StatementFormat` comes from a builtin or a `format NAME` declared in the book (`fields`, `categories` mapping a bank category to a purpose, `inline`). Fields: date (+ layout, e.g. `"YYYYMMDD"`, OFX time validation), amount (sign handling: `sign CdtDbtInd CRDT`), memo (joined), code, pending, via, account, unit, category. `DateLayout` handles several date patterns.
- **Recognizer** (`recognize.rs`): an indexed reader that executes the book's canonical authored programs (`known-as` patterns from `code` rules) to identify the party, purpose and tie from the memo or code. It reconciles against existing run events by code and amount (`claims`: an imported receipt is matched to open claims by code). An unrecognized party stays `?`.
- `preview_statements(snapshot, statements, account)` gives an `Import { text: proposed source, … }`. The **journal path is chosen by date** (`journal/YYYY/MM.ax` stamp convention, `project_path`). `document.rs` does pure source-output merging: a `SourceProposal { revision, changes }` with a diff, `preview` compiles the proposal into a draft Snapshot, and `preview_source(name, outputs)` takes **an external script's stdout** (sync connectors) as source text to merge.
- `host` crate: CLI (clap) commands, an LSP (lsp-server, ropey) about 1,800 lines, **git2 sync**, `project` (walks `.ax` files with `ignore` and globset). The sync command runs a configured external command (shlex) with a timeout and proposes its output. **The wall clock enters only here** (`main.rs:162`, the default "today").

**v6 import design:** keep `csv` (ReaderBuilder with borrowed records) and the OFX/camt tagged reader. Formats are declared in the language (`format …`). The importer emits **observations** (typed holes for unknown parties); recognition is a pure function of (book, row). Applying an import is a source proposal, never state.
