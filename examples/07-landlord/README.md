# 07 - A landlord

Jamie is a nurse practitioner with one rental house. She bought it on 2024-12-18 for
$376,850 including closing costs, borrowed $279,000 at 6.75%, and sold it on 2025-12-29
for $431,500. The source uses identified assets, parties, purposes, contracts, and dated
journal statements. The loan contract originates the
$279,000 draw; its name is the canonical subject of debt assertions and payoff.

## Source files

- `axiom.ax` imports `std`, `us`, and `us/rental`.
- `accounts.ax` declares the three cash accounts, loan/bill/deposit claims, native
  expense purposes, and counterparties. It has no income, expense, or equity chart.
- `assets.ax` declares the house as a `rental-home`. It records $75,370 of nondepreciable
  land and a 2025-01-15 in-service date. The depreciable building basis is $301,480. The
  house `holds HOME`, the commodity its price observations (`prices/home.ax`) are of, so a
  balance counts it at that price. `us/rental` treats the September roof as a separate improvement part.
- `contracts.ax` carries the wage, lease, and home-loan terms. Lease B ends for
  Jamie on the 2025-12-29 sale date; the buyer takes the remaining lease term.
  Journal contract occurrences retain dates and amounts that differed from the
  standing terms.
- There is no `tax.ax`: `us/rental` does the return. It counts the rent, the costs and the
  depreciation, figures Schedule E and the limit on passive losses of Form 8582, and says
  which part of the gain on the sale is unrecaptured section 1250 gain. The book states the
  purposes `accounts.ax` declares (advertising, management, utilities, late fees, a forfeited
  deposit) and no law of the return.
- `journal/` contains the original bank balances, counterparties, purpose-tagged
  flows, loan statements, and sale allocations. The $26,968.75 selling cost is
  a `Less` line item on the gross $431,500 sale, so it remains associated with
  the sale for amount-realized and gain calculations. The journal no longer
  repeats depreciation as a manually typed flow; the independent verifier
  derives it from the asset parts.
- `prices/home.ax` retains the quarter-end home value observations in native price form.
- `outputs/` is what `axiom` prints today, held to it by the CLI's golden test. Every file there
  starts with the command that made it, run against this folder (`axiom parts house`); `--on` is
  the day the view stands on, and the books end on 2025-12-31.

## The 2025 results

`axiom tax 2025 --on 2026-04-16` (`outputs/tax-2025.txt`), `axiom parts house`
(`outputs/parts-house.txt`) and the views around them print the figures below. The
loan is declared by its terms, and the laws derive the amortization, the cumulative
depreciation and the sale from them and from the flows.

| 2025 result | `axiom` |
|---|---:|
| Mortgage payment (`outputs/contracts.txt`) | $1,809.59 |
| Mortgage interest, scheduled payments (the counts to `lender` in `outputs/why-rental-expenses.txt`) | $17,187.54 |
| Interest accrued through payoff | $1,450.48 |
| Principal paid off on 2025-12-29 (`outputs/register-home-loan.txt`) | $276,282.05 |
| Building depreciation, 11 months | $10,049.33 |
| Roof depreciation, 3 months | $129.09 |
| Total depreciation | $10,178.42 |
| Loan costs recognized | $3,004.14 |
| Rental income: rent, late fee, retained deposit | $24,725.00 |
| Rental expenses (31,886.76 counted as expenses, and the depreciation) | $42,065.18 |
| Schedule E net, all allowed (`rental-net`) | -$17,340.18 |
| Adjusted basis at sale | $380,871.58 |
| Amount realized after seller costs | $404,531.25 |
| Gain | $23,659.67 |
| Unrecaptured section 1250 gain / the rest of the long-term gain | $10,178.42 / $13,481.25 |
| Wages / total income | $96,000.00 / $96,000.00 |
| AGI / taxable income | $102,319.49 / $86,569.49 |
| Federal tax / withholding | $13,015.60 / $14,580.00 |
| Amount owed (negative is refund) | -$1,564.40 |
| Checking after sale and settlement | $173,866.60 |

The depreciation convention is global cumulative boundary rounding: each period's
recovery is the rounded cumulative amount through its end less the rounded cumulative
amount through the prior boundary. It yields $10,049.33 for the building and $129.09
for the roof (`axiom parts house`, which also lists the parts' cost, what the laws took
of each, and the sale). This is six cents below the old independently rounded monthly
slices; the basis, gain, and recapture figures above use the cumulative convention.

The sale of the house is the owner's last rental, so the loss is not limited. Form 8582 would
have allowed only part of it: the modified adjusted gross income is the $96,000.00 of wages and
the $23,659.67 gain, $119,659.67, which leaves a special allowance of 50% of
($150,000 - $119,659.67), $15,170.16 (half to even), and $2,170.02 of the loss would have been suspended.
But the sale of the whole of a passive activity frees all of its loss, the suspended and the
year's (IRC §469(g)(1)(A)), so `rental-net` is the whole $17,340.18 (`outputs/why-rental-net.txt`),
and `agi` adds it to the $96,000.00 and the $23,659.67 gain: $102,319.49. The README of an earlier
version said the same figure for another reason: it assumed the full $25,000 allowance and no
phase-out.

The gain is taxed as the Schedule D Tax Worksheet says. The house was held 1 year and 11 days, so
the whole $23,659.67 is a long-term gain, and the $10,178.42 of it that the depreciation explains
is unrecaptured section 1250 gain (`unrecaptured-rate-gain`): taxed at the ordinary rate, but at
most 25% (IRC §1(h)(1)(E), (6)). Taxable income is $86,569.49 and the ordinary income below the
gain is $62,909.82; the unrecaptured gain sits on it up to $73,088.24, all in the 22% bracket, so
the bracket taxes it and not the 25% (lines 36 to 39 of the worksheet leave nothing at 25%). The
tax on $73,088.24 is $1,192.50 + $4,386.00 + 22% of $24,613.24 ($5,414.91) = $10,993.41, and the
other $13,481.25 of the gain is at 15% ($2,022.19): $13,015.60. The old project law counted the
depreciation as ordinary, short-term income, which is the same tax while the ordinary rate is
under 25% and more above it (at the 35% bracket, 35% of $13,939.39 is $4,878.79 and 25% of it is
$3,484.85). Moving the depreciation from ordinary income to the 25% rate is a fix of that law:
the depreciation of a building recovered straight-line is not ordinary income (IRC §1250(a)),
only taxed at 25% at most. In this return the two taxes are the same $13,015.60, and the
`short-term-gains` the old law counted are gone.

Not figured: the qualified business income deduction, which a rental that is a business may
have (IRC §199A), and state tax. A home that was a rental before it was a residence, or the
other way, is not figured either (IRC §121(d)(6)).

## What the commands show

`axiom check` reads 181 flows through 2025-12-31 without errors or warnings, with 96
planned after: the notes are two figures `us` has no 2025 row for. The roof invoice
(`^inv-roof`) is a claim from its day, 2025-09-15, until its payment on 2025-10-10
(`outputs/claims-2025-09-20.txt`), and contributes once to the improvement basis. The
leases' deposits are claims the tenants hold on Jamie (`outputs/claims-2025-06-01.txt`,
`outputs/why-tenant-a.txt`), and `axiom agenda` says by which line each occurrence of a
contract was kept or waived (`outputs/agenda-2025-10.txt`). `axiom balance` ends at a
net worth of $173,866.60, with the loan paid off and the house sold. Before the sale, a
balance (`outputs/balance-2025-08-31.txt`) counts the house too: the places hold -$222,954.34
(the cash, less the loan), Jamie owes tenant A the $2,400.00 deposit she holds (a claim),
and the house is counted at its price on that day, $405,000.00 (`HOME`, the commodity it
`holds`, was priced on 2025-06-30), for a net worth of $179,645.66.
