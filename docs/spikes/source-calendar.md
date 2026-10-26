# Source clocks, acquisitions and calendar images

This group shares the underlying operations instead of adding independent parsers or financial inventories. Whole-asset acquisition is production `7ff568f`; checked source periods and incoming split headers are `e6e6f30`; calendar seeking is `419a58b`. The combined native, serial and browser validation is recorded in [VALIDATION](../VALIDATION.md).

## Acquisition is one inventory transition

An opening physical asset and a dated whole-asset acquisition now use `Action::Acquire` and the same checked parcel/component operation used by the first capital purchase. Opening versus posted mode retains its source meaning. Improving an existing asset still adds a cost component. Ordinary account, claim and loan openings keep their existing paths.

The private computed-operand target distinguishes quantity from basis. A live basis expression runs immediately before acquisition through the existing expression evaluator, with the acquired asset as receiver; it does not become a fabricated transfer or payment. Literal basis binds directly. Failed compilation restores the previous source context, and a failed acquisition publishes no partial asset state. Unknown basis and known zero remain distinct. `Action`, `Event` and the computed-operand record retain their previous measured sizes.

The actual-reference audit matches twenty accepted acquisition controls. Four duplicate/future acquisitions accepted by the reference remain rejected by native validation. A negative computed basis produces a reference diagnostic but leaves a lot behind; native execution rejects atomically. Two extra native expression spellings are extensions, not reference parity evidence.

## Lexical context is separate from financial time

One private checked inclusive `DayRange` supplies day/week/month/year geometry to source periods and read windows. The compiler's transient year/month context resolves short source dates, including deferred occurrence bodies. It adds no field to an event or compiled book.

Observation date, acquisition clock and recognition support remain separate. A receipt observed on February 3 with `for 2026-01..2026-02` has no cash or recognition before February 3. Afterwards its 59 USD is spread over the 59 covered days: the default year-to-date accrual is 51 USD on February 20. Month ends, including December 9999, are checked without stepping outside the supported calendar. A year/month heading must stand alone; a monetary row with only a coarse date cannot silently disappear as a heading.

An incoming header such as `2026-02-03 -> checking 59 USD` normalizes into the existing split-flow binder. Its concrete endpoint supplies receiver and binding context. This accepts the actual reference header form without introducing another component grammar. In particular, the audited amount-first *component* spellings rejected by the reference remain rejected. Native uppercase/quoted endpoint extensions and endpoints named `for` or `due` retain their previous meaning. Pending split headers retain native status inheritance; the reference posts their children immediately in the audited case.

## Seek the image of a cadence

A cadence defines formal bases from its original anchor. A landing maps each base into a due day: a day in its month, a day in its year, or the next chosen weekday. Many bases can map to one due day. The iterator now seeks into that landing's inverse interval rather than scanning and discarding duplicate ticks.

Each next call finds the earliest due day among the borrowed landing descriptions and resumes strictly after it. This handles mixed landings, sparse cadences and overlapping/clamped dates with one mechanism. It removes four iterator fields and 33 formatted shipping lines. No staging collection, cache or retained model field replaces the deleted state. An empty landing list preserves the anchor's anniversary; month-end clamping always starts from the original anchor.

An independent test oracle enumerates bases, applies landings, sorts/deduplicates and filters slices. Its 660 cases cover sparse and overlapping cycles, leap/month-end anchors and zero/extreme cadences; separate tests cover calendar limits, effective support and exhaustion. Eleven actual-reference fixtures match all compared forecast dates, committed/worth values, observed cash, next due dates and missed counts. Eighteen loan fixtures preserve their complete native baseline results. The reference's existing loan forecast differences remain outside this correction.

Luna inspected the actual optimized before/after CLI executables. The iterator and inspected calendar helper bodies contain no allocator references or calls. Seeking still performs conditional integer divisions, and helper outlining makes individual symbol-size comparisons unsuitable as speed evidence. This is a scalar calendar algorithm; it establishes no SIMD or measured throughput claim. Statistical SIMD and independent forecast parallelism retain their existing boundaries.

## Combined numerical control

The shared [source fixture](../../crates/kernel/tests/fixtures/source-programs/acquisition-and-coverage.ax) starts with 1,000 USD and a house with 100 USD basis. The incoming covered receipt raises cash to 1,059 USD; a subsequent live acquisition takes 10% of that balance as equipment basis, 105.90 USD. Selling it for 150 USD leaves cash 1,209 USD and gain 44.10 USD. The legal count sees the actual 59 USD receipt once, while accrual recognizes 51 USD by February 20. Kernel tests and actual WASM assertions check these independent values; complete CLI/WASM comparisons check the surrounding typed reports and cold/prepared forecasts.

The source changes add validation and previously missing behavior as well as removing calendar branches. They do not achieve the half-size goal or establish complete Claude-branch parity. The separate bounded original-source bridge executes 119 reference-clean books through both CLIs; it preserves eighteen report/policy differences and does not replay the original Rust assertions.
