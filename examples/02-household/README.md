# A household

One person's finances for the first quarter of 2026: wages and a 401(k), rent,
a card, a brokerage account, a 529 plan, and a restricted scholarship. The sample
person is a 37-year-old designer who rents in San Francisco.

`outputs/` is what `axiom` prints today, held to it by the CLI's golden test.
Every file there starts with the command that made it, run against this folder
(`axiom balance --on 2026-03-31`); `--on` is the day the view stands on.

| File | Contents |
|---|---|
| `axiom.ax` | Base currency, systems, and the owner with a San Francisco residence. |
| `accounts.ax` | Commodities, accounts, purposes, parties, budget, and check-code rule. |
| `contracts.ax` | Rent, insurance, variable utilities, payroll, tuition, trip, and bonus terms. |
| `journal/2025/12.ax` | Opening positions and basis at 2025-12-31. |
| `journal/2026/01.ax`–`03.ax` | Transactions and statements for the quarter. |
| `prices/2026.ax` | Dated VTI prices in USD. |

## What the source demonstrates

- **Purpose inference:** transactions with grocers, a utility, and transit use
  party purposes. Explicit `#dining`, `#tuition`, and `#transfer` labels resolve
  cases where inference does not know the purpose.
- **Contracts:** rent, the annual renter policy, variable utility bills,
  paychecks, tuition, a trip, and the bonus have reusable terms in one file
  (`axiom contracts`, `outputs/contracts.txt`). The paycheck's remaining amount
  goes to checking after its deferral and withholding legs. The contract starts
  with February's paycheck; January's is written out by hand.
- **Account history:** VTI purchases establish lots; the March sale consumes the
  oldest shares first (`outputs/gains-2026.txt`), leaving the lot of 2026-02-18
  (`outputs/lots-brokerage.txt`). The account's prices provide a quarter-end value.
- **Claims and pending payments:** `^check-1041` marks a check that reduces
  availability before it leaves the bank balance, then settles on February 12
  (`axiom why ^check-1041`, `outputs/why-check-1041.txt`).
- **Tax-favored accounts:** the 401(k) takes pre-tax deferrals from wages. The
  529 withdrawal paid directly to the school is qualified; the March withdrawal
  to checking is not.
- **Restricted money:** the scholarship is tied to education after it reaches
  checking and is spent on tuition.
- **Assertions and a pad:** statements reconcile the bank balances; the March
  wallet statement explicitly accepts a 14.50 USD difference.

## What the commands show

`axiom check --on 2026-03-31` reads 76 flows through 2026-03-31, with 212 planned
after, no errors and one warning: February's food budget, 681.00 USD against 650.00.
It also notes the 529 withdrawal's penalty and the cash statement's accepted
14.50 USD gap.

At 2026-03-31 (`outputs/balance.txt`), the positions are 10,332.70 USD in checking,
16,647.05 USD in savings, 43,700.00 USD in the 401(k), 6,700.00 USD in the 529,
63.00 USD in cash, two VTI shares plus 1.88 USD in the brokerage, and 452.00 USD
owed on the card. At the dated price of 302.55 USD per share, net worth is
77,597.73 USD.

The quarter (`outputs/flow-monthly.txt`) includes 24,000.00 USD of wages, 147.05 USD of
interest, and 1.88 USD of dividends. The March VTI sale realizes 141.55 USD of
short-term gain. The nonqualified 529 withdrawal has 349.37 USD of earnings and a
34.94 USD additional-tax target. The annual renter policy recognizes 147.95 USD
through March, rather than the full 600 USD paid.

The 2026 return counts the quarter's flows only, because the book ends on
2026-03-31. Before it closes (`outputs/tax-2026-before-closing.txt`) the laws
have counted wages, the pre-tax deferrals, interest, the gains, and the
withholding, and "not figured yet" stands where the tax will be. On 2027-04-16,
after it closes (`outputs/tax-2026.txt`), the owed section reads:

| Return | Tax | Withheld | Result |
|---|---:|---:|---:|
| Federal | 613.98 USD, less the 613.98 USD education credit | 2,640.00 USD | refund of 2,640.00 USD |
| California | 211.00 USD (the Tax Table), less the 158.00 USD personal exemption credit | 1,110.00 USD | refund of 1,057.00 USD |
| 529 penalty | 34.94 USD | | owed |

The education credit is the lifetime learning credit (IRC §25A(c); Form 8863): the 3,600.00 USD paid to State U from
checking, and the 1,200.00 USD the 529 paid, make 4,800.00 USD of tuition, of which the 529's 1,200.00 USD is tax-free
assistance (`us/529` counts it, and it comes off, IRC §25A(g)(2)), leaving 3,600.00 USD: 20% of it is 720.00 USD, and
the tax of 613.98 USD can take no more. The adjusted gross income of 22,239.85 USD is under the 90,000 USD where the
credit begins to fall. The tax is nothing, and the 2,640.00 USD withheld is the refund (before the credit it was 2,026.02 USD).

The pre-tax deferral counts 2,400.00 USD, all three stubs' 800.00 USD to the
401(k). January's stub is written by hand and its leg says no `#pre-tax-deferral`,
but a leg is part of the pay its stub brought in, and the 401(k) takes a
deferral from wages, so the leg arrives as one, as the contract's own legs do.
The deferral lowers wages for both returns by 800.00 USD: federal taxable
income is 6,139.85 USD, all in the 10% bracket, so 80.00 USD less tax; California
taxable income is 16,340.00 USD (AGI, in whole dollars, less the 2026 standard deduction of 5,900 USD),
in the 2% bracket above 11,456 USD, so 16.00 USD less tax, and the personal exemption
credit (R&TC §17054) takes 158.00 USD off what remains. The earlier hand-checked targets for a whole year of the original example
(11,209.23 USD of federal tax and 4,379.11 USD of California tax, against 11,440
and 4,849 USD paid) are not what this quarter's book can show.

`axiom forecast` has fewer than three months of history to resample, so it shows
only what the contracts plan: 28,958.75 USD in hand at the end of April, 50,581.75
USD a year on. `axiom agenda` lists what falls due in the next thirty days.

Run `axiom check examples/02-household`, then inspect the balance, tax, lot, and
forecast views. Re-run them after changing a journal amount or a contract term.
The source no longer uses a chart of income and expense accounts: parties
identify who the flow is with, purposes identify what it is for, and contracts
describe recurring commitments.
