This tiny follow-up keeps parsed indexed parameter syntax out of function literal namespaces. The frozen parameter/source-policy packages remain unchanged.

Actual before controls expose the bug: `param tally` with `count tally[year]` exits 1 and counts nothing, both for contextual year and a local year=2027. The actual reference exits 0 and counts 1 USD and 2 USD respectively. The reference also accepts `param total` with total[year], yielding the same 1/2 USD. All source files declare client explicitly; these are executed financial results, not empty checks or advertised capabilities. Exact source bytes, executable hashes and complete CLI output are in before.json/after.json. The comparator checks every counted amount and unit with exact Decimal equality, allowing only display scale differences. All four fixed rewrite results match the reference.

The production change touches only three existing expr.rs paths (+8 physical lines, no new state/type/dependency):

- Program::node skips Environment::literal_argument when the parsed Call.index is true. Its argument index is renamed to avoid shadowing the actual parsed index discriminator.
- Program::name_hints skips builtin fixed-argument classification for indexed syntax, so an indexed year use resolves to its ordinary local/contextual origin.
- Program::tally_reads only selects non-indexed tally calls, preventing a parameter's argument from being registered as a tally label.

Context's builtin metadata and dispatch are unchanged. In particular, ordinary tally(observed) still reads its fixed label even beside a local observed=99 USD; ordinary total(in,year,cash) retains its fixed period while total[year] reads the local year and selects its 2027 row. The source regression expects 5 USD, 10 USD and 2 USD for these three simultaneous reads. A local year→period rename edits both declaration/index argument and retains the 2 USD result. A real stdio probe confirms the argument's definition reaches the let declaration and rename returns both edits.

Three tests add 85 physical lines: two source integration tests and one parsed-hint/tally-read test. The latter also proves plain tally(year) retains its function lookup hint/read registration while tally[year] and total[year] do not. No evaluator, parameter journal, runtime-name guess or extra Environment hook was introduced. Any new total/read-period visitor in the claims branch must independently honor the same parsed index discriminator; that not-yet-present API was not guessed here.

Validation on the frozen source: 473 workspace tests, 374 serial kernel tests, all 23 existing protocol tests, strict workspace/all-target Clippy, formatting and WASM host check pass. No original fixtures were edited. No allocation or timing improvement is claimed; there is no new retained storage, and the existing SmallVec argument collector is unchanged.

Patch: index-boundary.patch SHA256 1e9029da317d8ec3697dcc932866e17eb3d8ab870ec47c6e569c2d935a07d02d. Exact baseline is the frozen parameter candidate, verified by its 350-file pin. Source pair and complete baseline/candidate pins permit review/reconstruction after applying the unchanged parameter bundle (SHA256 87b84564e58ac383687e27f11027f5ed01e4812d49b813e5f34d3587426833d0); this compact follow-up does not duplicate that archive. Main was never edited.
