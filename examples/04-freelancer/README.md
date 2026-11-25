# 04 — A freelance designer

A single-member design studio's books for tax year 2025, carried through the
2026-04-15 return close. Parties and purposes classify each flow, claims
represent invoices and bills, and measurements record business mileage.
`accounts.ax` holds accounts, purposes and parties; `axiom.ax` says the studio is
a sole proprietorship (`use us/business`), which brings Schedule C, the
self-employment tax, the SEP-IRA and the qualified business income deduction, so
the project writes no tax law of its own; `plans.ax` contains the three 2026
estimated-payment contracts; `journal/` retains each source event and statement.

`outputs/` is what `axiom` prints today, held to it by the CLI's golden test.
Every file there starts with the command that made it, run against this folder
(`axiom balance --on 2026-04-16`); `--on` is the day the view stands on, and the
books end on 2026-04-14.

## The 2025 return

`axiom tax 2025 --on 2026-04-16` (`outputs/tax-2025.txt`) prints the return the
laws figure from the journal, claims, purpose tags, measures, and price rows:

| Return line | `axiom tax 2025` |
| --- | ---: |
| Gross receipts | $74,800.00 |
| Business expenses, including fees and annual-cost accruals | $13,471.01 |
| Net profit | $61,328.99 |
| Health premiums | $4,944.00 |
| Interest | $290.12 |
| SEP contributions for 2025, including the January 2026 payment | $8,000.00 |
| Self-employment tax | $8,665.51 |
| Adjustments | $17,276.76 |
| AGI | $44,342.35 |
| QBI deduction | $5,718.47 |
| Taxable income | $22,873.88 |
| Income tax | $2,506.37 |
| Federal payments credited to 2025 | $11,100.00 |
| Balance due | $71.88 |

The QBI deduction is Form 1040's line 13, beside the 15,750.00 standard deduction
on line 12: the tax subtracts both (`axiom why deductions --year 2025`,
`outputs/why-deductions.txt`, lists line 12, and the tally `qbi-deduction` is
line 13). It is the lesser of a fifth of the business's income after the half of the
self-employment tax, the health insurance and the SEP-IRA (8,810.45) and a fifth of
the taxable income before it (5,718.47); the business is far below the threshold,
so its wages and property do not limit it.
Before the return closes, `outputs/tax-2025-before-closing.txt` (run on
2026-02-10) shows what was counted and "not figured yet" where the tax will be.

The taxable expenses are derived from the typed source purposes. Date-range
charges (insurance, Dropbox, and hosting) are allocated across the coverage
period; the Adobe annual plan is tagged for 2026. Business mileage is valued at
the standard mileage rate of its year (70 cents in 2025, 72.5 cents in 2026, from
the IRS's notices, which `us/business` carries). The 15% home-office share and the
60% phone share are facts of the studio (`axiom.ax`); the 50% client-meal
allowance is the Internal Revenue Code's (§274(n)).

The journal preserves all amounts, dates, statement assertions, source parties,
invoice identifiers, and payment legs. Client invoices are claims; settlements
carry the same `^inv-*` code (`axiom why ^inv-2025-o1`,
`outputs/why-code-inv-2025-o1.txt`, lists the claim and the flows that settled
it). Stripe receipts retain gross income and separately tag the processor fee.
Estimated payments retain their tax year even when paid in 2026.

## What the commands show

`axiom check --on 2026-04-16` reads 434 flows through 2026-04-14, with no errors
and six warnings: two overdue invoices (northpeak's 2,600.00 USD, due
2025-12-31, and orbit-labs' 6,000.00 USD, due 2026-04-09) and the four 2025
estimated installments, each short of its share of the 10,054.69 USD
required (90% of 2025's tax: the book begins in 2025, so there is no year before
whose tax could be the smaller safe harbor). The 2,400.00 USD paid by April 15
is 113.67 USD short of 2,513.67; the second, paid June 23, was due Monday June 16
(the 15th was a Sunday) and found 2,400.00 of 5,027.34.

`axiom balance` shows the parts of net worth apart: the places hold 58,422.47 USD
(business checking 15,324.46, personal checking 4,788.54, the tax vault 8,856.11, the SEP
29,586.06, less 132.70 owed on the business card), and the 11,800.00 USD that clients
owe is not a place but three claims (`axiom claims` lists them, `owed to you`
11,800.00 USD). Together they are a net worth of 70,222.47 USD. The car is only used (for
the business miles): nothing says what it cost, so it is no thing the net worth counts.

`axiom available` holds the vault's 8,856.11 USD back for the vault and leaves
19,980.30 USD to spend. `axiom limits 2025` shows the four estimated-payment
limits, the second short by 2,627.34 USD.

`axiom flow --year 2025` shows 75,177.52 USD of income and 55,522.98 USD of
spending in the year; `axiom budget --month 2025-12` shows the software budget
at 63.39 of 130.00 USD.
