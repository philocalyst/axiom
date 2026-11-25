# 05 — A family ledger

Alex and Jordan file jointly with one child. They share a home, mortgage, car,
checking and savings accounts, while keeping separate 401(k) limits. Riley has a
529 plan. The 2025 journal keeps the original household transactions, payroll
figures, quarterly investment values, and month-end account assertions.

`outputs/` is what `axiom` prints today, held to it by the CLI's golden test.
Every file there starts with the command that made it, run against this folder
(`axiom tax 2025 --on 2026-04-16`); `--on` is the day the view stands on, and the
books end on 2025-12-31. `available` and the tax return before it closes are run
on 2026-01-05.

## Project layout

```text
axiom.ax          family and household members, filing status, state
accounts.ax       native accounts, assets, counterparties and purposes
contracts.ax      post-2025 mortgage, auto, tax, insurance, tuition and payroll terms
prices/home.ax    dated house and vehicle values
journal/2024/12   opening balances and tax bases at 2024-12-31
journal/2025/*    dated native flows and month-end statements
```

A journal movement is a dated flow such as `checking -> lender 2_019.18 USD
#interest of house`; the source and destination, amount, purpose, and optional
code are explicit. Opening values are `opening` statements, and market changes are
dated account statements `via market`.

A payroll stub is represented by a gross employer-to-checking wage flow, then
separate checking-to-destination flows for deferrals, benefits, withholding, and
payroll taxes. Mortgage principal, interest, and escrow are separate flows. The
2025 transaction history remains in the journal; `contracts.ax` contains the
future agreements (`axiom contracts`, `outputs/contracts.txt`), beginning from
independently stated 2025-12-31 balances, and `axiom agenda` lists what falls due
in the month after a day (`outputs/agenda.txt`).

## The 2025 return

`axiom tax 2025 --on 2026-04-16` (`outputs/tax-2025.txt`) prints what the laws
figure from the flows and statements:

| 2025 fact | `axiom tax 2025` |
|---|---:|
| Gross wages | 247,440.07 USD |
| Pre-tax pay: 401(k) deferrals 20,846.36 and benefits 16,100.00, each counted once | 36,946.36 USD |
| Interest income | 2,479.02 USD |
| Taxable 529 earnings plus HSA reimbursement | 1,012.94 USD |
| Total income / AGI | 213,985.67 USD |
| State and local taxes, after the 40,000 USD limit | 20,907.75 USD |
| Itemized deductions | 48,885.07 USD |
| Taxable income | 165,100.60 USD |
| Federal income tax before child credit | 26,150.13 USD |
| Federal tax after 2,200.00 USD child credit | 23,950.13 USD |
| Federal withholding | 27,594.00 USD |
| Federal refund (negative means refund) | -3,643.87 USD |
| California withholding, excluding 2024 balance payment | 11,239.60 USD |
| California itemized deductions (medical over 7.5% of AGI, property tax, home interest, gifts; the HSA deduction is added back to income, 7,000.00 USD) and tax on the schedule | 34,457.00 USD; 10,224.00 USD |
| California exemption credits: the joint personal credit 306.00 and one dependent's 475.00 (R&TC §17054) | 781.00 USD |
| California refund (negative means refund): 10,224.00 less the 781.00 of credits, against the withholding | -1,796.60 USD |

## The credits for the family

`us` figures the credits of a family (`axiom tax 2025`, `outputs/tax-2025.txt`); the book writes only what it knows. Riley
is a dependent the household claims (`claimed-by family`), and each stub of the pay is written `for me` or `for jordan`
(`2025-01-15 joint-checking <- acme 5_750.00 USD #wages for me`): a tie to a person of the return says whose the pay is,
holds no money back, and is how the credit for child and dependent care finds the spouse who earned less.

| Credit | 2025 | Why |
|---|---:|---|
| Child tax credit (IRC §24; Schedule 8812) | 2,200.00 USD | Riley is 6 at the end of 2025: 2,200 USD (Rev. Proc. 2025-32 §2.03). The modified adjusted gross income, 213,985.67 USD, is under the 400,000 USD where a joint return's credit begins to fall by 50 USD for each 1,000 USD, and the income tax of 26,150.13 USD takes it whole: total tax 23,950.13 USD, no additional child tax credit |
| Credit for other dependents | none | no one else is claimed |
| Earned income credit (IRC §32) | none | one child, joint: the credit is gone at 57,554 USD (Rev. Proc. 2024-40 §2.06) |
| Dependent care benefits (IRC §129; Form 2441, Part III) | 5,000.00 USD left out | the account took 5,000.00 USD in the year; the least of that, the 16,760.00 USD of care, the 91,593.71 USD Jordan earned (the lesser of the two, 97,440.07 USD of pay less 5,846.36 USD of deferrals; Alex earned 150,000.00 USD) and the 5,000 USD limit is 5,000.00 USD, so none of it is income |
| Credit for child and dependent care (IRC §21; Form 2441, Part II) | none | the 3,000 USD of expenses the credit counts for one person, less the 5,000.00 USD of benefits left out, is nothing; had the account not been used it would be 20% of 3,000 USD, 600.00 USD |

The care is 16,760.00 USD paid to `little-sprouts` (8 x 1,650.00 USD, January to August) and `kids-club` (4 x 890.00 USD, September
to December), `#childcare`, a purpose `std` declares; the dependent care account, a kind `us` declares, pays 416.66 USD of the bill in
some months (`journal/2025/04.ax`) and counts what is put into it as benefits. The project keeps only what is the book's own:
the purpose `household-pre-tax` that takes the pay set aside out of income. The account's yearly limit is `us`'s now (5,000 USD
for 2025, 7,500 USD from 2026, Public Law 119-21 §70404), and `axiom limits 2025` shows it as it did.

The adjusted gross income does not move, so neither do the federal tax before the credit and California's figures. What the
credits changed in this book is what `axiom tax` lists: the lines of the credits above, and the benefits as `us` counts them.

The 401(k) deferrals are the purpose `#household-deferral` (a `pre-tax-deferral`), and `us` counts them as pre-tax
when they arrive in a tax-deferred account: for Alex or Jordan, and so for the household. The book writes no law of
its own for them (it once did, and every deferral counted twice: 57,792.72 USD of pre-tax pay).

`axiom why itemized --year 2025` (`outputs/why-itemized.txt`) lists what made the
itemized deductions: the mortgage interest, month by month (24,077.32 USD in the
year), the gifts to charity (3,900.00 USD), and the salt cap's 20,907.75 USD.

The 529 begins with the opening statement's 24,600.00 USD (the register's first row,
after January's 250.00 USD, reads 24,850.00 USD: `outputs/register-riley-529.txt`). The 6,000.00 USD of 2025 contributions increase basis (`529-contributions`).
The 4,800.00 USD tuition payment is qualified; the 1,500.00 USD October transfer to
checking is not, and `axiom gains --year 2025` lists it among the withdrawals from
accounts that keep their basis with 392.94 USD of earnings (`outputs/gains-2025.txt`).
What the accounts paid for what their kinds pay (the daycare from the dependent-care
FSA, the medical bills from the HSA, the tuition) is listed apart, 6,294.86 USD of
earnings that relieve the lots and take nothing out: `us` counts a withdrawal as a
distribution, not a payment of what the account is for.
The separate 620.00 USD HSA transfer of November is also taxable income, which is
how the 1,012.94 USD of distributions is made: the receipt is mentioned in a
comment, but this source flow has no `against` link to the dentist payment and no
medical purpose. Its `!` waives the penalty only. A linked reimbursement is a
different, explicitly representable case and does not belong in this source's
taxable-distribution count.

The only penalty owed is the 529's, 39.29 USD (10% of the 392.94 USD of earnings),
which `axiom check` names on its line. Owed in all: a refund of 3,908.55 USD (the
federal refund, California's refund of 303.97 USD, and the penalty). The calculation uses
the displayed 2025 federal and California schedules, rounds each bracket slice to
cents, and uses the source's one-child filing status. It is an example calculation,
not tax advice. Before the return closes (`outputs/tax-2025-before-closing.txt`,
2026-01-05) the report shows what was counted and "not figured yet".

## What the commands show

`axiom check` reads 878 flows through 2025-12-31 without errors or warnings, with
1,096 planned after (what the contracts promise through the horizon); its notes are
the 529 penalty above and two stale-figure notes for limits `us` has no 2025 row for.
`axiom balance` ends at a net worth of 684,163.25 USD: the places hold 46,463.25 USD, and the two things the
household owns are counted at their prices (`holds HOME`, `holds CRV`): the house at 612,400.00 USD and the car at
25,300.00 USD.

The journal retains the monthly 250.00 USD checking-to-529 contributions and
2,800.00 USD checking-to-savings transfers from 2025. They remain history-derived
rhythms rather than newly invented outside-party contracts.
