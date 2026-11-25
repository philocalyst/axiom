# 11 — Sam’s household and studio ledger

Sam’s 2026 book brings together a salaried job, a design studio, a rented home,
a rental condo with a mortgage, a brokerage, a 401(k), and personal claims. The
source uses parties and purposes, identified assets, contract-backed
flows, typed payroll splits, loan schedules, and investment lots. The sample is
not tax advice.

`outputs/` is what `axiom` prints today, held to it by the CLI's golden test.
Every file there starts with the command that made it, run against this folder
(`axiom parts condo --on 2026-04-16`); `--on` is the day the view stands on, and
the books end on 2026-03-31.

## Project layout

| File | Contents |
|---|---|
| `axiom.ax` | Sam and the studio, residence and tax systems |
| `parties.ax` | Employers, banks, merchants, tenants, lenders and other counterparties |
| `accounts.ax` | Cash, brokerage, retirement and debt places; purposes and budgets |
| `assets.ax` | Condo and laptop histories, including improvements |
| `contracts.ax` | Mortgage, lease, payroll and recurring agreements |
| `budgets.ax` | What Sam means to spend: monthly budgets on food, dining, household and fun |
| `sync.ax` | Where the journal comes from: Chase's exports, the card's, and the price quotes |
| `imports/*.csv` | What the bank sent: April's checking export, which `axiom sync` reads |
| `journal/2026/*.ax` | Opening values, dated flows, statements and one-off events |
| `prices/2026.ax` | Dated currency and investment prices |
| `std-sketch.ax` | Project purposes: what clients pay the studio for, and the 401(k) match |

A store's price includes the sales tax where it sells: `best-buy-store` says `sales-tax 8.625%`, and the tax is derived
from the price, never written. The laptop's one payment of 1,739.13 holds 138.09 of tax and a price of 1,601.04
(`axiom register best-buy`, `outputs/register-best-buy.txt`), and its cost is the whole 1,739.13: sales tax on property bought is part of its basis (IRS
Pub. 551). It is the studio's property (`owner studio`): `us/business` counts what it cost toward the property limit of
the qualified business income deduction, and does not depreciate or expense equipment. The laptop is `of` an asset that
is equipment, not a thing for personal use, so `us` leaves the 138.09 out of Schedule A's `sales-taxes`: it is a cost of
the studio.

What the studio earns and spends reaches Sam's return on Schedule C by `us/business`. Halcyon's 3,800.00 USD is a
receipt (`#design` is below `#business-income`); the studio's costs are what the book ties to it (`share … for studio` in
`contracts.ax`): 348.00 USD of each rent, 27.00 USD of each phone bill and the whole of Figma's 15.00 USD. Through
March that is 1,155.00 USD (`axiom why business-expenses --year 2026`).

The March dividends are the 2026 return's dividends (223.21 USD, `axiom why dividends`). VTI's 198.12 is written
`#qualified-dividend`, box 1b of its 1099-DIV, so `us` taxes it at the rates of long-term gains. VXUS is a
`foreign-fund`: its 25.09 is foreign-source income, and the 2.49 USD the foreign country took at the source is written
`#foreign-tax` to `foreign-revenue`. The tax is under the 300 USD that can be claimed without Form 1116, so the
credit is the 2.49 whole (IRC §904(j)), once the return closes.

The journal records the employer-reported ESPP and RSU wages, the 401(k) deferral
and match, mortgage payments, repairs and improvements, and the foreign-card
exchange cost. `us/securities`, which the book `use`s, recognizes the wash sale: the
January lot sold at a loss on 02-05 is replaced by the standing order's purchase on
02-20, so the 18.86 loss is disallowed (`axiom gains --year 2026`: adjustment W 18.86, taxable
0.00) and joins the basis of the 1.620 units that replaced it, held since 02-04
(`axiom lots brokerage`, `outputs/lots-brokerage.txt`: 506.81, and the other 0.040 units at their own 12.05).

## What the commands show

| Check | `axiom` |
|---|---:|
| Mortgage payment (`outputs/contracts.txt`) | $1,892.92 |
| Mortgage interest, January / February / March (`outputs/flow-monthly.txt`) | $1,529.66 / $1,527.88 / $1,526.09 |
| Mortgage balance after March (`outputs/register-mortgage.txt`) | $311,345.99 |
| Condo depreciation through 2025 / 2026 Q1 (`axiom parts condo`) | $18,372.73 / $2,570.36 |
| Condo basis at 2026-03-31 | $382,536.91 |
| Laptop sales tax | $138.09 |
| Annual gross wages (`axiom why job`) | $110,400.00 |
| Net paycheck / employer match per paycheck (`outputs/register-checking-2026-03.txt`, `outputs/register-retirement-2026-03.txt`) | $3,054.70 / $138.00 |
| Wash-sale loss carried into replacement basis | $18.86 |

The condo's depreciation is 8,118.18 USD in 2024 and 10,254.55 USD in 2025; the improvement of
2026-02-02 is a part of its own, with 6.73 USD taken so far. `axiom agenda` lists what is owed and what falls due
(`outputs/agenda.txt`), and `axiom sync` reads April's checking export against the book: one row held already,
eight proposed as lines, and the memo no party is named in (`outputs/sync.txt`).

With `--on 2026-04-16`, `axiom check` reads 129 flows through 2026-03-31, with 448 planned after, no errors and no
warnings: its one note is the mortgage's opening (312,441.12 USD, what its terms say on 2026-01-01). `axiom claims`
lists the 400.00 USD jo owes (15 days late), the 2,400.00 USD halcyon owes and the 2,350.00 USD Sam owes dana.
`axiom balance` ends at a net worth of 249,272.74 USD, in parts: the places hold -156,396.39 USD (the mortgage, 311,345.99,
is in it), the claims come to 450.00 USD (the 400.00 and 2,400.00 owed to Sam less the 2,350.00 Sam owes), and the two
things Sam owns, which have no price, are counted at what they cost (`axiom parts`): the condo at 403,480.00 USD, its
purchase and the February improvement, before the 20,943.09 USD of depreciation taken (382,536.91 is what is left of the
basis), and the laptop at 1,739.13 USD. `balance` says so: cost is no market value. The 60 VXUS the brokerage holds have
no price, which `balance` says and leaves out; nothing in the books prices them, so the net worth is that much short.

`axiom tax 2025` counts only the condo's depreciation (10,254.55 USD) and figures no tax; `axiom tax 2026` counts the
year so far and says "not figured yet".
