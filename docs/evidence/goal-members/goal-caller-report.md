# Goal callers and source editing: Stage 2

Stage 2 implements CLI status handling and a browser caller for the sealed Stage 1 typed GoalTable. Production is frozen in `stage2-production.patch`, SHA256 `f17a8eb6b89ca1398da9b9d8f85fc97ba50949b38db5b5d430022a8c0efd1aae`, 20,332 bytes. It applies incrementally after Stage 1; it does not contain or change that core patch. All work was prepared under `/tmp/axiom-goal-stage2/candidate`, without main-source/Cargo-cache edits by this agent. Root owns composition and full release builds. This exact boundary is functionally verified and sealed; root applied it, and owns the visual timeline-axis correction identified below before final completion.

## Result and source contract

The CLI retains its existing JSON forecast output and now includes Goal adapter diagnostics when selecting its exit status. A valid unmet threshold remains a successful forecast; a source-admitted goal with an invalid target unit returns an error status. No target is promoted to a financial hard check.

The existing `Ledger.forecast` serialization and generic worker dispatch already carry GoalTable. No new forecast WASM export, query view, worker message protocol or browser Goal registry was needed. The browser retains one derived Horizon result, invalidated by source revision or origin changes. It never edits that result as persistent intent.

Horizon shows friendly financial target captions, source paths and source inspection/archive actions. Liquid is labeled as cash available after obligations; Worth as net worth from the committed forecast. Money stays decimal text through input, source construction and display. Counts and axis coordinates use ordinary JS numbers; no JS financial arithmetic was introduced.

Cards show last covered date/value and coverage before sampled frequencies. The wording is explicitly “X/Y sampled paths meet the threshold on DATE”; prior observed crossings are reported separately. Off-grid dates never acquire a deadline probability. Worth has no sampled probability. Path-count notices no longer call the legacy no-history requested fallback independent simulations. Deadline marker positions use the selected continuous pan/zoom date range, including weeks, without inserting sampling dates. Out-of-range targets stay discoverable in collapsed cards; their markers are clipped to the visible span. Machine UUIDs are omitted from normal cards.

**Pending root visual correction:** screenshot review found the existing historical polyline uses row-index spacing across the entire chart even when its query ends at today. It therefore stretches history beyond its actual date while the new marker strip uses the selected date range. The marker fraction itself is date-based, but this boundary MUST NOT be described as a shared, aligned chart date axis. Root is implementing one shared date-position helper for Timeline date cells and Goal markers, with geometry/DOM assertions and fresh browser/bundle verification. That JS follow-up is outside the frozen f17 patch and the 741-line count below; it changes no financial fold, sampled dates, RNG or Rust artifacts.

When a source edit or financial date invalidates Horizon, its navigation/title remain Horizon, stale result actions disappear, and an explicit “Project again” placeholder opens the existing forecast dialog with its settings preserved. There is no additional result store or mode view.

## Ordinary source owns intent

The Add goal form collects caption, signed decimal target, due date, Liquid/Worth metric, and an existing authored file. The base unit comes from the backend Forecast, not an editable JS currency input. It stages ordinary source via generic `editor.propose(path, transform)`:

```axiom
use planning
entity goals/g-00000000-0000-4000-8000-000000000001 : forecast-goal
  name "Home"
  target 600 USD
  due 2026-03-31
  metric liquid
```

The real machine suffix is a UUID. A caption never becomes an account-relevant suffix. Stable identity is the persisted ordinary source name, with no shadow ID registry. Appending uses the existing newline-preserving source helper. Repeating `use planning` is harmless to existing module loading, avoiding a browser DSL scanner. JSON string quoting was exercised against the actual native source compiler/evaluator: quote, backslash, newline and non-ASCII captions round-trip exactly.

Full-source admission is the collision check. The SAME all-draft `Analysis.preview` catches both an existing full generated name (`duplicate` Error) and an introduced suffix ambiguity in a previously abbreviated financial reference (`ambiguous_name` Error). There is no last-wins replacement or financial-binder exception. Colliding proposals remain editable drafts and cannot Apply until admitted; normal user-authored naming semantics are preserved. This is collision rejection, not a universal collision-free namespace or retry registry.

Inspect opens the canonical authored path and source location in the existing editor. Archive proposes the ordinary dated fact `2026-01-31 NAME now active false` at the current origin. It is reviewed/applied/undone as source, and preserves existing generic activation/reactivation semantics. The browser does not delete money, fulfill a goal, or invent a reservation.

## One preview and one atomic project edit

Both existing Preview producers (`Analysis.preview` and legacy `Ledger.preview`) now borrow `source_diagnostics` from the SAME draft Book, alongside existing financial diagnostics. This additive field distinguishes source admission errors from executed financial rule failures without another parser, validator, retained cache or diagnostic-code heuristic.

Normal browser Apply now requires a source-admitted all-draft capture. Incomplete and semantic-invalid buffers remain editable and navigable, with their preview intact. Existing financial `require` failures remain visible and do not block an otherwise source-admitted edit. Core Session tooling still permits semantic-invalid sources; this stricter browser admission behavior is explicit.

Apply snapshots the authored draft set, obtains its existing immutable Analysis/preview, checks project/version/source revision/financial date/selected path after awaiting it, then sends the exact set through existing `Session.apply(Vec<FileEdit>)`. A declaration renamed in one file and a usage renamed in another commit together in one undo step. Newer text typed during the worker response is rebased per submitted path rather than discarded. No parallel mutable source model or new kernel editing API was added. The UI labels the operation “Apply drafts.”

Canceling a forecast restarts the existing worker from committed sources while invalidating only editor Analysis/capture handles. It preserves all unapplied path drafts. Loading a different book still resets them. Saved folders, export and Git continue to persist ordinary authored files through the existing channels; this feature adds no external writes or separate persistence mechanism.

## Verification status

Private direct builds reused the sealed Stage 1 kernel rlib and its matching dependency closure, with one compiler at a time and two codegen units. The input/host/native web-wrapper sources compiled successfully. Strict direct Clippy (`-D warnings`) passed for the changed host binary and web-wrapper library. Changed production Rust/JS/HTML/CSS was formatted before production freeze.

* Thirteen focused Node tests pass: existing editor offsets/model checks plus source generation, exact large-decimal preservation, quoting/input checks, coverage wording, actual-denominator display, Worth wording, clipped weekly markers, out-of-span discoverability and hidden machine IDs.
* Actual private CLI: `forecast-goals.ax` exits 0 despite terminal threshold failure; `forecast-goals-invalid-unit.ax` exits 1 for the typed Goal unit error. Both use origin 2026-01-31, horizon 2026-03-31, paths 17, no inference. Full JSON/stdout/stderr and commands are retained.
* Seven native controls call the ACTUAL compiled Ledger/Analysis methods, not mock payloads: escaped caption round-trip; full-name collision; suffix collision; another invalid draft's typed bool error; atomic cross-file rename and undo/redo; existing financial require failure with source admission; archive at origin and undo/redo. All previews leave the session revision unchanged. Exact sources and outputs are retained. These direct tests use the sealed Stage 1 kernel; root's final composed builds cover later independent core composition.
* Actual fresh WASM: all six Goal Node cases pass (three source/render tests and three real WASM controls) against the root-composed package. Typed deadline/off-grid observations, adapter-only unit errors, legacy/Analysis preview agreement, caption round-trip, source archive/undo/redo, and full-name/suffix collisions are exercised. Package hashes are pinned.
* Full development AND production browser smoke/editor/Goal suites pass against the composed app and actual WASM, including an empty page-error list. New regressions cover create/inspect/archive/undo, forced UUID collision, atomic project Apply, newer typing during its response, invalid source retention, financial-law failures, worker-restart cancellation with multiple drafts, and invalidated Horizon/settings. Development used an owned localhost Vite server with a private dependency cache; production used the fresh main distribution through an owned Vite preview server. Exact helper sources, logs, commands and served artifact hashes are retained. `goal-browser.png` is the inspected production Goal view.

Two test-development corrections are explicit in the evidence. A fixture initially used invalid `unit EUR` syntax; it now imports `std`'s EUR, and ordinary CLI source check succeeds before asserting a Goal-only unit error. The first browser attempt waited on a previous load's identical status notice and recorded the wrong initial revision. The test helper now observes its own load completion; no production change was needed. The initial failed browser log is retained alongside passing dev/production logs.

Root separately owns the cross-host native/serial-WASM/thread-WASM comparison extension. That file is deliberately excluded from this patch.

## Concrete budget and limits

Stage 2 production net delta is **239 lines** across eight files: host status +2, borrowed Preview fields +3, editor integration +34, main browser caller +79, Goal source/render helpers +80, CSS +20, HTML +21 (exact per-file counts are pinned in the manifest). The combined Stage 1 + Stage 2 production net delta is **741 lines**, with no dependencies added. Stage 2 tests/fixtures add **453 net lines**, including 27 fixture lines; Stage 1 tests add 431. This is completed bounded functionality, not a code reduction or the earlier 151–295 estimate.

`stage2.patch` and `stage2-source.tar.gz` contain the final incremental production + tests/fixtures, against the retained exact Stage 1 sources. `stage2-production.patch` is the separately reviewed frozen eight-file production patch. `pins.json` covers each changed source and patch hash; `ARTIFACTS.json` covers deliverables. `evidence.tar.gz` contains commands, private functional harnesses, raw sources/results, browser logs and runtime-artifact pins; large private libraries/binaries remain under `/tmp/axiom-goal-stage2/artifacts`, with executables compressed after functional checks. Root's independent member-facts/planned-source/cross-host extensions are outside this source budget and patch.

The source/results retain Stage 1's explicit limitations: current active intent and fixed fields at origin; sampled scalar Liquid spending paths, no arbitrary-account sample ledger; committed-only Worth; unchanged calendar/RNG; explicit off-grid/horizon/missing coverage; no reserves, restriction, allocation engine, fulfillment state or implicit goal law. The Add flow needs an existing authored file and a current Horizon result. Editing an existing target uses its ordinary source editor. Planned consumption/Spend-Keep is separate work and is not implemented by this patch. Existing budgets remain allowances. Final visual completion additionally requires the root-owned axis correction described above.
