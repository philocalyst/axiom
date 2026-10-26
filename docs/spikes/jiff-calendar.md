# Native Jiff calendar

`Day` now owns a checked `jiff::civil::Date`, restricted to years 0001 through 9999. Jiff supplies validation, day/month arithmetic, month-end clamping, weekdays and calendar boundaries. The private representation makes `date()` infallible; `from_date()` checks the book's narrower domain. Associated boundary constants remain const. Epoch conversion methods are no longer const; the workspace had no const callers. Integer serialization, hashing, Debug output and installment-anchor bytes retain their previous identity.

Calendar calculations use `days_since()` instead of converting both dates through epoch integers. Day addition checks the distance to its forward or backward boundary once; `unsigned_abs()` handles even the most negative integer without overflow. Ordinary range exhaustion returns before native addition, avoiding allocation of a Jiff error at the final date. Independent tests enumerate all 3,652,059 supported dates. Full-range daily and annual iterator cloning, seeking and consumption allocate, reallocate and free zero times.

The financial `Span` remains two integers. Its sequential months-then-days policy can require mixed signs: January 31 since February 1 is −1 month plus 30 days. Jiff's general difference is −1 day. Replacing that policy would change holding-period calculations. The eight-byte financial value delegates accepted arithmetic to Jiff; 432,000 independent month-end, leap, reverse and mixed-sign cases preserve its meaning.

## Imports and dependencies

Default imports use Jiff's native temporal parser and retain the written local date, including when a timestamp has `Z` or a numeric offset. They no longer format a temporary date string and parse it again. Explicit native formats use `strptime:`, for example `"strptime:%Y-%j"` for an ordinal date. This keeps literal `%` separators valid in existing `YYYY`/`MM`/`DD` layouts. OFX suffix behavior remains available.

One private `DateLayout` compiles and escapes the legacy format once per adapter. Row parsing borrows it. A byte-shape guard checks exact digit counts and literal bytes before Jiff parses the date: native strptime permits shorter fields and flexible whitespace, which would otherwise weaken the existing contracts. The guard neither extracts numbers nor implements a calendar. Captured memo dates compile once per statement outside the row loop. The compact/OFX layout borrows static format strings. Successful row-date parsing allocates zero times; configured legacy layouts retain one additional native-format String.

The actual Claude importer promises exact and compact calendar dates and explicitly rejects datetimes. The former native Time parser accidentally admitted a much broader ISO dialect. Common calendar datetimes remain an extension; advanced week, ordinal and fractional forms now require explicit layouts. In a retained 720-form investigation, 414 forms were accepted by Time; 82 retain default admission and all 414 work through explicit native layouts. This is an intentional default-policy change, not a claim of identical permissive parsing.

Production selects Jiff 0.2.37 and Jiff-core 0.1.1 with default features disabled and `std`/`perf-inline` enabled. No timezone database, OS clock, JavaScript clock or Jiff serde feature is needed. Time remains a dev-only independent calendar oracle. The kernel still requires neither a clock nor a filesystem.

## Verification boundary

The composed refinement passes 1,284 native tests plus nine doctests, 1,140 serial kernel tests plus nine doctests, strict workspace/all-target/all-feature Clippy, formatting, four evidence-recovery tests and a full release SIMD-WASM check. The input-layout spike separately passes 71 tests, including percent separators, exact-width validation, Unicode literals, OFX and captured dates; 3,000 successful compiled parses allocate zero times. Fresh release artifacts and browser execution are being checked separately; the preceding browser checkpoint is recorded in [VALIDATION](../VALIDATION.md).

An isolated 128-case comparison preserves all 2,176 complete typed financial tables, cold/prepared equality, compiled programs, references, source identities, postings and payments. Four 1,000-event compile probes preserve allocation/reallocation counts and request 8,040 fewer bytes. Eight import probes remove 1,000 temporary allocations and frees per 1,000 calls; advanced examples use explicit layouts.

Measured native layouts shrink `Event` from 272 to 264 bytes, `Part` from 192 to 184 and `SourceMetadata` from 88 to 80. `Day` is four bytes and `Option<Day>` six; `Posting`, `Book` and `Run` remain unchanged. These are target-specific layouts, not a total-memory or speed measurement. The migration and layout refinement add shipping source; they do not achieve the half-size goal.

At the earlier `aef4c28` boundary, nine alternating optimized driver trials measured calendar arithmetic at 2.60 times the previous duration, monthly scheduling at 0.274 times, and noisy compile/fold/query results near parity. Luna verified the exact driver provenance and inspected the shipping CLI. The CLI grew by 333,256 bytes (2.58%); retained cadence/landing helpers shrink while occurrence iteration grows. Repeated epoch conversion explains the calendar regression. The subsequent directional preflight removes one native date-difference call from day addition; it has independent semantic/allocation proof, but those earlier timings must not be relabeled as measurements of the refinement.

The actual reference also supports `YY`, single-letter `M`/`D`, and swapped-layout suggestions. Those forms remain separate completion work; the compiled layout here preserves the existing fixed-field grammar.
