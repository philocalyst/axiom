# 11 — Sam’s household and studio ledger

Sam’s 2026 book brings together a salaried job, a design studio, a rented home,
a rental condo with a mortgage, a brokerage, a 401(k), and personal claims. The
native v5 source uses parties and purposes, identified assets, contract-backed
flows, typed payroll splits, loan schedules, and investment lots. The sample is
not tax advice.

## Project layout

| File | Contents |
|---|---|
| `axiom.ax` | Sam and the studio, residence and tax systems |
| `parties.ax` | Employers, banks, merchants, tenants, lenders and other counterparties |
| `accounts.ax` | Cash, brokerage, retirement and debt places; purposes and budgets |
| `assets.ax` | Condo and laptop histories, including improvements |
| `contracts.ax` | Mortgage, lease, payroll and recurring agreements |
| `journal/2026/*.ax` | Opening values, dated flows, statements and one-off events |
| `prices/2026.ax` | Dated currency and investment prices |
| `std-sketch.ax` | Project purposes, classifications and tax laws |

The journal records the employer-reported ESPP and RSU wages, the 401(k) deferral
and match, mortgage payments, repairs and improvements, and the foreign-card
exchange cost. `us/securities` recognizes the wash-sale replacement lot and carries
its disallowed loss into basis. A separate dated law records the reported tax
add-back; it does not imply that wash-sale tax adjustments are automatic.

## Independent verification

Run `python3 ../verify/verify11.py` from this directory. It independently checks
mortgage amortization, rental depreciation and basis, embedded sales tax, the Paris
exchange cost, payroll and the wash-sale amount. Its current results include:

| Check | Independently calculated |
|---|---:|
| Mortgage payment | $1,892.92 |
| Mortgage interest, January / February / March | $1,529.66 / $1,527.88 / $1,526.09 |
| Mortgage balance after March | $311,345.99 |
| Condo depreciation through 2025 / 2026 Q1 | $18,372.73 / $2,570.36 |
| Condo basis at 2026-03-31 | $382,536.91 |
| Laptop sales tax / Paris exchange cost | $138.09 / $0.39 |
| Annual gross wages / employee deferral | $110,400.00 / $6,624.00 |
| Net paycheck / employer match per paycheck | $3,054.70 / $138.00 |
| Wash-sale loss carried into replacement basis | $18.86 |

## Native v5 verification

With `--today 2026-04-16`, `axiom check` completes without errors: 75 flows,
52 places, 16 laws, and two unpriced holdings. It reports one missed lease
occurrence, three overdue claims, and a mortgage-opening note. The native book
runs loan, cash, balance, lot, claim, and check behavior. The two unpriced holdings
limit the meaning of the displayed net worth ($-147,208.40); it is not a complete
market valuation of the condo and other unpriced assets.

The native `tax 2025` command reports that no tax was counted or owed because no
tax system applies to the entities for that period. The independent verifier checks
source arithmetic and is not a native tax result. Files under `outputs/` are
historical captures and have not been regenerated from this native v5 run.
