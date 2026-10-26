# Lazy replayable forecast schedules

The planner previously expanded every contractual and inferred occurrence into `Planned`, sorted the complete vector, copied its events into continuation preparation and allocated another event vector per path. It now keeps one calendar cursor per stream, a heap of next dates and sorted written-keep exclusions. Events are constructed when consumed. Sampling support reads draw identities without materializing events.

Borrowed overlays and generated projections implement one internal `EventProgram` interface. Preparation reads control sources; execution consumes an ordered borrowed/owned iterator. A generated projection retains its first event, because that date can establish monthly closings even in a book with no observed transactions. Learned transfers follow an existing observation window. Arbitrary overlays retain complete control/price/budget invalidation and replay checks. Both paths execute the same fold and continuation, without warning suppression or a second financial engine.

Each worker owns reusable schedule and financial branch buffers. The schedule implements `clone_from` using the standard vector/heap implementations, so resetting an exhausted cursor program retains its allocations. Forward calendar traversal stores one active interval calendar. The prior nested `flat_map` representation retained unused front/back iterator slots at each level; that unnecessary state is gone. Source order comes from the same constant event-phase function used by the fold.

## Executed controls

**1,443 complete serialized forecasts are byte-identical** before/after, including bands, moments, diagnostics, paths, cancellation field and revision. These are preservation controls against the preceding rewrite, not a claim of complete reference-policy parity. The cases preserve the source fixtures and specifications; the driver caps requested paths at 17 for this matrix. Existing actual-WASM checks separately cover 4,096 identical paths and 17 varying paths.

Maintained controls compare every scheduled event against the old eager planner, then the observable ledger state across loan and independent-stream fixtures, including repeated branch reuse. Draw ordinals and partially consumed clones are exact. A contract-only book with a monthly law independently expects three closing effects, ensuring the first projected date is not lost. The financial comparison includes source instances, arrivals and omitted inputs; capacity and shared-prefix representation are not economic equality criteria.

## Allocation measurements

Paired isolated release drivers use the same cached locked dependencies. Each measurement starts after source compilation. The planner region ends before occurrence consumption. Retained bytes are allocator balance, not peak RSS; consumption has no allocations.

| Daily streams / horizon | Occurrences | Eager planner retained bytes | Lazy planner retained bytes |
|---|---:|---:|---:|
| 1 / 1 year | 365 | 151,552 | 672 |
| 1 / 10 years | 3,652 | 1,212,416 | 672 |
| 1 / 100 years | 36,524 | 19,398,656 | 672 |
| 8 / 100 years | 292,192 | 155,189,248 | 1,344 |

The first lazy formulation retained 2,144 bytes for one stream; eliminating double-ended flatten state reduces it to 672. It uses two allocations; the eight-stream construction additionally reallocates once while collecting cursors. Resetting and consuming an already exhausted program allocates and reallocates **zero** in all four controls. The ledger still stores actual executed history, so total forecast memory is not constant in the horizon. No whole-product speedup is claimed.

## Checkpoint and reproduction

749 workspace/all-target tests, 627 serial kernel tests, strict Clippy and formatting pass. Release native and SIMD WASM build; 20 actual WASM/Node tests, 101 complete native/WASM tables, production browser and local smart-HTTP browser Git pass.

The [source-only proof](../evidence.md#lazy-forecast-proof-tar-gz) includes shipping before/after trees, separately instrumented copies and pins, isolated drivers, raw measurements, 1,443 inputs and outputs, intermediate results, validation logs and the fair source inventory. It excludes executables and Cargo targets. Shipping source aggregates are before `3e484da43c209bd29d8dca86ff2bb05bef767f5e3b6758bdc65eabbd2eaf06b7`, after `d26655693fa68c86eee772c155db4783872789a71e8410073c1351704e4c1771`. Probe-only visibility hooks expose the planner without changing shipping visibility.

Build each driver with a separate `CARGO_TARGET_DIR`, `AXIOM_SPIKE_SOURCE=<variant> cargo build --release --offline --manifest-path <variant>-probe/Cargo.toml`. Run `lazy-forecast-proof 1200 8` for the largest planner case or `lazy-forecast-proof --cases cases.json` for the complete preservation matrix. The initial unlocked probe attempted an unavailable registry connection; both final builds use cached dependencies offline.

This checkpoint adds a reusable execution boundary and behavior-preserving memory reduction. It does not satisfy the whole-program half-size goal or complete forecasting policy, Available, historical watches or feature parity.
