# 06 - An investor

Sam, 34, a software engineer in Seattle (no state income tax), with a taxable
brokerage, employer stock, an employee stock purchase plan and a little crypto.
September 2024 to December 2025; the 2025 tax year is the one to read. Sample data.
Every bank, cash and holding assertion reconciles, and the realized gains of FIFO,
LIFO, HIFO and named lots, transfers, an exchange and a split are listed line by line
(`outputs/gains-2025.txt`). The project shows what an investor's return
needs from the system: netting of gains and losses across terms, the tax on
investment income, basis that is adjusted after the fact, and lots older than the ledger.

```text
axiom.ax          root: me (single, born 1991, lives us), uses std, us and us/401k
accounts.ax       commodities, brokers, kinds for staking and wash sales, the ESPP envelope
tax.ax            staking income and the ESPP discount Northwind reports
prices/stocks.ax  closing prices on every trading day used and every month end
prices/crypto.ax  BTC and ETH, the same way
journal/2024/09   the opening block (an `opening 2024-09-01` statement), then September 2024
journal/2025/*    January-December 2025
outputs/          what `axiom` prints, run with --on 2026-04-16 unless the file says otherwise
```

`accounts.ax` uses named counterparties and flat native accounts, not the old
income/expense/equity place hierarchy. The former staking-income account is now a
staking purpose carried by its issuer party; savings interest and dividends also
have explicit payer parties. Price-table rows use native `DATE UNIT = PRICE` syntax.
Each quoted journal exchange now states its source cash amount as well as the
received quantity, retaining the original `@` quote as evidence. USD amounts are
rounded to cents using the same half-even rule as the independent verifier.

`tax.ax` is 23 lines. Everything else a return needs is `us`: the lines it counts
(wages, interest, dividends, short- and long-term gains), the netting of the year's
gains and losses, the standard deduction, the brackets with the lower rates for
long-term gains, the 3.8% net investment income tax, and the tax owed less what was
withheld. A project adds only what `us` cannot know: staking rewards are wages-like
income at their value on arrival, and the ESPP discount Northwind reports. A wash sale's disallowed loss is
`us/securities`'s: nothing in the project restates it.

## What it models

- **Lots older than the ledger.** The `opening 2024-09-01` block carries what Sam
  held before the first flow, each lot with its cost and its day: 30 VTI since
  2020-05-11 (basis 5,100.00 USD), 12 MSFT since 2021-06-15 (3,000.00) and 300 BND since
  2021-08-11 (25,500.00). No law sees an opening, and no year-end law is run for the
  years before the first flow. The old VTI is long-term when it is sold, with no
  flow dated 2020 to fake it.
- **A monthly habit**: about 1,500 USD of VTI on the 5th, each purchase its own lot
  (`checking 1,499.99 USD -> fidelity 5.5851 VTI`), and reinvested dividends that add a small lot
  every quarter.
- **Specific lots and a policy.** `fidelity[2024-09-05, 2024-10-05] 10 VTI` picks two
  lots by date (both past a year, so long-term); the plain sale of 8 VTI in December
  lets the account's `select hifo` choose (two short-term lots, the smallest gain).
- **Brokers move in kind.** `fidelity all VXUS -> schwab` and `fidelity all BND -> schwab`
  move every parcel of the fund, with its cost and its day, in one line each.
- **A stock split is a line in the journal.** `2025-05-22 FAST split 2 for 1`: every parcel
  doubles in quantity and keeps its cost and its day. Prices before that day stay in the
  old units, so the April statement (`fidelity = 50.9847 FAST`) and the July one
  (`= 101.9694 FAST`) both reconcile.
- **RSUs**: 60 shares vest each quarter, booked as wages at the market price on the day
  (`northwind 9,452.40 USD -> etrade 60 NWND`), and shares are sold to cover the tax: a sale to a
  `federal-tax` place counts as withholding (8,691.54 USD of it in 2025).
- **The employee stock purchase plan is held money.** Each paycheck sends 1,400.00 USD to
  `espp-cash` marked `for espp` on the stub's leg, so the money is tied to the plan: it shows in the balance
  but is held back in `axiom available`. The purchase is `espp-cash 8_400.01 USD -> etrade 69.3814 NWND for me`,
  which unties it: the money becomes shares Sam owns. The plan buys at 85% of the lower of the
  offering-date and purchase-date prices, so the shares are worth 3,325.45 USD more than they cost.
  The purchase keeps the employee price and states the fair-market basis on the arriving shares.
  A dated tax law counts the employer-reported discount once as wages without another cash flow.
- **Crypto**: bitcoin bought twice, swapped for ether inside the exchange (with its 0.6% in the
  rate), 6 ETH moved to a wallet with a network fee paid in ETH, monthly staking rewards taxed at
  their value on arrival (`tax.ax`), a long-term BTC sale and a short-term ETH sale.
- **A wash sale.** UNH is sold at a loss on 2025-05-27 and ten shares are bought back on
  2025-06-10. `us/securities` (`carry -gain to amount.unit within 30d`) disallows the loss to the extent of the
  replacement: each of the ten shares takes the loss of one of the 14.9072 sold, 2,949.54 x 10 / 14.9072 =
  1,978.60 USD, which is added to the new lot's basis (3,022.10 becomes 5,000.70) while the 133 days the January lot
  was held are added to its holding period (held since 2025-01-28). The sale's row keeps its proceeds and basis and
  gets an adjustment, code W, of 1,978.60 USD: the laws that watch gains see -970.94 USD. The carried basis is kept in
  the laws' run, not written into the book, and no basis flow or law of the project states it.
- **Tax-loss harvesting**: VNQ is sold at a loss on 2025-12-16 and SCHH bought the same day.
- **Netting across terms.** A 200 BND lot bought in 2021 is sold at a loss on 2025-08-19:
  long-term, and larger than the year's other long-term results, so it also reduces the short-term
  gains. `us` nets short against long before it taxes anything.

## What the commands show

`outputs/` is what `axiom` prints today, held to it by the CLI's golden test: every file starts
with the command that made it, run against this folder. `axiom tax 2025` (`outputs/tax-2025.txt`)
and the commands around it print the figures below, and `axiom why NAME` (`outputs/why-*.txt`) lists
the counts behind each tally, with the line each was written on.

| line | `axiom` |
|---|---|
| wages: salary 168,000.00 + RSU vests 39,507.00 + ESPP discount 3,325.45 | 210,832.45 |
| pre-tax: 401(k) deferrals | 23,499.96 |
| interest | 5,866.24 |
| dividends (cash, and reinvested at the day's price) | 1,200.31 |
| of which qualified: the four quarterly VTI dividends and their cents of cash (`#qualified-dividend`) | 296.45 |
| staking rewards, at their value on arrival | 263.40 |
| total income (wages less pre-tax, plus the three above) | 194,662.44 |
| short-term: realized 4,450.44 + the wash sale's adjustment 1,978.60 | 6,429.04 |
| long-term: realized | -584.67 |
| AGI | 200,506.81 |
| deductions: the 15,750.00 standard | 15,750.00 |
| taxable income | 184,756.81 |
| income tax: 184,460.36 of ordinary income on the single brackets (37,117.49) and the 296.45 of qualified dividends on top of it at 15% (44.47) | 37,161.96 |
| net investment income | 12,910.92 |
| net investment income tax (`other-taxes`): 3.8% of the lesser of the net investment income and AGI over 200,000 (506.81) | 19.26 |
| additional Medicare tax (`other-taxes`): 0.9% of the 10,832.45 of pay over 200,000 | 97.49 |
| total tax: 37,161.96 + 19.26 + 97.49 | 37,278.71 |
| payments: withheld 31,800.00 from pay + 8,691.54 from shares sold to cover | 40,491.54 |
| **federal, owed (negative = refund)** | -3,212.83 |
| 401(k) deferral limit: 23,499.96 of 23,500.00 | room 0.04 |
| net worth on 2026-04-16 | 469,860.96 |

The federal return closes on 2026-04-15 with a **refund of 3,212.83 USD**: the tax is 37,278.71 USD and
40,491.54 USD was withheld. Run with `--on 2026-01-06` (`outputs/tax-2025-before-closing.txt`) the return has
not closed: `axiom tax` shows only what was counted and "not figured yet" stands where the tax will be. The
return of 2024 is not printed: the ledger starts in September 2024, and a partial year's refund would mean
nothing.

The year's long-term loss (584.67 USD) is smaller than its short-term gain, so netting lowers the short-term
figure and nothing more: no loss deduction, and no loss to carry into 2026. The wash sale carries
1,978.60 USD into the replacement lot's basis and out of the year's short-term gains: were the whole loss
taken, AGI would be 1,978.60 USD lower and the refund larger, by the tax on it and by the 3.8% tax it no
longer owes.

`axiom check`: no errors and no warnings, two notes that `us` has no 2025 row for the capital loss limit and
the investment threshold. The summary reads 409 flows through 2025-12-31. `axiom check` counts the flows the
contracts and legs are lowered to, so it counts more than the lines of the journal.

`axiom balance`: checking 84,554.08, savings 83,100.79, ESPP cash 8,400.00, the 401(k) 117,733.28, brokerage
cash 3,228.01 and 638.84, plus the holdings in their own commodities, each with its worth at the last price on
file. Net worth is **469,860.96 USD**. There are no liabilities.

`axiom limits 2025`: the 401(k) deferral limit, 23,499.96 of 23,500.00 USD, room 0.04 USD, 100% used.

`axiom available`: 167,654.87 USD to spend, the checking and savings. The 8,400.00 USD of ESPP cash is money in hand
and held back for `espp` (the six paychecks since the June purchase, 6 × 1,400.00 USD): 84,554.08 + 83,100.79 = 167,654.87.
Every other holding is listed in the second table with the time it takes to reach.

`axiom gains --year 2025`: 18 short-term rows (proceeds 62,075.84, basis 57,625.40, gain 4,450.44) and 5 long-term
rows (23,869.54, 24,454.21, -584.67). The UNH row keeps its gain of -2,949.54 and shows the adjustment, `W 1,978.60`,
and the gain taxed, -970.94; the column of adjustments appears because it has one row, and the totals are of what is
taxed: 6,429.04 short-term (4,450.44 + 1,978.60) and -584.67 long-term. `axiom why short-term-gains --year 2025`
(`outputs/why-short-term-gains.txt`) lists the counts that make the short-term total, each with the sale it came from.

`axiom lots fidelity`: the 30 VTI of 2020 with the basis the opening states, one VTI lot per month, the FAST parcel
(41.9694 shares left, with its 2024-12-10 date), the VXUS lots bought at Fidelity after the older ones moved to
Schwab, and the wash-sale lot of UNH: 10 shares with the 1,978.60 carried loss, basis 5,000.70 USD (500.07 a unit),
bought 2025-06-10 and held since 2025-01-28, the one lot that shows a `held since` day. `axiom lots PLACE [--on DAY]`
lists a place's open lots by commodity, with their value and unrealized gain where a price is known: also
`outputs/lots-etrade.txt` (the employer stock), `outputs/lots-schwab.txt` and `outputs/lots-wallet.txt` (the ether).

## Findings this project now demonstrates as fixed

F01 (arriving lots can state fair-market basis, and wash-sale losses carry into replacement-lot basis; openings carry their cost), F02 (the split is a journal line: parcels double, cost and day kept, prices before
it stay in the old units), F04 (gains and losses net across terms; the net investment income tax is counted from the
same lines), F17 (three lots older
than the ledger, in an opening block, with no laws run for the years before the first flow), F19 (`us` has slots
for deductions, credits, payments and a total: a refund is booked, negative), F25 (`all VXUS`, and an opening that
states cost and day).

## Still open

- **A market fall is not shown.** The 401(k) here has only contributions and interest; the market
  revaluation case (`via market` in an account that penalizes withdrawals) is shown in `05-family`.
