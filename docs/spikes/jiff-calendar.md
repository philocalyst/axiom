# Native Jiff calendar

`Day` now owns a checked `jiff::civil::Date`, restricted to years 0001 through 9999. Jiff supplies validation, day/month arithmetic, month-end clamping, weekdays and calendar boundaries. The private representation makes `date()` infallible; `from_date()` checks the book's narrower domain. Associated boundary constants remain const. Epoch conversion methods are no longer const; the workspace had no const callers. Integer serialization, hashing, Debug output and installment-anchor bytes retain their previous identity.

Calendar calculations use `days_since()` instead of converting both dates through epoch integers. Ordinary range exhaustion is checked before native addition, avoiding allocation of a Jiff error at the final date. Independent tests enumerate all 3,652,059 supported dates. Full-range daily and annual iterator cloning, seeking and consumption allocate, reallocate and free zero times.

The financial `Span` remains two integers. Its sequential months-then-days policy can require mixed signs: January 31 since February 1 is −1 month plus 30 days. Jiff's general difference is −1 day. Replacing that policy would change holding-period calculations. The eight-byte financial value delegates accepted arithmetic to Jiff; 432,000 independent month-end, leap, reverse and mixed-sign cases preserve its meaning.

## Imports and dependencies

Default imports use Jiff's native temporal parser and retain the written local date, including when a timestamp has `Z` or a numeric offset. They no longer format a temporary date string and parse it again. A layout containing `%` delegates to native `Date::strptime`; existing `YYYY`/`MM`/`DD` layouts and OFX suffix behavior remain available.

The actual Claude importer promises exact and compact calendar dates and explicitly rejects datetimes. The former native Time parser accidentally admitted a much broader ISO dialect. Common calendar datetimes remain an extension; advanced week, ordinal and fractional forms now require explicit layouts. In a retained 720-form investigation, 414 forms were accepted by Time; 82 retain default admission and all 414 work through explicit native layouts. This is an intentional default-policy change, not a claim of identical permissive parsing.

Production selects Jiff 0.2.37 and Jiff-core 0.1.1 with default features disabled and `std`/`perf-inline` enabled. No timezone database, OS clock, JavaScript clock or Jiff serde feature is needed. Time remains a dev-only independent calendar oracle. The kernel still requires neither a clock nor a filesystem.

## Verification boundary

The composed migration passes 1,277 native tests plus nine doctests, 1,140 serial kernel tests plus nine doctests, strict workspace/all-target/all-feature Clippy, formatting, four evidence-recovery tests and a full release SIMD-WASM check. Fresh release artifacts and browser execution are being checked separately; the preceding browser checkpoint is recorded in [VALIDATION](../VALIDATION.md).

An isolated 128-case comparison preserves all 2,176 complete typed financial tables, cold/prepared equality, compiled programs, references, source identities, postings and payments. Four 1,000-event compile probes preserve allocation/reallocation counts and request 8,040 fewer bytes. Eight import probes remove 1,000 temporary allocations and frees per 1,000 calls; advanced examples use explicit layouts.

Measured native layouts shrink `Event` from 272 to 264 bytes, `Part` from 192 to 184 and `SourceMetadata` from 88 to 80. `Day` is four bytes and `Option<Day>` six; `Posting`, `Book` and `Run` remain unchanged. These are target-specific layouts, not a total-memory or speed measurement. The migration adds a small amount of shipping source; it does not achieve the half-size goal. Optimized timing and assembly conclusions require their own executable boundary.
