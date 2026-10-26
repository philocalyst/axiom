# Envelope sources — isolated candidate

The candidate fixes unchanged `examples/10-budgeter` by treating an entity's declared `via` as its physical custody endpoint and its authored identity as the parcel spender. It adds no virtual account, Event/Part/Payment fields, second posting engine or second inventory simulator. Main was read only. The separate lifecycle patch is the prerequisite; its frozen candidate is this spike's baseline.

## Model and exact reference findings

`Book::motion` returns a borrowed ordinary Event or one copied executable view with physical endpoints and owner. Book retains authored endpoints under the source anchor. A controlled successful posted source captures that effective physical Event once in Payment; it does not retain a second full Event. Deferred sources retain their authored spender until settlement. Posting and law context use actual custody endpoints. Derived motions use the same resolution path.

One relief path handles physical and explicit entity sources. Its `ReliefPlan { takes, quantity, basis }` returns the exact selected quantity and basis together, removing the caller's repeated summation. An explicit spender takes its own tied parcels, then untied parcels, and excludes other envelopes. Selection precedes FIFO/LIFO/HIFO/exact/pro-rata policy. Internal transfers retain basis, acquired/held dates, tie and original parcel provenance; on-spend laws run when the owner's inventory is actually spent. Failed later compound legs rewind earlier relief, postings, payment captures, claims and history through the existing transaction.

The reference uses the entity's single declared `via`, not a search through all accounts holding its money. Independently executed multiple-custody cases prove the second account stays untouched. A dated `fund now via second` is accepted as a property amendment but does not rebind either a later source payment or a return: declared savings remains the endpoint. The candidate binds that declared fact as well. An entity without `via` remains an outside counterparty; no custody is guessed.

Base-currency shortfall becomes **signed plain debt in the same custody position**, for ordinary and envelope sources alike, leaving other envelopes intact. This representation depends on actual shortfall/plain state, never on whether an unrelated `via` name exists. Untied receipts repay this debt; tied receipts retain their full new restricted parcel and leave the debt outstanding. Positive held inventory can exceed net account balance. The explicit invariant is `physical balance = signed plain quantity + positive parcel quantities`; base face-value basis obeys the same signed conservation. Tests cover both positive and negative net custody, repayments, and a later spend from another envelope whose held quantity exceeds net balance. An actual-reference metamorphic test covers ordinary overdraft, untied/tied receipt and `all`, both with and without an unused custody declaration: the financial states are identical. Untied receipt100 sends50; tied receipt100 sends100 while cash retains debt50. Twelve dated raw reference checkpoints include balances, lots and available/free amounts. Revaluation distributes surviving basis only over positive parcels, preserving owed plain at its face. The old cash property test now asserts the stronger exact signed parcel-sum equality and basis conservation, rather than clamping negative balance to zero; no generated cases were filtered. Non-base disposal retains the rewrite's existing insufficient-inventory rule.

The existing compound binder now reads one small `flow::Inventory { account, balance, available }`: canonical physical identity, net target balance, and positive inventory for `all`. Target equations share physical identity across aliases. Actual reference `all` includes *all positive custody parcels*, including other envelopes, and excludes negative plain debt. Relief still selects only the spender/free parcels, so `fund all` can leave other envelopes backed by plain debt. This measured meaning is preserved; it is not changed to 'own held' or 'own plus free'. All/remainder and incoming compound funding forms are captured separately.

A newly tied parcel made from plain cash now starts on the authored transfer's day and anchor instead of inheriting the plain epoch/default origin. This is required to preserve meaningful dates/provenance on its later internal transfer and agrees with actual reference lots. It intentionally changes restricted parcel grouping, relief order and zero-gain realization records in some original projects.

Reference executable: archived Claude v0.3.0, reference commit recorded by main PARITY.md as `fed4762467258d6f8be8957c4f4d894fd57c1b59`. Relevant inspected sources: model/src/resolve.rs End, model/src/props.rs:840, model/src/lower/flow.rs:300; engine/src/source_tests.rs:450–585, engine/src/post.rs relief/ask_ties, engine/src/lots.rs Request::colour/allows/admitted, engine/src/ledger.rs everything. Raw programs, every reference balance/lots/register/available/check result and candidate comparisons are preserved.

## Evidence and explicit boundary

- **All 16 Budgeter captured reference-date balances match**, including both savings assertions, checking/wallet and the three previously inferred 80 USD withdrawals. At 2026-02-15 savings is **4813.75 USD**, previously 6400. The 1100 insurance payment and 486.25 car payment now leave savings. Existing accepted unexplained checking/wallet gaps remain visible. No input, diagnostic policy or pass filter was changed.
- **28 of 31 independent cases match reference balances.** They cover one/multiple custody accounts, free top-up, plain overdraft, untied/tied receipts, held above net, exact/pro-rata priority, mixed units, internal transfer, declared/datetime via, return, all, all-after-debt, compound all/remainder and law context.
- Two mismatches are explicit reference-supported **unknown-before-dynamic-inventory** gaps. Reference solves the prior checking withdrawal100. With a checking law deriving100 into savings, later `all` is350, rather than300. An affine source row with no terms is insufficient proof: a skipped unknown elsewhere can fund it through a law.
- The third mismatch is reference-unsupported negative opening syntax. The rewrite already accepted signed opening fragments; this candidate preserves that extension with canonical signed quantity/basis. It is tested but is not claimed as reference parity.
- The candidate therefore requires **no unresolved quantity anywhere in the earlier non-planned prefix** before trusting dynamic inventory during inference. It emits an Inference diagnostic instead of applying a zero-valued placeholder or guessing source inventory. This also bounds dynamic target reads. Known-prefix dynamic reads before later unknowns work: they reuse the exact existing Fold, stopping before the source anchor and current-day closing work. The reference-supported unresolved-prefix gap remains in raw comparisons, with failed balances and diagnostics, and is not counted as parity. Resolving it needs staged quantity solving/dependency proof beyond this candidate.
- **276 workspace tests**, strict workspace/all-target Clippy and fmt pass: 258 lifecycle-baseline tests plus 18 focused tests. They include complete continuation/replay observable equality, claim rollback, later compound overflow rollback, signed quantity/basis conservation, the cross-account law counterexample, and known-prefix inference.
- Actual release native/WASM execution agrees for **65 cases, 1040 complete query tables and 65 complete diagnostic sets**: all 17 main audit projects, 31 independent cases and 17 lifecycle/control fixtures. Sixteen lifecycle complete Run Debug outputs remain byte-identical; split return retains a reusable zero plain slot instead of a free slot. Its only raw differences are head/plain/free bookkeeping and zero scale; all 17 complete table/diagnostic sets, and split balances/claims/settlements/history, are unchanged. The exact split diff is retained. These are not project equivalence claims.

## Complete original-project comparison

All17 paths come exactly from main `docs/audit-examples.json`, at 2026-12-31, including the explore-v5 projects, employer and v4-sketch. Every source was copied unchanged, and every complete Run/table/diagnostic comparison and full changed Run diff is retained in original-project-comparison.json and project-outputs/.

Six complete Runs/table sets are identical: household, investor, shared, explore agency, explore budgeter and explore employer.

Eleven change:

| Original project | Changed complete query views |
|---|---|
|04-freelancer|register, lots, gains|
|05-family|lots, gains|
|07-landlord|lots|
|08-expat|lots|
|10-budgeter|balance, register, flow, available, budget, lots, gains, why, diagnostics, timeline|
|11-sam|lots|
|explore-v5/02-family|lots|
|explore-v5/03-triplex|lots|
|explore-v5/04-nomad|lots|
|explore-v5/06-family-addresses|lots, gains|
|v4-sketch|lots|

Outside Budgeter, balances and diagnostic sets are unchanged. Canonical signed plain is now retained in the ordinary overdraft projects too. Newly tied plain-cash dates/origins change parcel grouping/order and zero-gain slices; freelancer's four matched register Gain differences are decimal zero scale strings (`0`/`0.0`/`0.00`), not monetary gains. The raw complete comparisons preserve these differences rather than normalizing them away. changed-project-summary.json supplements the full path/diff evidence; anonymous/reordered lot rows are not claimed to have stable row identity.

## Measured cost and scope

Native Event 256 B, Part 176 B and Payment 296 B are unchanged. No product dependency or generated table is added. The focused patch adds **362 physical core production lines**, plus 6 semantic-profile consumer lines, excluding tests; line-counts.json includes every shared helper and consumer hunk. One evaluation-local `has_custody` capability is computed once from the immutably borrowed Book and gates only endpoint resolution; it creates no map or persistent Book/Run state. Inheritance, invalid via and additional-event execution are tested. Signed-plain representation does not depend on this capability. The binder's compile-time loan probe and existing asset relief call receive mechanical API adaptations; loan/asset lifecycle, MachineEvent ownership, scalar arithmetic, LSP and Posting.description are not replaced.

The ordinary 10000 coded-transfer fixture retains exactly **19 allocations, 0 reallocations, 3375633 allocated bytes, 4912 deallocated bytes, 10000 postings and zero payments** in both versions. Whole-book allocation records for all 17 original projects are in whole-book-allocations.json. Freelancer allocated 293614→304174 B (net retained bytes equal); expat 231112→231112 B; Budgeter 215227→225047 B while executing corrected financial work and retaining fewer live parcels. No allocation reduction claim is made.

Original final paired timing run: one CPU, Rust 1.99.1, identical pinned inputs/toolchain, 6 alternating version pairs, each 7 samples of 20 complete compiles/folds. Fold medians: freelancer 1.663→1.663 ms (~0%); expat 2.289→2.259 ms (−1.3%); Budgeter 1.401→1.437 ms (+2.6%); ordinary 10000 transfers 10.973→11.223 ms (+2.3%). Compile medians remain close. These are complete fresh folds; compile samples reuse warmed Source syntax caches in both versions. This semantic correction has **no speed-improvement claim**.

The first candidate's ordinary regression (+10.6%), tiny per-motion no-via check (+6.7%), and the earlier capability candidate's paired samples/source are preserved separately. One timing attempt that overlapped its rebuild is explicitly marked invalid and excluded. Moving the capability to Fold avoids per-motion alias work when absent; returning the relief plan avoids repeated basis/quantity summation. The final canonical representation is independent of the capability. Timings are original observations; the reproduction verifier does not rerun them automatically.

The candidate is reviewable rather than universally reference-complete. Returning an exchange remains the lifecycle patch's existing Unsupported case. Generic unresolved-prefix dynamic inventory remains explicitly diagnosed as above. The candidate does not expand inventory from arbitrary custody locations, change soft law-violation commit policy, or adopt a guessed `all`/via/return interpretation.

## Review and reproduction

Apply envelope-sources.patch after the separate payment-returns.patch. candidate-source-pin.json freezes this source; baseline source-pin.json identifies the exact lifecycle candidate. Main's later Posting.description/register Note addition lies outside changed constructors/fields and must be retained. Complete current-main test counts are not claimed for this older isolated baseline.

The portable source bundle contains baseline/candidate workspaces, unchanged input projects/reference cases, probes, original raw evidence, relative manifests and verifier. It omits targets/caches/compiler and WASM binaries/credentials. Only optional reference recapture requires the external reference executable; ordinary native/WASM reproduction uses the archived inputs. Main was never written or committed by this agent.

## Main integration

Main preserves later payment eligibility, sparse posted-control classification and register notes. `Book::custody` uses the shared address resolver instead of a separate suffix search; a regression resolves `me/jar` to `me/acme/jar`. The frozen isolated archive predates this small integration refinement. Its allocation and timing observations describe the frozen candidate, not a newly measured combined main.

The portable [source and proof archive](../evidence.md#envelope-sources-source-tar-gz) is 7,644,420 bytes, SHA-256 `cbeefcb11241bc89bba5e3fe9cdd319599b1b66fce100e5685b61567a7df03e3`. Extraction verification checked 986 file hashes, eight relative manifest graphs and an actual ordinary Cargo run.
