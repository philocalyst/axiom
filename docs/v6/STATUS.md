# v6 status

What is built, what holds it to account, and what is next. The design is `DESIGN.md`; the readings of the earlier
variants are `docs/reading/`.

## Crates

| crate | what it is |
|---|---|
| `core` | `Day` (Joffe, checked against jiff's whole calendar; the federal legal holidays and `business_day`, IRC §7503), exact `Qty`/`Ratio`, the `Knowledge` algebra (`Qty`, `Maybe`, `Interval`, `Lanes<N>`), narrowing (`Bits`, `Cascade` with `Must`/`Prefer` steps), `Tree` (pre-order: a subtree is a range), cumulative `spread`, closed-form `Schedule`, and `par`: scoped threads over an atomic cursor (`map`, `fill`, `each`, `join`, a stable `counting_sort`), each worker owning a claimed slot or a `split_at_mut` chunk, no lock and no `unsafe`, the same answer on 1 thread or 64 |
| `engine` | `Flows<K>` columns sorted by day with the parallel counting sort, `Positions<K>` prefix sums refined by the tie its flows carry, FIFO relief by rank query, `Lots` (a place's open lots keyed by its policy), law filters with first crossings, the forecast (the books exact once, the drawn spending in `Lanes<64>`, its blocks in parallel, the dice seeded by the names of places and units, never their numbers) |
| `syntax` | lossless lines and tokens, `Diagnostic` (fixes marked sure or a choice), `format` (journals as aligned tables), the 80-odd diagnostic codes as one enum |
| `model` | a book, read in typed phases (below); every system a typed id; slots that change on a day; dependents (`claimed-by`) |
| `laws` | the tax laws written in the systems, compiled and evaluated as stratified views (DESIGN §2.7): declared tallies (`tally NAME [number]`) with their types and homes, a compile error for a law that reads a tally it counts into or for closing laws in a loop, and for a law its owner is never asked about; the people of a return (filers, dependents, and each person's own tallies), dated facts read as of the occasion, rounding, `known`, `let … in`, `extend KIND`, portions of the year (`here`, `home`, `sourced`) over a sourcing column found once in parallel; depreciation consumed from each part of an asset, an asset's sale against what is left and what it took (`depreciation`); `total` by per-place prefix sums; each stratum's walks in parallel over the rows their masks admit, their counts merged back into one order |
| `import` | CSV by a `format` the book declares, OFX; observations, `fresh`, journal text; `sync` sources and `known-as` spellings, and recognition (the party, the code, the contract occurrence a row keeps) |
| `export` | a book can always leave (DESIGN §2.10): its actual flows as the balanced postings of beancount, ledger or hledger, lots at their cost and day, statements as balance checks, prices; what a ledger has no place for is kept as notes |
| `lsp` | the language server, on three threads (a reader of stdin into a lock-free ring, a checker that publishes each finished snapshot through a one-slot `AtomicPtr` mailbox, the request thread, which never waits for a check): diagnostics with the laws', fixes as code actions, hover (a tally's declaration and doc too), definition, references, completion |
| `cli` | `check fix fmt import sync export balance register lots flow budget available forecast gains contracts claims tax limits why agenda parts lsp` |
| `bench` | `axiom-bench [YEARS [RUNS]]`: a deterministic 20-year book (about 495k flows), each stage timed, with fingerprints of the book, the laws' outcome, the positions and the forecast that must not change |
| `testkit` | what the tests of the laws share (books read from the examples or inline, run through a day, their tallies as text): a crate of its own, so that no helper one test file leaves unused is dead code |

## The model, in phases

`Book::read` is a pipeline of typed phases: Facts → Journal → Lowered → statements → claims → occurrences → Book. Each is
a function of `&Facts` and what the phases before it made, returns a type of its own, and says what is wrong into the
one list of diagnostics it is handed. The written lines are one table (`Lines`, ids `Id<Line>`) that the phases which
make rows add to. After `standing` the facts are only read, through `&`; a `Book` is its `Facts` and the results, and
dereferences to the facts. The facts are shared by `&` because that is what every worker can read at once; each phase owns its output and fills it in place, and the per-key stages (the lots per commodity, the restricted money per commodity, the stretches per position) take `&Facts` and their own inputs, so they can run side by side. So are the files: each is parsed once, and its declarations and its dated lines are read into a fragment of its own (a `Declared`; a `Journal` with its own `Lines` and codes), joined in the order of the files before anything reads them, with the lines numbered after the lines before and the codes interned in file order, so every id and every list is what one reader reading the files in turn makes. What the dated lines say of a declared contract (how far it reaches, which due days were
kept, a loan's payments) is its `Unfold`, beside the contract and never in it.

1. `declare`, `contracts`, `standing`: declarations to `Facts`. Kinds' purposes, basis, selection, liquidity, `sales-tax`, `takes`,
   `deferred`, who may own their things, and slot types are resolved and inherited down the tree once; the values places and kinds give
   slots are read by the slot's type into `Value`s (a day, an amount of a commodity, one of a slot's `Word`s, a system …) and
   kept only if they type, the kinds Rust code tests by are resolved once (`Known`) and each place carries a bit for
   each (`Traits`), and so are the slots it reads (`KnownSlot`: `in-service`, `grant-purpose`, `born`, `filing`, `works-in`, `located-in`); then each place's standing: its owner (`owner`, else the taxpayer it is held at, else
   the owner), household (`member`), liquidity, and residences (`lives us/ca from … until …`, which use the system
   they name); built-in places are the constants `UNKNOWN MARKET OPENING ME`; every commodity has its issuer.
2. `contracts` (still part of the facts): terms, schedules, windows, legs (amounts or shares of the whole), `also` flows (fixed, or an employer's
   match of what the occurrence put in, up to a cap), `deposit`, `grace`, and loans: `loan AMOUNT UNIT on DAY at RATE
   over SPAN` under a contract or under the lender's account, its payment the exact annuity of the terms (one rounding,
   the last payment takes what is left).
3. `journal`: dated lines to a typed `Journal` (flows, openings, statements, occurrences, claims, events, waivers, and
   the codes, prices, splits and measures the lines say), each written line one `Line`. It posts nothing, so a line may
   name what any file says.
4. `lower`: the journal to a `Lowered` of rows in day order, with the lots' events, gains and shifts and each contract's
   `Unfold`: legs carved and gathered (a leg says its own `#purpose`, `of`, `^code`, `for ENTITY` and `for 2026`, and is
   its flow's where it says none; a leg carved from an arrival is part of the flow the head brought in, so a kind's
   `takes` sees it: a stub's leg to the 401(k) is the deferral), trades through the market, exchanges,
   occurrences matched to due days (`dues::keep`; `waived`, `ends`, `now until`, `now at RATE` amend them), a loan's
   payments split into interest and principal by one walk over its rates and prepayments, deposits paid in and owed
   back, pending checks settled or voided through the cascade. What was due before the books begin is behind them.
5. `stretch` (returns the statements in the order of their stretches; the equations are built per position): statements
   and `?` amounts as one system of equations over the stretches between statements; unit
   propagation solves holes, gaps take what is accepted, and each mismatch is said once, on its own stretch, with the
   stories that would close it (an unread line, a solved `?`, a duplicate, a reversal, swapped digits, another
   account).
6. `claims`: payments settle claims through the cascade (code, then exact amount, then age) and take their purposes;
   an entity the owner owns (a sole proprietorship) is the owner's side of a claim. Then `ties`: restricted money
   after it arrives, one pass per commodity: a spend draws its own tie's money, then money whose tie permits its purpose, then
   untied money, then the rest; what each spend drew and what each tie has left are the laws' `on spend` and
   `remaining`, and `held` (DESIGN §2.5). A tie to an entity the owner owns is attribution, and holds nothing back.
7. `dues::plan`: what is still promised when the books end is planned (the `Occurrence`s of every contract through the
   horizon); what is past due is said.
8. `lots`, `verify`: gains (a commodity's events walked, each commodity on its own, in day order across places: arrivals, sales, moves that carry
   lots with their cost and day, splits, swaps, fees in kind; a place that only buys and sells first in first out is the
   rank query; named lots `fidelity[2024-09-05]`, `all VXUS ->`; a sale whose lots would realize differently, in a place
   with no policy, is said and relieves nothing; money in basis-keeping accounts in one pass, pro rata rounded once,
   each taking `Paid` for what the kind `pays` or `Withdrawn`),
   code rules, budgets (counting every commodity, each flow valued in the budget's at its own day's price, one rounding a flow, with recognition and refunds netted; a flow with no price is said, never counted as nothing), checked on the finished `Book`. `Book::walk` walks commodities again, keeping the lots a
   place still holds, and given a rule carries a loss into the lots bought within a window of its sale (`held_since`
   tacks the holding period of the units that replace a loss, which become a lot of their own; a gain's `adjustment`
   is the loss carried).

## Held to account

- 1373 tests, and clippy clean across the workspace, with no `#[allow]` anywhere. The laws' tests work every figure by hand
  from the sourced figures, at more than one income and status: the federal return (federal.rs, income.rs, family.rs,
  business.rs, retirement.rs, rental.rs), the states (states_*.rs, states1_*.rs, states3a_*.rs, states_returns.rs), two
  states on one return (two_states.rs, portions.rs), and the language (features.rs, people.rs, declared.rs, extend.rs,
  compile.rs). The tax tables of the states that print one are checked against their printed lines, the earned income
  credit against every row of the 2024 and 2025 EIC Tables. Every example's beancount export passes beancount 3's own
  `bean-check`.
- `examples/` read with no errors (03 says each of its expectations and nothing else) and meet their READMEs' figures to
  the cent: balances, net worth, gains (06: the lot engine's 23 rows), budgets, envelopes, claims, loans (07: payment
  1,809.59, payoff 276,282.05), and the returns: 02 (AGI 22,239.85, federal −2,640.00 after the lifetime learning credit,
  California −1,057.00 by its Tax Table), 04 (AGI 44,342.35, 71.88 owed: Schedule C, SE tax and QBI by `us/business`), 05
  (AGI 213,985.67, federal −3,643.87 with the child tax credit and the dependent care exclusion, California −1,796.60
  itemizing and adding back the HSA), 06 (AGI 200,506.81, −3,212.83 with qualified dividends and the additional Medicare
  tax), 07 (AGI 102,319.49, −1,564.40: Schedule E with the passive loss rules, the house's depreciation as unrecaptured
  §1250 gain), 08 (AGI 58,911.04, federal 124.38 owed, California −1,246.74 as a part-year resident on Form 540NR), 09
  (−2,252.82 with the tips deduction) and 10 (−1,586.08). 11 reconciles every statement and checks with no errors.
- Every line is read or said: a word the version does not read is an error (`not-yet`), never dropped, and so is a law
  that would never run.

## The laws

**The federal return** (`us`, with `us/business`, `us/rental`, `us/401k`, `us/ira`, `us/hsa`, `us/529`, `us/savers`,
`us/states`), all five filing statuses for 2024, 2025 and 2026, each figure from the IRS's revenue procedures and notices
or the statute, with Public Law 119-21 where it changed them. Its lines are declared tallies in Form 1040's order, each
counted by laws that read only the lines before it:

- Income: wages (with tips and overtime told apart), interest (Treasury and tax-exempt apart), dividends (qualified
  apart), gains netted on Schedule D with the loss limit and its carry, collectibles at 28%, unrecaptured §1250 gain at
  25%, distributions, Social Security by Publication 915 (with Publication 590-A's Appendix B for the IRA), Schedule C and
  SE, Schedule E with Form 8582's passive loss limit and §469(g)'s release, the foreign earned income exclusion's line,
  the state refund by the tax benefit rule.
- Adjustments and deductions: the IRA deduction with its phase-outs and the active-participant test from the book, the
  HSA, the SEP, self-employed health insurance, half the SE tax, student loan interest, educator expenses; the standard
  deduction with the additions for age and blindness, the senior deduction of 2025 to 2028, Schedule A line by line
  (medical over 7.5%, taxes with the SALT cap and its phase-down and the larger of income or sales tax, mortgage interest
  limited by the debt, investment interest, charity with its limits, carry and the 2026 floor, the 2026 limit on
  itemized deductions), the non-itemizer's charity deduction from 2026, the tips, overtime and car loan interest
  deductions, QBI with its wage and property limits and the 2026 phase-in.
- Taxes and credits: the Qualified Dividends and Schedule D Tax Worksheets, the AMT (Form 6251, with Part III), the net
  investment income tax, the additional Medicare tax on wages and on SE income; the foreign tax credit, the dependent
  care credit and exclusion, the education credits, the elderly or disabled credit, the saver's credit, the child tax
  credit and the credit for other dependents with Credit Limit Worksheets A and B, the adoption credit, the additional
  child tax credit, the earned income credit by the EIC Table; refundable credits beside payments; estimated tax by
  installment with the safe harbors and §7503's due days; the retirement accounts' limits, excesses and penalties, and
  required minimum distributions.

**Every state and the District of Columbia** (`lives us/XX`): the starting point the state's form uses, its additions
and subtractions (Treasury interest, Social Security, refunds, each state's retirement and pension exclusions by age),
its standard or itemized deductions (following the federal choice where its instructions require it, `itemizes`), its
exemptions and credits by filers and dependents, its brackets or tax table (checked against the printed lines), its own
minimum taxes and surtaxes where it has them (New York's recapture, California's Schedule P, Minnesota's M1MT and NIIT,
Massachusetts' surtax), its earned income credit, child and dependent credits and care credits, renter's and property
tax credits, and local taxes filed on its return (Maryland's counties, Indiana's). New York, New Jersey, California,
Pennsylvania and Massachusetts tax a part-year resident and a nonresident by their own forms (IT-203, NJ-1040NR, 540NR,
the PA classes, 1-NR/PY), from income sourced where it is earned (`works-in`, `located-in`), and give the credit for tax
paid to another state (and California the reverse credit). Each system's doc lists what it does not model and why.

**People and days.** A person is claimed on a return with `claimed-by`; a law counts the return's filers and dependents
(`filers(C)`, `dependents(C)`), sums over them (`filers-total`, `dependents-total`, `people-total`, `filers-least`), and
a `tally` read inside one of them is that person's own (a flow written `for jordan` is Jordan's as well). A slot changes
on a day (`2026-03-01 me now blind true`); a closing law reads the facts at December 31 of its year, as the code fixes
them. A household's members' places are one return: a move between them is no income.

**The language of the laws** gained, this round: declared tallies with their types and docs; counts of plain numbers;
`round-down`/`round-up`/`round`; amounts over amounts as numbers; `known(E)` for an unset slot (never a value standing
for none); `let NAME = A in B`; `extend KIND` for a system's laws on another's kind; `here(E)`, `home(E)`,
`sourced(E, us/xx)`, `days-home`, `months-home` for a return of part of a year or part of a state; `business`, `tie`,
`of`, `code`, `depreciation` as law variables; `business-day(DATE)`; `each year by EXPR`.

## What the owner is worth

`Book::net_worth` says its parts apart (`Worth`): what the owner's places hold, each commodity valued once at its last
price; what parties owe the owner less what the owner owes them, by the claims open that day; and each thing of the
owner's (an `asset` with a part bought, and no `#sale of` it received by the day) at its price if the commodity it
`holds` has one by then (`asset house : home` with `holds HOME`), else at what it cost, the basis of its parts before
depreciation. A commodity with no price by the day is named and left out, never valued at nothing. `balance` shows
the parts and says which things are at cost: cost is no market value. `available` counts money in hand in every
currency (every deposit that does not take time to reach, and every card), valued once at the day's price; a blocked
deposit is reached instead. 04 is 58,422.47 + 11,800.00 = 70,222.47 USD, 09 22,817.53 + 100.00, 11 -156,396.39 + 450.00
+ the condo's 403,480.00 and the laptop's 1,739.13 at cost = 249,272.74. A thing's commodity is the one it `holds`: the
language has no other link between an asset and the price observations of its commodity, so an asset that holds
nothing is counted at cost.

## The forecast

What happened and what is planned (contract occurrences, open claims) is the same on every path, so it is summed once,
exactly; what nobody planned, spending and income alike, is resampled per lane by month-long blocks of the last twelve
months of history, by top-level purpose and place, replayed day for day. Chance is a SplitMix64 seeded from the actual
flows alone, read by the names of their places and units (a system that declares a place numbers the rest anew, and the
futures do not move), so the same books always draw the same futures and a new plan changes the plan, not the dice.
Money tied to an envelope is moved to the envelope where it sits, so what is held never counts as in hand. Safe-to-spend
is the tenth percentile of each path's lowest balance to the horizon: what nine paths in ten could spend today and never
go below zero.

## Speed

`axiom-bench` on a 20-year book of 495,242 flows (11 cores, shared): read about 62 ms, compile 40, laws 46, positions
4, forecast 43, with every fingerprint unchanged on 1, 2, 3, 11 and 64 workers. The read went from 361 ms to 62 over
three rounds: the files parsed once and read side by side; lowering in stretches; one parallel counting sort by day
where there were three sorts and two copies of every row; the contracts and declarations found per file; and the
lines read with their tokens and words lent by the parsed document, none copied (the files' read from 33 ms to 17).
Positions went from 39.5 to 3.7 ms, the forecast from 380 to 43, the laws from 148.5 to 46.

## Next

- The part-year and nonresident returns and the credit for tax paid to another state of the other 46 states, in the
  pattern of the five (DESIGN §2.7: each state writes its lines once and reads them `here`, `home` and `sourced`).
- Federal: the kiddie tax (a dependent's own return is outside the resident's), several rentals as separate activities
  (Form 8582's worksheets), a home that was a rental (§121(d)(6): an asset's kind does not change), the first required
  minimum distribution's April 1 deadline, an IRA or HSA excess carried from year to year.
- The language: an amount times a number is rounded to the cent at once, so a form's product rounded to the dollar is
  rounded twice (New York's recapture writes `round(x / 1 USD * f, 1) * 1 USD` to avoid it); money kept exact until it is
  counted or rounded where the form rounds would remove the idiom. Membership has no date (a marriage in the middle of a
  year is a new household from a day). A slot a system needs on another system's kind can only be declared by that kind's
  own system.
- Speed: the file read's string-keyed `Facts::place` and `Facts::unit` lookups (about 30% of it), `Document::parse`, the
  journal's join (a 28 MB copy) and renumbering; the laws' filtered sums stay in the walk because the outcome keeps every
  count in firing order (DESIGN §2.7); restricted money is still a walk over the commodities a tied flow moved.
