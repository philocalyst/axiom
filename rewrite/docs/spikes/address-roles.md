# Canonical account addresses and forced role placement

`address-role-bindings.patch` is the frozen kernel-only candidate. It clean-checks against main checkpoint `89089b2`; main was read only. It preserves the newer multi-root/versioned host dispatch and does not edit syntax nodes, scalar/unit representations, loan storage, or LSP rename code. The baseline source hashes and candidate production hashes are included.

## Authored behavior

These unchanged family declarations now mean what the actual reference CLI says:

```axiom
account me/acme/401k at fidelity
account jordan/bluefin/401k at fidelity
account family/riley/529 : 529-plan at fidelity
account family/mortgage at lender
```

The first two infer kind 401k, their person owners and employer roles. `family` takes the 529 owner slot and forces `riley` into beneficiary. Mortgage infers a debt kind. `me/401k`, `jordan/401k`, `riley/529`, `acme/fidelity/401k` and other ordered subsequences of role fillers resolve to canonical qualified account symbols. Declared names, source spellings and authored anchors retain their identities.

An account is addressed only when every leading component is an exact flat entity; entities may be declared later. Otherwise it remains an ordinary hierarchy. An explicit colon kind wins. An addressed account whose leaf names no account kind defaults to root asset, matching reference `declare.rs::account_kind`; ordinary hierarchy defaults remain unchanged. Invalid/non-literal declaration opened/closed values receive a diagnostic rather than becoming an unbounded window.

The matcher assigns a word only if every complete placement agrees. Explicit and inherited fills consume capacity; owner restrictions apply to both inferred and explicit owners. Single, optional, unbounded and finite remaining capacities are respected. Ambiguity produces a diagnostic rather than a first-fitting assignment. Failed/ambiguous placement attempts suppress only the consequent missing-slot cascades.

## Mechanism and boundaries

The candidate graph is the only graph. A capacity matcher tests each edge by fixing that word/slot and covering the other words. Infeasible edges are removed in place; removing an edge that belongs to no complete placement leaves the complete-placement set unchanged. The remaining singleton is therefore forced; multiple surviving edges are precisely the valid alternatives. One covering match first proves feasibility. The implementation uses augmenting paths and SmallVec scratch, with no factorial enumeration, slot clones, recursion, bitmask width, or 8-word/16-slot limit. Scratch is O(words + slots) beyond the caller's graph. Existing graph storage feeds diagnostics directly.

One immutable binding index owns canonical source bindings and dated candidate account references. Existing exact-value and suffix priority is retained; ordinary hierarchies retain their behavior. Address candidates are checked against inclusive literal opened/closed windows. Raw Names::intern/get/text remain raw: Value also contains property keys and locals, so globally rewriting Names::get would corrupt those uses.

Source names come from existing raw symbols and existing Program name nodes. Field roots are bound during compilation. Events, compound parts, contract endpoints, derived endpoints, supplied-account reads, fields and source references use the compiled index. Hot source resolution does not split paths, scan suffixes, allocate, or run another VM. A new query target binds once at its input boundary, then row matching uses its canonical symbol; arbitrary subsequences are not exponentially pre-enumerated. Globs retain glob behavior, and ^codes retain literal identity.

Static compound parts use their actual header day via existing typed flow IDs/ranges. Contract templates use context-free bindings and reject context-free ambiguity. Source-reference binding walks the existing source-ordered event stream, rotating its library/project slices to document order, and carries compound subtree days; it replaces the old contract-subject map without another metadata index.

Inferred roles reuse normal Property/ExprId storage and the existing expression interner. Validated single entity-valued roles return the existing PropertyRef::Value(Name) variant, so a caller local `acme = 1 USD` cannot replace an employer fact. Explicit and inferred roles, typed dated overrides, override expiry, and alias/full-name same-day precedence are tested. Ordinary computed properties still evaluate through caller locals, even when their expression ID is shared with a role literal. Changed subjects are canonicalized once before temporal compilation, preserving source precedence when spellings merge.

Actual reference evidence also establishes bare-name priority: a kind outranks an abbreviated account address; locals shadow first. `self is bank` works across accounts; `bank.balance` names a kind and is rejected by reference; `let bank = self; self is bank` remains valid. Existing Context::name implements that ordering with no Environment/AST hook. Qualified account names remain available.

## Actual reference and baseline evidence

`reference-numerical-comparison.json` records **all 13 nonzero holdings equal** after the documented debt-display sign normalization; USD net worth is **46,463.25**. The checking register has **508 equal rows**, comparing every date, amount, unit and running balance. No numeric subset was selected. Raw actual reference check/balance/register outputs and complete candidate state are preserved.

The unchanged family-address project goes from **17 errors to zero**. Rewrite clean audit checks rise **6 to 7 of 17**. The other **16 projects have byte-identical complete Run Debug, all 32 query tables per project, diagnostics and every source/name reference record**. Family changes 1,180 of 5,836 reference bindings and 18 of 32 tables. All 544 baseline/candidate tables, complete runs and reference records are frozen in the oracle directories and summarized in `baseline-comparison.json`.

This establishes the listed effect/report parity and diagnostic improvement, not complete reference parity. Reference's summary says 864 flows while rewrite records 868 postings; these are structurally different counters. The rewrite's 868/12 diagnostic pattern also occurs in original 05-family, whose full run is unchanged by this feature. Existing pricing/waiver/diagnostic differences are outside this address change. Reference register JSON exposes no row source anchors, so a cross-engine anchor-equality claim is not made. The candidate retains source locations and authored anchors and tests canonical references at their original source spans.

## Validation and actual costs

- **257 workspace tests pass**, including 10 focused address tests and two matching tests. The matching oracle independently enumerates 5,000 small random capacity graphs; a 40-word/32-slot case demonstrates the absence of reference's fixed limits.
- Strict workspace all-target Clippy passes.
- Release SIMD WASM builds. Real candidate WASM matches native for the standard **101 complete tables**, forecast cases, and **22 additional complete addressed-family tables**, including newly bound partial addresses and ambiguity diagnostics. JavaScript tests and Chromium smoke pass.
- The extra family WASM test caught an initial artifact-path mistake: binding generation from web/ wrote web/web/pkg, leaving the copied baseline package active. Correct absolute output generation and all reruns pass. Raw stale-package and probe-buffer failures are preserved, not counted as validation.

Release allocation probes use identical serial builds (LTO disabled, 16 codegen units), with compilation after warm-up. Results are complete compile/fold measurements. Timings on the shared machine are noisy; allocation counts/bytes are reproducible.

| 10,000-transfer source | Compile alloc/realloc baseline -> candidate | Compile allocated bytes baseline -> candidate | Retained compiled heap baseline -> candidate |
| --- | --- | --- | --- |
| Plain accounts | 851/86 -> 850/82 | 6,172,560 -> 6,172,304 | 5,672,989 -> 5,672,989 |
| Two hierarchical accounts | 844/86 -> 849/82 | 6,136,888 -> 6,137,672 | 5,637,405 -> 5,637,989 |
| Two addressed accounts | 844/86 -> 861/82 | 6,136,888 -> 6,138,897 | 5,637,405 -> 5,638,754 |

All three folds have identical **21 allocation / 0 reallocation calls, 3,377,393 bytes allocated, 3,370,721 retained Run bytes** in both variants. Plain compilation removes the old endpoint scratch vector. Hierarchical/addressed books pay for persistent canonical bindings and inferred role facts. Book/Snapshot inline sizes grow **48 bytes** (1152->1200 and 2152->2200); these stack/object bytes are separate from the retained heap counters.

The matching common family case allocates zero. The eight-word/eight-slot ambiguous case also allocates zero after in-place pruning (the original draft allocated a second result graph; its measurements are retained). A 40-word/32-slot run needs only 4 scratch allocations, 2 reallocations and 1,920 allocated bytes. In one representative release batch, 100,000 common cases took ~16.6 ms versus reference's unit-propagating ~5.3 ms; 100 eight-way ambiguity cases took ~3.6 ms versus ~40.0 ms. Thus the common primitive is slower by a small absolute amount and the branching case is much faster; this is not a universal speedup claim.

Net formatted production size grows **840 physical lines**, chiefly the 100-line matching primitive and the address/role/index mechanism plus integration. It removes the old per-event suffix scan and contract-reference map, but is not a source-line reduction. `source-line-comparison.json` reports every file; tests/probes are separate. No financial report replay or parallel role journal is added.

## Remaining boundaries and rename counterexamples

Multi-valued entity roles participate in placement and address lookup; expression projections of relation sets, weighted/shared ownership address expansion, richer relation ontology, dynamically changing address identity/ownership/windows, and full reference place-vs-party ranking are not completed here. Literal declaration windows are bounded explicitly. A contract template requiring different dated resolutions across occurrences remains a context-free ambiguity error; static compound occurrences have their actual day. Exact declared-value priority retains current rewrite behavior.

Canonical whole-token Reference entries are enough for current account navigation, but do not encode entity components or implicit kind uses inside an address token. Qualified field-token component navigation also needs precise component uses. Existing rename therefore remains semantically unsafe; it is not modified by this patch.

`rename-counterexamples.json` reproduces the current rename body's reference edits without transport: account rename drops prefixes/kind/employer, kind rename loses implicit account kind, entity rename leaves address words behind, and authored me rename loses default-owner birth facts. The preserving account/kind edit plans in the same file retain quantities and roles by preserving prefixes and adding explicit kind annotations. `name-collisions/` holds actual reference priority/local-shadow cases, including rejected unvalued amount expressions and the accepted valued variant.

The next separately exported rename spike will use one semantic edit planner for prepare/rename, update bound components and implicit kind dependencies, preserve prefixes/kinds, guard reserved me, recompile proposed edits, reject collisions/unrelated binding changes, and preserve current host versions/multi-root dispatch. Primary address sources remain frozen while that work proceeds.

## Artifacts and reproduction

`address-role-bindings.patch`; this report; baseline/candidate source trees and hashes; raw reference outputs; all-17 oracle directories; numerical/reference comparisons; allocator JSON-lines and layouts; matching probe; release/build/test logs; actual WASM package; `family-wasm.mjs`; browser screenshot; and rename/collision counterexamples are included. Earlier exchange/item-basis, register and monitor evidence remains in the original directories. Portable monitor evidence is `/tmp/axiom-sol-monitor-spike.tar.gz`.

Use separate CARGO_TARGET_DIR values for baseline and candidate. Environment: PATH=/workspace/toolchains/cargo/bin:$PATH, CARGO_HOME=/workspace/toolchains/cargo, RUSTUP_HOME=/workspace/toolchains/rustup, CARGO_INCREMENTAL=0. Debug tests use CARGO_PROFILE_DEV_DEBUG=0. Release probes use CARGO_PROFILE_RELEASE_LTO=false and CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16. Run cargo test --workspace, cargo clippy --workspace --all-targets -- -D warnings; kernel examples address_oracle, address_alloc, placement_alloc and rename_counterexamples reproduce the evidence. WASM binding output must be the actual candidate/web/pkg, not a nested web/web/pkg.
