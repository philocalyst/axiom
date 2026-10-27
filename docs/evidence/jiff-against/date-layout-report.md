# Legacy date fields and error-only swap guidance — sealed second stage

Base: the separate sealed Rule variant patch `c42c72e477eef3e180cb641ba577ebc17ed2664e7de94a6b1340a3538b953686`. Complete incremental patch: `evidence/fields.patch`, SHA256 `1845920828a6c346dfa3d2efe23d86f244510d5195854df98acb2b8c48ef009e`. It passes `git apply --check` against that exact isolated base. Main, both prior candidates and their patches remain untouched. Source pins, commands, artifacts and logs are in `evidence/`.

## Behavior and representation

Authored legacy layouts now accept exactly one YYYY or YY, MM or M, and DD or D, in any order. YYYY/MM/DD retain exact 4/2/2 ASCII widths. YY is exactly two digits and means 2000–2099. Single M/D accept one or two ASCII digits. Variable fields adjacent to another field are rejected at configuration, as are duplicate/missing fields and malformed tokens.

The private DateLayout retains three compiled byte spans with maximum widths and a short-year flag. The lexical guard matches borrowed literal runs exactly and checks digit counts; it extracts no numeric date values. Jiff's BrokenDownTime parser owns numeric parsing and calendar validation. For legacy YY only, the parsed year becomes `2000 + year % 100` before `to_date`. Explicit native `strptime:%y` retains Jiff's 1969–2068 pivot. Written local dates, default ISO parsing, year bounds and the exact OFX suffix contract remain unchanged.

All existing fixed-layout literal policies remain, including percent at any position, Unicode/whitespace literals and numeric separators. New variable forms reject numeric separators; the original reference rejects alphanumeric separators too. This gives each variable field one unambiguous boundary without a backtracking parser. Existing fixed numeric layouts such as `YYYY1MM2DD` remain valid, although the reference rejects that spelling. No blanket reference-policy claim is made for this intentional compatibility extension.

`DateLayout::swapped()` has an actual production caller in the reference's `sync::format::bad_date`: after an explicit legacy parse fails, it suggests swapped month/day only if that alternative parses. This candidate implements that behavior. Existing field spans exchange M↔D while preserving widths/literal positions, then the same compiler and plain Jiff parser check the alternative. The hint includes the source value and alternative pattern. There is no automatic correction, import, configuration mutation or recursive hinting. Default and native-strptime errors receive no hint; implicit compact memo captures use the plain parser too. Successful parses perform no hint work or allocation.

The stored modifier remains `Rule::Date`; no independent layout slot, box, cache or new dependency is introduced.

## Exact costs

| Native type | Sealed Rule base | This candidate |
|---|---:|---:|
| Rule | 56 B | 88 B |
| Spec | 96 B | 128 B |
| DateLayout | 48 B | 88 B |
| Option<DateLayout> | 48 B | 88 B |
| DateField | absent | 12 B |

The three descriptors occupy 36 inline bytes. Spec grows 32 bytes relative to the Rule stage. It remains 16 bytes smaller than the **pre-Rule compiled-layout stage's** 144-byte Spec; that comparison is not against the original aef String layout. No financial row layout changes.

Production delta versus the Rule stage: **+117 physical lines / +3985 bytes**. Tests: **+181 lines / +6636 bytes**. The field-language implementation accounted for 76 production lines before the requested error-only suggestion; the final delta includes that guidance and the plain implicit-capture call. This delivers missing behavior and is not a source-size reduction. `source-budget.json` contains exact per-file counts.

Configuration still requires one additional native-format allocation for a legacy layout. The allocation proof now exercises the maximum YY/M/D format expansion with 128 literal percent characters. It observes exactly one allocation, then **zero allocations across 4000 successful fixed legacy, variable/YY, OFX and native-offset reads**. Swapping/formatting can allocate only on an error path, as authorized.

## Executed proof

All **76 input tests pass**: unit 15, csv_views 3, embedding 4, patterns 20, identities 19 and reconciliation 15. Strict Clippy (`-D warnings`) passes for the library, unit tests and every integration target. The final candidate adds four unit tests and one integration test relative to the Rule stage; two extra YY/M/D capture cases extend the existing dropped-format integration test.

Coverage includes every field order and width combination with percent/Unicode/whitespace literals; all 37,200 YY/month/day combinations; pivot boundaries 00/68/69/99; leap/invalid dates; exact fixed and YY widths; signs/non-ASCII digits; missing/duplicate/adjacent fields; numeric-separator compatibility; OFX suffixes; captured dates after format drop; successful ambiguous dates retaining the authored interpretation; both-direction error-only hints; invalid-both/default/native errors without hints; and implicit compact captures without authored-layout hints.

An isolated differential probe compiles the **unchanged DateLayout implementation extracted from the actual reference calendar.rs**, with an explicitly documented adapter from its Day constructor to the frozen kernel's calendar representation. It compares **131,280 cases** against the final candidate and passes. This includes all field permutations/forms, valid/invalid digit/whitespace/calendar cases, adjacency controls and the exhaustive short-year set. It also exercises the reference's swapped method and records the known fixed-numeric-separator difference. The compared calendar years stay within the existing Axiom bounds; this is not a claim that the reference's wider Day domain is identical. Production deliberately retains the requested 0001–9999 bounds.

All compiler work used the root-authorized immutable aef Jiff kernel, exactly 64,965,040 bytes, SHA256 `fef17cadb71489297a41a3d36a289194a1ad6b80aaa73ff1dcbe262ecf5fa033`, and its pinned Jiff6a3/serde417/syntaxf7 closure. Its old two-bound day displacement is independently proven equivalent to main's directional implementation by root; these are input proofs against those exact frozen bytes, not a claim to have rebuilt current main. No Cargo command or kernel build ran here. Builds were sequential direct rustc/clippy-driver with bounded test/Rayon threads. Completed test/probe executables were hashed and retired.

The one test correction during development changed Result<Import>::unwrap_err to extracting the error without requiring Import:Debug; it changed no production behavior or test expectation. The former rejection of `YYYY-M-DD` was replaced with malformed `YYYY-MMM-DD`, since M is now an intentionally supported field; the newly valid form is covered by the positive permutation matrix. All original fixed-width rejection tests remain.
