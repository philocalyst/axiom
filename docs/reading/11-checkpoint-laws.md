# Reading notes 11: the checkpoint's law language and systems (`crates/kernel/systems/*.ax`)

Files: std.ax 289, planning.ax 28, us.ax 452, us/401k 92, us/529 68, us/ca 86, us/ca/san-francisco 43, us/hsa 75, us/ira 122, us/ny 75, us/ny/nyc 64, us/rental 50, us/securities 21.

## The vocabulary (std.ax)

- **Kinds form a tree with built-in roots**: asset, debt, thing, commodity, measure, entity, and four purpose roots (income, spending, capital, transfer). Kinds carry properties and **laws inside the kind**:
  - `kind bank : deposit` with `law overdraft always warn self.balance >= empty "bank balance below zero"`;
  - `kind loan : debt` with `has rate percent optional`, `has maturity date optional`, and `law payoff by self.maturity require self.balance == empty`;
  - `kind receivable : asset  claim`, `kind payable : debt  claim`.
- Commodities: `kind stock : security  liquidity 1d  pays dividend`, `fund 2d`, `bond 2d pays interest-income`, `crypto 1d`, `real-estate 90d`. Measures: `commodity HR : measure`, also MI, KWH, SQFT. About 25 ISO currencies with `precision` (JPY 0, BHD 3).
- **Purposes tree**: food > groceries, dining; home > rent, phone, household; insurance > premium; `repair : spending  of asset`; `improvement : capital  of asset`; wages, dividend, interest-income : income; tax-paid > federal-tax, state-tax; `principal : transfer`.
- **Parties carry default purposes**: `kind grocer : merchant  purpose groceries`; `kind employer : org  pays wages`; `kind insurer  purpose insurance  pays claim-payout`. A flow to a grocer is groceries unless written otherwise (this is the inference).
- **Taxpayer** (`has filing one of single | joint`, `has children number`), **person** (`has born date optional`), **household** (`filing joint`).
- **Restricted money** (the notebook's grants):
  - `kind envelope : entity  restricted`;
  - `kind grant : entity  restricted`, `has grant-purpose purpose optional`, `has until date optional`;
  - `law purpose on spend require purpose is self.grant-purpose "grant money spent outside its purpose"`;
  - `law deadline by self.until require remaining == empty "grant money left unspent at the deadline"`.
- **Import formats declared in the language**:
  - `format ofx  records STMTTRN  date DTPOSTED "YYYYMMDD"  amount TRNAMT  memo NAME, MEMO  code CHECKNUM`;
  - `format camt053 records Ntry  date BookgDt/Dt  amount Amt, sign CdtDbtInd CRDT  pending Sts PDNG  memo …  code …/CdtrRefInf/Ref  via …/UltmtCdtr/Nm`.
- planning.ax: `forecast-goal`, `forecast-plan-line`, `forecast-fi-goal` (see the web notes).

## Law syntax (as used)

```
law NAME
  on in | out | gain | spend | post | flow        # trigger on a motion
  each month | each year [closing 04-15]          # timed, with a fiscal close day
  always                                          # invariant
  by EXPR                                         # deadline (e.g. self.maturity)
  when COND                                       # guard (conjunction); `when not …`
  let NAME = EXPR
  count EXPR as TALLY                             # add to a named tally line (per owner, year)
  require COND [else owe EXPR to PARTY by DATE as PURPOSE] "message"   # obligation with reparation
  warn COND "message"                             # warning-only check
  owe EXPR to PARTY [by DATE] as PURPOSE           # create an obligation
```

- Expression vocabulary:
  - `purpose is #wages | #pretax-benefit`, `to is tax-deferred`, `from is asset and not from is tax-deferred`;
  - `held <= 1y`, `gain > empty`, `amount.unit is currency`;
  - `value(gain, USD)`, `tally(salt)`, `tally(short-loss-carried, year - 1)`;
  - `owner.filing`, `owner.age >= 59y6m`, `owner.children`, `self.balance`, `self.deductible`, `from.taxed-by-kind`;
  - `if … then … else …`, `min`, `max`, `progressive(param[year, owner.filing], amount)`, `date(year + 1, 4, 15)`, `total(out, year)`;
  - `3.8% * …`, `empty` (the polymorphic zero).
- **Params**: `param NAME` followed by rows of `YEAR [keys…] VALUE`, or bracket schedules `0 USD 10% | 11_600 USD 12% | …`. Dated by year, with later-wins restatement and the latest earlier row applying ("until a row for a year is written, the latest earlier row applies").
- **Systems**: `system us/ca` with `use us` and `use std`. **Residence**: an entity that `lives us/ca` is governed by `us/ca`, `us` and the city chain (lex superior). Kinds can subtype system kinds (`kind 401k : tax-deferred`).
- **Doc comments (`///`) cite sources and end with "To fix: …" guidance.** These become the diagnostic's fix text. Params cite the instrument (Rev. Proc. 2025-32, Notice 2025-67, SECURE 2.0 §109, Public Law 119-21) and carry `// verify:` markers. Simplifications are stated explicitly ("Simplified on purpose …", "SAMPLE DATA").

## The US federal model (us.ax)

- **Tallies as the shared vocabulary of the return**:
  - wages, pretax, interest, dividends, short-term-gains, long-term-gains, distributions, short-loss-carried, long-loss-carried;
  - total-income (1040 line 9), adjustments*, agi, itemized*, deductions*, taxable-income, income-tax, other-taxes*, credits*, total-tax, payments;
  - also salt, investment-income, net-long-term-gains, elective-deferrals;
  - (* = slot: projects count into these).
- `kind tax-deferred : asset  deferred  owner taxpayer`, with `taxed-by-kind` and `deductible` flags. `law deduct-contributions` (IRC §219, §223(a), §404(h)).
- Counting laws: count-wages (§61(a)(1)), exclude-pretax (§125, §402(e)(3)), count-interest (§61(a)(4)), count-dividends (§61(a)(7)), count-short-term-gains (§1222; personal-use losses excluded §165(c)), count-long-term-gains (§1(h); **§121 home exclusion via `home-exclusion[year, owner.filing]` when `held >= 2y`**), count-currency-gains (**§988(e) $200 personal exclusion**), count-distributions (§402(a), §408(d), §529(c)(3), §223(f)), count-payments (`for` year).
- Itemizing: gifts (§170), property and state tax as salt, `cap-salt` (§164(b)(6)) at year close.
- The return, at `each year closing 04-15`:
  - **adjusted-gross-income**: term netting, the $3,000 limit (§1211(b)), carryover by term (§1212(b));
  - standard-or-itemized (§63);
  - child-tax-credit (§24, no phase-out);
  - **NIIT** 3.8% (§1411);
  - **federal-income-tax**: ordinary brackets plus gains stacked on capital-gains brackets via three `progressive` calls, then `owe total − payments to irs by date(year+1, 4, 15)`.
- Params: ordinary and capital-gains brackets 2024–2026 single and joint; standard deduction (including the P.L. 119-21 increase: 15,750 and 31,500 for 2025); salt-cap (40,000 from 2025); child-credit 2,200; home-exclusion; capital-loss-limit; investment-threshold.
- **401(k)** (us/401k): `basis zero`, `liquidity 5d`, `takes pre-tax-deferral from wages`.
  - **deferral-limit** (§402(g); catch-up §414(v); **super catch-up 60–63** SECURE 2.0 §109) is a `require … <= limit[year] + extra`.
  - **early-withdrawal** (§72(t)): `require owner.age >= 59y6m else owe 10% * gain to irs …` (a reparation obligation).
  - **RMD** (§401(a)(9), age 73, the 75 cohort noted; §4974 25%) is a `warn`.
  - Params: limit 23,000, 23,500, 24,500; catch-up 7,500, 7,500, 8,000; super 11,250.
- **CA**: `state-income-tax` from federal agi minus the CA standard deduction on brackets (R&TC §17041, §17073.5); `credit-ca-payments`; omissions stated (MHST 1%, SDI, part-year).
- **SF**: the real property transfer tax (Article 12-C), with tiered rates on the whole price, `on gain when from is property | home`.
- Not yet read line by line: 529, hsa, ira, ny, nyc, rental, securities. They follow the same pattern (to be checked against v5's systems, which are larger).

## Assessment for v6

- **This is the best part of the checkpoint for "financial laws for all of the US"**: literate laws citing statute, tallies as form lines, params as dated tables citing Rev. Procs, reparation (`require … else owe …`), restricted entities, residence-based jurisdiction chains.
- Weaknesses:
  - Laws are imperative-ish counters over a trigger stream (they need an ordering, "the order laws run in follows what they read").
  - Tallies are strings in one global namespace.
  - No typed form lines (1040 line 9 is a comment).
  - No phase-outs; brackets are duplicated per filing status instead of being a function of status.
- v6: **tallies become typed form-line measures** (`1040.l9 : USD⟨owner, year⟩`) defined as **queries over the event stream** (sums of flows with purpose predicates). That removes the trigger and order machinery, because a tally is a linear view (DBSP). The year-close laws become **stratified definitions over tallies**, and phase-outs become piecewise-linear functions (the same `Schedule` primitive).
