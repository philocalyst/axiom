# Laws and params in the shipped systems: an inventory

What `crates/model/systems/*.ax` say in `law`, `param` and `kind` bodies, with v5's semantics (the reference
implementation: `/Users/philocalyst/Projects/axiom/crates/{syntax/src/law.rs, model/src/law.rs, model/src/laws/,
model/src/params.rs, engine/src/eval.rs, engine/src/fire.rs, report/src/{tax,closings,limits}.rs}`), and the figures
v5's own binary prints for the examples, which are v6's acceptance numbers.

## Grammar

- Items: `system a/b`, `use x`; `kind K : P`; `purpose p [: parent]`; `entity e : K` with `purpose p` / `pays p`;
  `param NAME [UNIT]` with rows; `law NAME [overrides X]` at top level, in a `kind` (us.ax:90) or in a `purpose`
  (10-budgeter accounts.ax:57).
- `extend KIND` (v6): laws another system adds to a kind it does not declare. Only `law`s may be written under it (a slot,
  a default, a purpose or a `pays` is the kind's, and is an error that says where the kind is declared, with a choice that
  moves the line there when that is a file of the book). An unknown kind is an error with the nearest kinds as fixes, and
  two systems may extend one kind. A law in an extension is a law of the kind, so it governs the places of the kind, but it
  belongs to the extending system: the params it reads and the tallies it counts are that system's, and it governs only on
  the days the system governs the return.
- Kind bodies: `deferred`, `owner taxpayer`, `claim`, `restricted`; `has NAME TYPE [optional]`, `has filing one of
  single | joint`; defaults (`taxed-by-kind false`, `children 0`); `basis zero|cost`, `select fifo|prorata|hifo`,
  `liquidity 5d`; `pays P`; `takes pre-tax-deferral from wages` (an arrival for FROM at that kind of place is
  re-purposed TO).
- Lexing: names contain `-`, so binary minus needs spaces (`short-loss - short-used`); unary `-amount` has none.
  Names may start with digits (`529-plan`). Purposes are `#name`. Orphan `///` blocks occur (ca.ax:37) and are not
  errors. Forward references occur (us.ax:94 uses `#pretax-benefit` declared at us.ax:110).
- A law: one trigger line, then steps in order.

## Triggers

- `on in`: value arriving at a place; `amount` (own unit), `sales-tax` (the tax a price holds), `of` (the asset the flow is `of`, tested by kind: `of is rental-home`; `empty` for none), `from`, `to`, `purpose`, `date`, `year`. `on in from X | Y`
  = `when from is X | Y`. `on out`: departures.
- `on gain`: once per relieved parcel slice, at the relieved place (`from` = that place, `to` = the flow's target);
  `gain` and `proceeds` in base currency; `amount` = parcel quantity; `held` = Span since acquisition; `depreciation` (v6) =
  the basis the laws had consumed from the parts of an asset by the day it was sold, known to the sale of an asset only. Base-currency
  money in a plain account never realizes. In a pro-rata place (529) only the zero-basis growth fires; 401k/HSA are
  all-zero-basis so the whole withdrawal is gain.
- `on flow`: a flow of a purpose subtree (purpose-owned laws), or a flow `of` an asset (`kind home`).
- `each year closing 04-15`: for year Y, runs on Apr 15 of Y+1; `year` = Y; bare `tally(x)` reads Y; `x[year, …]`
  reads the row for Jan 1 of Y. Once per (law, resident entity, year) when residence overlaps Y; only if the closing
  day is on or before the run's horizon ("now" is an input). Sees flows dated up to the closing day recognized into Y
  (a January `for 2025` payment counts).
- Also: `each year` / `each month` (period's last day), `by EXPR`, `always`, `on spend` (restricted entities).

## Subject, owner, scope

- A system's top-level law: `self` = `owner` = the resident entity, for each system in the `lives` lineage.
- A law in a place kind: every place of that kind or under it; `self` = the place, `owner` = its owner.
- A purpose-owned law: `self` = the flow's owner. A thing-kind law (`home`): `self` = the asset.
- `on in`/`on out` skip internal flows: both ends inside the subject (a place: its subtree; an entity: the
  asset-class places it owns, not `me` and not parties). So system laws ignore checking→savings; a 401(k) kind law
  sees checking→retirement. `on gain` is never skipped, hence `to is market | tax-deferred` guards.

## Steps and expressions

- `when C` (false or fault stops the law), `unless`, `let n = E`.
- `count E as T`: appends to tally T; skipped if zero/`empty`.
- `owe E to ENT [by D] [as N]`: an obligation; skipped if zero; negative is a refund; `by` defaults to the firing day,
  `as` to the law's name.
- `require C ["msg"]`, `warn C ["msg"]`: violation when C is false; the law's doc text gives the note (first
  paragraph) and help (paragraph starting `To fix:`). Once per (law, step, subject, window: the counted year).
  A `!` on the triggering flow waives it.
- Any comparison of two amounts with `< <= > >=` records a reading {counted, limit} per (law, step, subject, year):
  the `limits` table ("deferral-limit on retirement | 2026 | 1,600 | 24,500 | 22,900 | 6.53%").
- `require C else owe E to X by D as N "msg"`: on failure, a penalty obligation (not an error); `!` waives.
- Evaluation is total: a missing param row or unset property is a fault; fault in `when` stops the law; in
  `count`/`owe` skips that effect. Missing figures reported once per year.
- Effects apply after the law ends; later steps of the same law see its earlier counts.
- Amounts carry units; an amount divides by a number, or by an amount of its own unit (a share, exactly: `tax * (foreign / income)`); `value(x, USD)` converts; `tally(...)` is base currency; `empty` is the polymorphic zero.
- Literals: `1y`, `59y6m`, `30d`, `10%`, `3.8%`, `250_000 USD`, `empty`, `#purpose`, kind/entity names.
- `X is A | B`: kind ancestry, purpose subtree, entity coverage, unit kind, and `code is ^invoice-12` (`code` is the
  `^code` the flow's line carries, `empty` if it carries none; a code no line carries is an error with the nearest ones).
- `if C then A else B`; `tally(name[, year])` (a name nobody declares or counts is a compile error); `value`, `min`, `max`,
  `abs`, `date(y, m, d)`, `progressive(schedule, amount)`, `total(in|out, month|year|ever)`.
- v6 additions: `let NAME = A in B` is an expression (the name is `B`'s alone, `A` is figured once for each person an
  aggregate is asked about); `known(E)` is true when `E` can be figured and false when it cannot because a slot it reads is
  unset, or because it reads `business` of an owner who owns none (any other fault stays a fault), and `and`, `or` and `if` do not read what they stop before, so
  `known(self.adoption-final) and self.adoption-final <= date(year, 12, 31)` never reads the unset slot: an unknown value
  is an unwritten optional slot, never a date or a number standing for none. `filers(C)`/`dependents(C)` count the people of
  a return that `C` holds of, and `filers-total(E)`, `filers-least(E)`, `dependents-total(E)` and `people-total(E)` (filers
  and dependents) add or take the least of `E` for each, `self` the person and `tally` the person's own tally. A flow
  written `for X`, X a person of the return, is counted for the return and for X.
- Fields: `.unit`, `.filing`, `.children`, `.age` (Span from `born` to the firing day), `.balance`, `.deductible`,
  `.taxed-by-kind`, `.coverage`; user slots read the thing's value, else the nearest kind default.

## Tallies

- A tally is declared by an item, `tally NAME` (amounts) or `tally NAME number` (plain numbers), in a system or a project
  file, with a doc comment above it like a law's. The declaring system is its home in a report; a declared tally reads as
  empty until a law counts into it; and the declared type is the type, so a count of the other kind is an error at that
  count, whatever the order of the files. A tally nobody declares exists once a law counts it and holds what the counts of
  its home system say. A tally declared twice is an error unless both lines are one system's and agree; a project does
  not declare a tally a system declares or counts. `axiom why TALLY` and the editor's hover say the doc and the line.
- Keyed (owner, year, name). Year from the recognized span (`for 2025`), split across calendar years by day with
  cumulative half-even rounding. A place-subject count also mirrors into the owner's household tally.

## Part of the year and the source of income (v6)

- Slots naming a system (`has works-in system optional`): an employer's or a business's (`works-in us/ny`), a property's
  (`located-in us/pa`). Income is sourced to the system of the first of the asset a flow is `of`, the entity it is tied to,
  the place it left and the place it reached that carries one (or whose owner does); else to the residence. A system a slot
  names is read without a `use`.
- Portions of the year's counts apply to an expression: `home(EXPR)` reads every `tally(...)` in it as the counts on the days
  the law's system is home, `here(EXPR)` as those and the counts sourced to the system on any day, and `sourced(EXPR,
  us/ny)` as the counts on the days it is home that are sourced to another system. A `let` is looked through (it is read again
  in the portion), so a state writes its lines once and reads them in each portion:

      let lines = value(tally(wages), USD) - value(tally(pretax), USD) + value(tally(interest), USD)
      count home(lines) as resident-period-income
      count here(lines) - home(lines) as source-income-of-the-others
      count max(sourced(lines, us/ny), empty) as double-taxed-with-new-york

  Only laws asked on a day or at a year's close read them; a closing law's counts are in no portion, a tally only closings
  count has none, and a portion inside a portion is an error (`Code::Portion`). This is the pattern the other states follow.
- `days-home`, `months-home` (months of 15 days or more at home), `days-in-year`: numbers of the year being figured.

## Params

- `param NAME [UNIT]` then rows `KEY… VALUE`: one optional leading year or date, then names (`single`, `joint`, …);
  the value an amount, number, or schedule `0 USD 10% | 11_600 USD 12% | …`. Same shape for every row; duplicate keys
  are errors. Lookup `p[year, owner.filing]` takes the latest row on or before the day; none is a fault.
- Params are scoped to their system (`limit` recurs in 401k/hsa/ira).
- `progressive(schedule, x)`: each slice between thresholds at its rate, each rounded half-even to the quantum; 0 for
  x ≤ 0.

## Closings (us.ax)

- `cap-salt` → itemized += min(salt, salt-cap[year, filing]).
- `adjusted-gross-income`: short = STG − short-loss-carried[year−1]; long = LTG − long-loss-carried[year−1];
  short-net = max(short + min(long, 0), 0); long-net = max(long + min(short, 0), 0); net-loss = max(−(short+long), 0);
  loss = min(net-loss, capital-loss-limit[year]); carries as in §1212(b); net-long-term-gains = long-net;
  investment-income += short-net + long-net; agi = total-income + short-net + long-net − loss − adjustments.
- `standard-or-itemized`: deductions = max(standard-deduction[year, filing], itemized).
- `net-investment-income-tax`: other-taxes += 3.8% × min(investment-income, max(agi − threshold, 0)).
- `child-tax-credit`: credits += child-credit[year] × children.
- `federal-income-tax`: taxable = max(agi − deductions, 0); ordinary-income = agi − net-long-term-gains;
  taxable-ordinary = min(max(ordinary-income − deductions, 0), taxable); liability = prog(ordinary, taxable-ordinary)
  + prog(capital-gains, taxable) − prog(capital-gains, taxable-ordinary); total = liability + other-taxes − credits;
  owe total − payments to irs by Apr 15 Y+1.
- CA `state-income-tax`: taxable = max(agi − deduction[year, filing], 0); owe liability − ca-withheld to ftb.
- Order: a topological sort of `tally(x)` reads against `count … as x` writes, ties by declaration order.

## Oracle figures (v5's binary)

- **02-household**, `tax 2026` (the README's 11,209.23 / 4,379.11 are stale: they assume a full year of pay): wages
  24,000.00; pretax 1,600.00; payments 2,640.00; salt 1,110.00; interest 147.05; dividends 1.88; short-term-gains
  141.55; distributions 349.37 (529 pro-rata earnings on a 1,500 withdrawal); elective-deferrals 1,600.00;
  529-contributions 900.00; ca-withheld 1,110.00; total-income 22,898.30; investment-income 290.48; itemized
  1,110.00; agi 23,039.85; deductions 16,100.00; taxable-income 6,939.85; income-tax 693.98; federal owed −1,946.02;
  ca-taxable-income 17,333.85; ca-income-tax 235.89; CA owed −874.11; nonqualified-529-penalty 34.94. Limits:
  deferral-limit 1,600 of 24,500; gift-exclusion 900 of 19,000.
- **10-budgeter**, `tax 2025`: pretax 540.00; wages 20,769.21; total-income 20,229.21; payments 2,034.00; agi
  20,229.21; deductions 15,750.00; taxable-income 4,479.21; income-tax 447.92; federal owed −1,586.08.
- 03-violations: deferral-limit 26,000 of 24,500 (over 1,500); early-withdrawal 1,000 due 2027-04-15.
- 05-family: agi 213,985.67; taxable-income 165,100.60; income-tax 26,150.13; total-tax 23,950.13; federal −3,643.87;
  CA owes 477.03. 06-investor: agi 200,506.81; total-tax 37,207.89; federal −3,283.65. 09-shared: income-tax
  2,694.65; federal −1,159.56.

## Known faults in the systems as v5 wrote them, and what v6 did

- `exclude-pretax` required `#wages` and then `#pretax-benefit`, which cannot both hold: v6 reads `when to is
  tax-deferred or purpose is #pretax-benefit`.
- NY/NYC counted `salt` explicitly and `count-property-tax` counts `#state-tax` too, so NY payments were counted
  twice: the state and city systems no longer count `salt`; `us` counts each payment to a `state-tax` authority once
  (crates/laws/tests/features.rs pins it).
- In 02-household the January stub's deferral leg had no purpose and was never counted as pretax: in v6 a leg of a
  line that arrived from outside arrives as its head did, so `takes pre-tax-deferral from wages` makes it a deferral.
  02's figures moved with it (federal −2,026.02, California −890.11), and v5's −1,946.02 and −874.11 above are the
  figures of that fault.
