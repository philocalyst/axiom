# Restricted dimensions: implemented runtime and independent evidence

The focused patch implements the reference's closed dimensional algebra, typed parameter/property construction and expression arithmetic in the existing interpreter. Main was never edited. Full static reference Ty inference is not recreated: source type failures still use the rewrite's existing evaluated-law diagnostic path. This distinction matters for invalid programs and is preserved in the evidence.

Final patch: patches/dimensions-final.patch. The original scalar archive remains unchanged (SHA256 8dc2e9032722b33b44fa58f2e5791c6ac13b2263cbd2ca1efe034cd914093687). Baseline and candidate Rust sources reconstruct from the included baseline and patch; source pins and patch-baseline hashes identify the exact inputs. No commits were made.

## Source-grounded rules and implementation

Reference core/unit.rs defines Number, Of(C), Per(C,C), Rate(C,Month|Year), Any. Its plus/times/over functions are copied as a small generic algebra, not arbitrary unit multiplication. Addition/comparison require matching dimensions; numbers scale dimensions; Per(U,V) times Of(V) produces Of(U) in either order. Of(U)/Of(V) yields Per(U,V) unless the dimensions already match, in which case it yields Number. Of(U)/Per(U,V) yields Of(V). Any/Any is forbidden. Matching period rates cancel, but rates do not multiply by durations or quantities. All 300 pair/operation combinations across 10 representative dimensions match the actual imported reference implementation, including repeated-unit prices, differing periods, Any and u32::MAX labels.

Reference engine/calc.rs (binary_typed, typed_value, product_typed, quotient_typed, unit_factor/scale_between) keeps prices as natural exact ratios and rounds amount-producing cancellation in the result commodity's quantum. Decimal Money already stores natural units, so the rewrite needs no quanta-ratio multiplication or new arithmetic: it calls the existing number scaling/division and shared allocation::cut. Of/Of exact division constructs a bounded natural price; Per and Rate retain the existing checked Scalar implementation. Decimal96 amount capacity and posted Quantity/parcel unit identity remain unchanged.

Value now carries Per(Scalar,two symbols,two precisions), Rate, Any, a dynamic Subject identity and written Zero. Constructors and dimension inspection expose the boundary. Explicit enum fields fit 32 bytes without unsafe packing, symbol bounds, mutable interning or a pair table. A uniform Dim<UnitMetadata> payload measured 40 bytes; the explicit fields avoid that cost with small constructors. The new dimension module contains 49 production physical lines.

Reference model/params.rs supplies declared USD or USD/MI dimensions, accepts natural scalar rows and specially parses compound row literals. The compiler follows that boundary: no synthetic USD/MI commodity or symbol is interned. Wrong-dimension rows are diagnosed and omitted while earlier valid rows survive. Forward slot declarations bind component symbols first and validate them after declarations; parameter rows resolve known components. Slots and temporal properties retain their declared dimension through the same constructor. Compound prices/rates cannot become posted quantities without cancellation.

Generic flow amounts retain Any; contract primary inputs use their declared unit, and an account-owned law can use one explicitly accepted commodity. A Subject carrier preserves an unknown owner's currency through self/local/owner projections, while explicitly named accounts remain concrete. This prevents a runtime observed commodity from deciding static dimensional compatibility. It also keeps the unchanged landlord's generic cost and land values compatible; no depreciation exception was added. Straight-line preserves its input dimension.

Reference calc comparison converts the left operand into the right commodity; sums convert right into left. The independent Any/FX test caught a missing target-quantum boundary: with `1 JPY = 1 USD`, .51 USD and 1 JPY typed Any compare equal after left→JPY rounding, while their sum is1.51USD. Explicit value conversion and implicit Any conversion now use Value::quantized through the same cut primitive. A scale<=precision check is a no-op for already quantized amounts. Amount inputs remain unrounded before multiplication; the original .005×2 regression remains intact. Run.convert and financial posting/storage were not rewritten.

## Executed reference cases and intentional differences

The archive contains 23 actual reference source runs plus the unmodified original 11-sam project probe. Positive cases establish .70USD/MI×44MI=30.80USD in either order, inverse cancellation, natural Of/Of prices, matching-price arithmetic/min/max/abs/caps, tiny-price half-even ties, negative ties, differing commodity precisions, scalar rows materialized into declared amounts, Any scaling/empty, and explicit holds. Raw effects include 2c, 3c, −2c, 100c and 200c at the quantum boundaries. Explicit conversion versions of guard/reparation/directional programs preserve prior financial intents: the reparations have 10 USD due 2027-04-15, a waiver/below-limit case produces none, and directional counts are 100 USD each. The Any/FX example produces 151c, 51c, 51c.

The original reference rejects direct .70USD/MI law literals as unknown commodities: compound literal special handling belongs to declared parameter rows. It rejects `let USD=7` during parsing (expected-name); Unit tokens are resolved as commodities, not locals. The rewrite now rejects commodity-token local binders at compilation, so no extra Environment hook was required for this invalid source form.

Three compatibility tests previously accepted Any/concrete mixing. Their original inline program strings are retained byte for byte; assertions now require the observed type errors. New independent converted-source fixtures retain the original guard, deadline and directional-count coverage. The reference rejects these invalid programs at compilation; the rewrite diagnoses evaluated operations and can continue subsequent statements under its existing policy. No new VM/control-flow policy was introduced. The existing scalar-zero/concrete-amount compatibility and explicit scalar financial conversion remain deliberate legacy extensions; written empty is now separate from missing Value::Empty and cannot mask missing-money faults.

One observed reference datum bug is intentionally corrected: `has price USD/MI` with natural price0.70 compiles but both inherited and explicitly authored properties read back as unset-property. Reference values.rs stores Num data but Value::of(Ty::Amount(_)) reads amount data. The candidate preserves the declared dimension and yields 30.80 USD; temporal price0.80 yields 35.20 USD. These are not labeled reference-equal results.

Reference declare/commodities.rs starts newly declared commodities at precision 0; props::settle_precision applies own/inherited declarations. The rewrite's previous fallback 8 made standard MI incorrect. New commodities now start at 0; existing registry metadata is retained by an unqualified redeclaration (preserving existing built-in currencies/import behavior), and explicit precision still overrides it. This is a scoped compatibility difference from strict reference declaration behavior for already known built-ins. Unknown implicitly created statement commodities retain their previous separate policy.

## Whole books, state and forecasts

The full comparison includes 61 books:49 prior financial/reference books plus 12 dimension fixtures. It compares complete Run debug states at six dates, diagnostics, report rows, agendas and forecasts. Fifty-three records match exactly. Seven changed dimension fixtures exercise the intended new behavior. The remaining changed old book is original 11-sam: VTI has no precision declaration and the actual reference reports VTI precision0 plus errors for1.62,1.66 and1.64VTI. The candidate now reports commodity-precision failures rather than the previous missing-holdings failures. Its six raw states and forecast payload are identical after removing diagnostics; all other old books match exactly. This includes the unchanged landlord, all 18 loan reference cases and the existing opening/rate/reconstruction/continuation cases. No financial fixture or standard-module bytes were edited.

Native/WASM matches 118 source/date cases exactly: 590 tables plus 118 forecast/diagnostic objects, release simd128 WASM via Node. Request sources are inline in inputs/web-requests.json. This verifies parity, not an independent financial oracle.

## Layout, allocations and performance

Measured native layouts: Value24→32 bytes (alignment8 unchanged); LocalEntry32→40; argument scratch104→136; Term/PropertyRef24→32; temporal layer64→72. ExprNode40, Program/Expression48, Temporal<Term>48, RuleFrame/RuleTask160, RuleMachine120, Context64 and Occasion80 remain unchanged. Actual private-type probe source/logs are retained; temporary layout tests were removed. Scalar remains16 bytes. No arbitrary symbol limit or per-unit-pair allocation is introduced.

The dedicated binary verifies 1000 natural-price cancellations allocate zero times. Paired release probes rotate baseline/candidate order across five processes, with three 10000-evaluation samples for arithmetic and three 30-fold samples for each real book. The final raw records and process ranges are retained; samples are noisy and no speedup claim is made. Final medians (ns):

| Evaluation | Baseline | Candidate | Allocations |
|---|---:|---:|---:|
| scalar thirds chain |136|139|0|
| reducible scalar limit |426|411|0|
| ordinary amount scaling |71|83|0|
| fractional input scaling |70|79|0|
| full96×63 fitted scaling |182|185|0|
| natural price cancellation |—|184|0|
| declared price application |—|116|0|
| inverse price cancellation |—|166|0|

No-law folds1252→1351ns,18 allocations unchanged; retained compile bytes13020 unchanged. Quarter/local folds3134→3190ns,23 allocations unchanged; retained compile bytes20900→20932. Real-book medians:

| Project / source bytes | Baseline ns | Candidate ns | Run allocations | Retained bytes baseline→candidate |
|---|---:|---:|---:|---:|
| freelancer /51626 |2283498|2406290|46|590253→590781|
| expat /41372 |3193667|3297768|42|586557→587085|
| employer /3599 |91680|98816|28|305619→305795|

Compile allocation counts2039/2314/1775 are unchanged. Representative run requested bytes295794→295922,232880→233008,31846→31846. Observable positions/effects/tallies/diagnostics in these timing probes are equal. Final median overhead is about 5.4%, 3.3%, 7.8%; process ranges overlap substantially. An earlier paired round measured about5–6% for freelancer/expat and a slightly faster employer. The 32-byte representation and dimensional checks have real costs; the evidence does not justify a zero-cost claim.

A proposed scalar-dispatch extraction was measured and rejected: it did not improve relative pure-number cost and made ordinary amount timings worse. Its source patch, pin and raw measurements are preserved separately. The retained implementation has one numeric dispatcher and reuses existing arithmetic/rounding. Final production change is +535 physical lines / +19693 bytes. Exact per-file metrics and hashes are in source-metrics.json/patch-hashes.json; tests and documentation are excluded from the production metric.

## Verification and remaining scope

verification.json and logs record 324 workspace tests, 278 serial kernel tests, strict workspace/all-target Clippy, formatting, the 300 actual-reference algebra comparisons, 118 native/WASM cases, financial differentials and portable reconstruction/profile execution. Final source is isolated under /tmp. The archive excludes generated targets and contains a per-file hash manifest.

The runtime algebra supports all five closed shapes. It does not replace the reference's full compile-time Ty/contextual expected-unit checker, add period-rate literal syntax, repair all legacy owner-currency/price modeling, or rewrite amortization/ledger math. Rate values execute through the public typed API; the reference's supported source parameter syntax remains USD or USD/MI. These limits are explicit rather than inferred from capability flags.

## Main integration

The patch applies after signed custody inventory without replacing its endpoint projections or payment eligibility. The combined main passes 373 workspace tests, strict Clippy and formatting. The isolated measurements above predate that integration. The [portable proof archive](../evidence.md#dimensions-source-tar-gz) has SHA-256 `02ee142c8873b999ffb425d2d9b3b38fec90a55f8f436979f1acbc8263051a09`. It preserves the frozen baseline, final patch, reference inputs, original measurements and reconstruction verifier.
