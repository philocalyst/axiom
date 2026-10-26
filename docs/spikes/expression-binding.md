Historical isolated spike. [Source archive](../evidence.md#expression-binding-source-tar-gz), [measurements](expression-binding-results.json), and [arena change](expression-binding-arena.patch) preserve its evidence. Paths below record the actual experiment environment. To reproduce after the production expression API changes, point the archived manifest at baseline commit `c9ecb66` rather than the current kernel. This is not shipping kernel code.

The ra-jit discussion below assessed a hypothetical DSL backend. The user intended a developer build/run accelerator; the subsequent [actual execution experiment](ra-jit-developer.md) measures that use and includes a portable source bundle.

# Recommendation

Keep the existing arena evaluator. Replace source-string expression references with `ExprId`, then bind names, property keys, functions and guaranteed local reads once. Do not add ra-jit or another VM to the kernel.

This removes repeated work with a much smaller semantic and dependency surface. It does not make current evaluation allocation-free: current evaluation already made zero allocations in these measured ordinary expressions. The improvement is fewer lookups, comparisons and repeated name interpretation, plus fewer owned copies of expression text in the compiled book. Whole-book speed and compile-allocation reductions have not been measured.

## What was inspected

- Main repository HEAD when inspected: `c9ecb6680e92abea963957d1f49ba41c7a56c27a`; working tree includes the parent's ongoing changes. No main-workspace files were edited by this spike.
- Original expression source snapshot: `/tmp/axiom-sol-jit-spike/kernel-expr-original.rs`, SHA-256 `82daa91787a02fa0773be3f77e489bd04166147ff51819b1cb44f96e5152a081`.
- `/workspace/axiom/rewrite/crates/kernel/src/expr.rs`: `Program` already stores a flat `Vec<Node>`; recursive traversal has lazy `If`, short-circuit `And`/`Or` and lazy `IsAny`. Names, unit names, supplied targets and function names still come from source spans at runtime. `evaluate(text, env)` asks `env.program(text)` on every call.
- `/workspace/axiom/rewrite/crates/kernel/src/model.rs`: `Instruction`/`DerivedFlow` and `Term::Expression` own strings; `Book.expressions` is `BTreeMap<String, Program>`. `property_at` re-resolves its string key through `Names`, despite `terms` already being keyed by `(Sym, Sym)`.
- `/workspace/axiom/rewrite/crates/kernel/src/ledger/laws.rs`: `apply_rule` invokes expression lookup for each ordered instruction; `Context.program` does the BTreeMap lookup; `Context.name` resolves symbols, reverse-searches locals, matches builtins, splits dotted names, and performs dated property/tally fallback. Nested property/parameter expressions repeat string lookup. `Context.parameter` repeats textual-name resolution before its already-indexed scope/version selection. These are source-identified repeated operations, not a CPU profile of the complete fold.
- `/workspace/axiom/rewrite/crates/kernel/src/governance/order.rs`: tally dependencies are extracted by scanning programs and rediscovering literal names; literal tally names are interned before runtime.
- `/workspace/axiom-reference/claude/crates/model/src/law.rs:327`: the reference already has `NodeId`, typed `Op::Var`, `Op::Local(NodeId)`, `Op::Field`, `Op::Param` and `Op::Call(Func, ...)`. `/workspace/axiom-reference/claude/crates/engine/src/eval.rs` retains node scratch for subexpression diagnostics. `/workspace/axiom-reference/claude/crates/syntax/src/expr.rs` explains its post-order arena. This supports prebinding as a proven design direction; it does not establish that the rewrite must reproduce the reference's full evaluator or rational numeric model.

## ra-jit assessment

Read-only clone: `/tmp/axiom-sol-jit-spike/ra-jit`, commit `f99186a88219236119e58f84cd3a0b55e262f3dc` from `https://github.com/indexable-inc/ra-jit`.

At that commit:

- `README.md` describes a Rust incremental-development compiler: rust-analyzer/Salsa retain a project and Cranelift recompiles edited Rust functions. Its headline measurements concern edit/build latency, not execution speed of financial DSL expressions. It does not directly consume this DSL arena.
- `README.md` and `docs/support.md` require exactly Rust **1.99.0 plus rust-src** for ABI/layout agreement with cargo-built code. The available rewrite toolchain is **1.99.1**. No different toolchain was installed and ra-jit was not built or benchmarked.
- `README.md` describes a several-GB daemon for small Rust projects, tens of GB for the largest. `crates/hir-ty-codegen/Cargo.toml` adds vendored rust-analyzer crates, Cranelift 0.136, object/linker machinery, wasm-encoder, etc.; the optional LLVM producer needs LLVM 20. `docs/architecture.md` states functions compile individually without cross-function inlining.
- Native development paths target Linux x86-64/AArch64 and macOS arm64; Windows cargo integration falls back. This is not a common native/browser kernel backend.
- `docs/support.md` records wasm backend results from an older branch/toolchain, no current wasm CI, and only one `wasm32-unknown-unknown` page. `crates/ra-jit-wasm/Cargo.toml` explicitly labels its unpublished, separately-workspaced browser compiler a **spike**. It exists; saying ra-jit has no wasm support would be inaccurate.
- Native live code loading uses executable mappings, protection changes, pointer writes and platform-specific unsafe FFI: `crates/ra-jit-live/src/linux.rs`, `macos.rs`. The wasm route instead needs generated modules, shared memory/table patching and linking. Neither runtime is needed for symbol-bound arena evaluation.
- `SECURITY.md` calls the project a prototype without security review and says it is not a checker. `docs/support.md` records incomplete borrow checking. This is a maturity/correctness consideration, not a claim that exact Decimal arithmetic is impossible with ra-jit.

To use it as a DSL runtime backend would require translating DSL semantics to Rust, supplying compilation context and finance routines, maintaining spans and audit origins through generated code, and keeping a browser backend. It would still need explicit checked `rust_decimal` operations; changing to `f64` or blanket scaled `i64` would change the financial contract. There is no demonstrated benefit here that justifies that machinery. It may be separately evaluated later as a developer build accelerator, outside the kernel.

## Reproducible isolated spike

Files:

- Harness and actual-book sampling: `/tmp/axiom-sol-jit-spike/bench/src/main.rs`.
- Copied parser/evaluator with one added `BoundSlot` node and binder: `/tmp/axiom-sol-jit-spike/bench/src/expr.rs`.
- Exact diff from original: `/tmp/axiom-sol-jit-spike/arena-changes.patch` (the new arena behavior is about twelve lines plus a trait method/variant).
- Competing stack-bytecode lowering: `/tmp/axiom-sol-jit-spike/bench/src/bound.rs` (exploratory comparator, not proposed production code).
- Raw measurements: `/tmp/axiom-sol-jit-spike/results.txt`; parsed data: `results.json`.
- Exact real-book expression key set: `/tmp/axiom-sol-jit-spike/actual-expressions.txt`.
- Build log: `/tmp/axiom-sol-jit-spike/build.log`.
- WASM compile-check log: `/tmp/axiom-sol-jit-spike/wasm-check.txt`.
- Independent manifest/lock: `/tmp/axiom-sol-jit-spike/bench/Cargo.toml`, `Cargo.lock`.

```
source /workspace/toolchains/activate
CARGO_TARGET_DIR=/tmp/axiom-sol-jit-target cargo run --manifest-path /tmp/axiom-sol-jit-spike/bench/Cargo.toml --release --locked --offline
CARGO_TARGET_DIR=/tmp/axiom-sol-jit-target cargo check --manifest-path /tmp/axiom-sol-jit-spike/bench/Cargo.toml --target wasm32-unknown-unknown --release --locked --offline
```

Rust 1.99.1, release thin LTO, one codegen unit. `rust_decimal` 1.43.0 and other relevant dependencies match the rewrite lockfile. All writes are under this spike's `/tmp` directories. The kernel dependency has default features disabled; main-workspace build targets/locks are not shared.

Each measurement warms 1,000 evaluations, then runs seven batches of 100,000 with black-boxed input. Times are median nanoseconds/evaluation; raw data retain ranges. `stats_alloc` observes allocations/reallocations. No CPU pinning or whole-book profiling was performed, and other agents were building concurrently.

Synthetic cases use a 1,000-expression map. The real-book cases compile all 21 unchanged `.ax` files under `/workspace/axiom-reference/claude/examples/04-freelancer`, obtaining **155 compiled expressions, 39 rules and zero compilation diagnostics**. Those baseline measurements call the **actual current kernel Program and exact real Book.expressions map**, with a minimal Environment implementing the same symbol lookup and reverse local search used by Context. They are not a complete Context/fold run. The candidate uses the copied parser/evaluator, adding only a direct slot node; bytecode reuses the same binary arithmetic implementation. Actual USD units and the real interner are retained, while numeric local values are supplied by the harness. Four exact compiled strings are selected from the shipped US tax module's emitted expressions.

The displayed counters are **zero allocations and reallocations per 100,000 evaluations** for every measured evaluator. All 52 selected value/error/lazy-control-flow checks pass for each candidate; the four real expressions also compare equal across the copied arena and both candidates. No complete candidate whole-book equivalence suite exists. The WASM target compile check passes; no browser runtime or WASM performance run was done.

**Actual current kernel, actual freelancer expression map, supplied locals (ns/evaluation):**

| Expression | String lookup + arena | Direct arena | Bound slot arena | Bound bytecode |
|---|---:|---:|---:|---:|
| `ordinary-tax + tax-through-gains - tax-below-gains` | 86.79 | 70.6 | 40.89 | 45.5 |
| `short-loss - short-used` | 76.59 | 38.21 | 17.38 | 29.88 |
| `long-loss - ( loss - short-used )` | 100.79 | 76.87 | 44.83 | 45.58 |
| `short-net + long-net` | 52.96 | 38.88 | 18.31 | 31.79 |

**Synthetic expressions, 1,000-entry map, copied baseline arena (ns/evaluation):**

| Expression | String lookup + arena | Direct arena | Bound slot arena | Bound bytecode |
|---|---:|---:|---:|---:|
| `(amount - deduction) * 0.24` | 64.83 | 50.09 | 30.5 | 43.97 |
| `amount > limit and years > 1` | 150.18 | 74.05 | 52.27 | 72.98 |
| `if amount > limit then (amount - deduction) * 0.24 else amount * 0.1` | 162.61 | 96.46 | 58.43 | 71.04 |

The manually compiled checked-Decimal arithmetic reference was 19.77 ns/evaluation. That is a known expression compiled normally with rustc, not ra-jit.

The actual-book local arithmetic benefits most from binding because each original local read searches both the name interner and the ordered local vector. Its bytecode competitor is slower than the bound arena despite adding more code and scratch. Source-map lookup costs are meaningful but text/map dependent, as the synthetic data demonstrate. The compiled checked-Decimal arithmetic reference measures only a hand-written known expression and is not ra-jit output.

## Small API and data layout

Start with handles and retain the existing `Program` implementation and source text:

```rust
#[derive(Clone, Copy, Debug)]
pub struct ExprId(u32);

pub enum Term {
    Value(Value),
    Expr(ExprId),
}

pub struct Book {
    // ...
    pub expressions: Vec<Program>,
}

impl Book {
    pub fn eval(&self, id: ExprId, env: &impl Environment) -> Result<Value, Error> {
        self.expressions[id.0 as usize].evaluate(env)
    }
}
```

Replace expression fields in instructions/derived flows with `ExprId`; a compile-local text cache can deduplicate parsing without becoming the runtime API. Preserve expression source access for diagnostics/dependency analysis. This alone removes runtime program lookup and repeated instruction/key text ownership. A single global node arena is optional, not necessary for the first useful change.

Then change name-bearing nodes to bound operands, in the **same arena**:

```rust
enum Target { Self_, Owner, From, To, Named(Sym) }
enum Read {
    Builtin(Builtin),
    Name(Sym),                 // preserves dynamic property/tally/name fallback
    Property(Target, Sym),    // binds key and head, reads value at runtime
    Local { slot: u16, fallback: ReadId },
    Unknown(Span),             // error only if evaluated
}
// Node::Read(Read), Node::Call { function: Function, args, index }, ...
```

These are illustrative operands, not a request for a second instruction language. `fallback` is an arena reference to an ordinary bound read so the enum is not recursive. `Function` distinguishes builtins and parameters. Retain a cold spelling/span table for error wording; keep checked Decimal operations, units and current branch traversal. Expose `property_at_sym` as the internal property entry point; the existing `property_at(&str, ...)` can remain as an adapter.

## Incremental migration and semantic boundaries

1. **ExprId only.** Compile expressions once, store IDs in instructions, flow amounts, parameter scalar rows and temporal property terms. Keep `Program::source` and present evaluator behavior. Preserve invalid-expression diagnostics: moving parse failures to a new time or suppressing the existing runtime failure can alter diagnostic counts/order. An explicit poisoned expression entry may be needed until that contract is intentionally changed. Convert governance dependency discovery to IDs and prebound tally symbols. External convenience `evaluate(text, env)` can remain a compile-and-evaluate adapter; the ledger must use handles.
2. **Bind stable syntax, not current values.** Intern number units, namespaced purpose names, dotted heads/property keys and supplied account targets after declaration/module closure and tally-line interning. Decode functions and `tally`/`total` literal-argument positions at binding time. Current literal arguments intentionally bypass ordinary name/local resolution; treating every argument as an ordinary read changes semantics. Preserve unresolved references as runtime errors on visited paths. Keep source spelling for exact Unknown errors.
3. **Locals preserve execution order.** The existing `Check` may skip an `otherwise` instruction range containing `Let`; a later same-spelling name may therefore need builtin/property/tally/name fallback. Reserve one optional slot per distinct local symbol per law, clear it at every rule/occurrence, and update it only when its Let actually executes. Duplicate Let names overwrite that slot, matching the current reverse search. Read a filled slot first; otherwise take the exact original name fallback. This also preserves a local shadowing a builtin such as `amount`. Do not eagerly fill local slots or compile skipped Let effects into values. `When` still ends the program, and `Check` keeps its current forward jumps. Scratch capacity can live in RuleMachine just as the current locals vector does.
4. **Temporal properties stay dynamic.** Bind only `Target` and property `Sym`; call the existing dated, inherited property lookup on every read. Keep asset-part special cases for cost/basis/in-service and improvements. Preserve Empty-vs-Unknown behavior and the current fallback order. Nested `Term::Expr(ExprId)` must enter/leave depth exactly as today; retain the existing recursion/depth guard. Prebinding is not temporal memoization.
5. **Parameter namespaces stay correct.** Resolve `(rule.scope, plain_parameter_sym)` at compile time only when that evaluation context is fixed. The current nested property expression inherits the caller's Context scope; globally deduplicating/binding solely by text would incorrectly freeze the first caller's namespace. For shared expressions retain `ScopedParameter(Sym)` resolved against runtime `scope`, or key a binding by expression plus relevant scope/local layout. Shared property and parameter-scalar expressions can also observe the caller's locals through the same Context; retain symbolic local lookup there until a correct caller-specific binding exists. Keep ambiguity errors lazy, year validation, key validation, version selection and schedule-row handles unchanged. Parsing can still be shared independently of binding.
6. **Supplied values stay occurrence-bound.** Bind the account symbol once, but read the current occurrence's supplied posting range and holding at runtime. Keep the missing-contract/type failure and unit checks. Never precompute a supplied amount for a whole law or across occurrences.
7. **Control flow, effects and diagnostics stay ordered.** Keep existing recursive `If`, `And`, `Or` and `IsAny` traversal, including error precedence and unreachable-error suppression. Leave state reads (`total`, balances, tally, properties) at their existing instruction positions; earlier laws and instructions can change their results. There is no common-subexpression elimination across effects in this proposal. Preserve triggering event/law/instruction locations, related spans, source anchors, effect lineage, and exact diagnostic ordering. Attach an origin/span to ExprId or keep current Instruction/Program source links before replacing owned strings. ID values identify compiled expressions, not audit facts.
8. **Validate narrowly, then completely.** First run the existing expression/unit/calendar/error tests and native/WASM parity. Add meaningful oracle cases for conditional/repeated Let shadowing, nested property scopes, changed property dates, parameter ambiguity, supplied amounts in two occurrences, recursive depth failures and skipped Unknown/Arithmetic errors. Then compare full outputs/diagnostics/provenance on unchanged freelancer/tax/depreciation books and continuation/rollback suites. Benchmark whole books before claiming end-to-end speed or allocation savings.

No production patch or commit was made. The slot arena is a measured feasibility sketch; its simple unconditional slot binding is safe only for the harness's fully supplied locals. The migration above supplies the missing runtime fallback semantics needed for the real language.
