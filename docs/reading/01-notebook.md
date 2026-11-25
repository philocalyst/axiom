# Reading notes 01: the original design notebook and request (`~/Recovery/Axiom/original-design`)

These are 12 handwritten pages (IMG_3504–3516, transcribed below with uncertain words marked `[?]`), plus `original-request.txt`, `codex-request-history.md` and `codex-rewrite-assessment.md`. `other.md` in that folder is a contact list for the Beancount community and is not design input.

## Notebook, page by page

**3504: what a journal is**
- "The general model for input should be concentrated in the journal."
- "In most systems a journal is the substrate of record … debits (losses or withdrawals), credits (additions or deposits) are marked and recorded."
- **"The ultimate aim of a journal is to maintain a system that can tell you how much money is available to spend."**
- "Any intake or outtake always happens against two parties. This can always be described as payer and payee. The only requirement to be considered either is the fact that you hold a place for money to go. **If you're a garbage can, you count. The money goes to the trash.**"
- "The most common means of sectioning the flow of money is in the form of accounts. These add the concept of location to place. Different locations of money will often hold different meaning and semantics."

**3505: transactions are compositional**
- "A transaction can be described as any matched set of debits from at least one account to a set of credits to at least one account. **It's a set because payments are compositional.** You may want to leverage different semantics across accounts to maximize future value, or you just may lock the funds within a specific account to finalize on its amount alone."
- "While it is rare for the payee to also be a composition, it's not impossible … usually described as a string of transactions."
- Ideas:
  - **Transactions have implicit accounts.** Register an entity; if a known entity is the recipient, you need not write its account: it is derived.
  - It should be much more capable of describing complex financial realities.
  - **"A check uncashed should be a 'maybe', not 'now'."**
  - "Stocks and other financial instruments will have rich constraints. Other assets will have and even be functionally bound [to] liquidity. These have rigid assurances of [?]."
  - **"General effect system: these are crucial for forecasting."**
  - "While the model should represent the breadth of financial realities, certain agreements may be extraneous."

**3506: constraints and time**
- Diagram: "Debt asset owned (constrained by a set payment period)" leads to "End of payment period", where **"any actions afterwards error due to unfulfilled constraint."**
- **Risk**: "You can model risk in the general case by describing the properties of transfer. Which is to say the system works against a dimension of 'activity': **the value of things is only determined over the course of many, many actions.** You can describe concepts such as inflation or risk as **the cost of action rising on failing.**"
- **"Having a constraint-based specification of the world's economic systems. You could have models for banks, 401ks, etc., maintained by community.** Currently beancount's few constraints are that of double-entry bookkeeping, that is: posting an action on one account imposes a constraint of the inverse on another. **Constraints act as narrowing tools, so they remain opt-in.**"
- **"Against a timeline, actions are a subset of time. No two actions can happen at one time. If there is a conflict, order of declaration wins in loose mode. You can't constrain time, but you can constrain actions. Our model of time is contingent on a flow of actions. This means constraints based on future events only apply once an action has been filed at or beyond that date. Constraints are mutable, so the one way to remove a constraint error is just to loosen/take off the constraint, or resolve it to a loss."**
- "Commodities are a collection of rules defining their use; they exist on the same spectrum as financial instruments, in a group called commodities. Currency is a subset."
- "Linking accounts to more than one place should be done at account creation. If you're making a transaction that represents a particular place, you must mark it as such."

**3507: debts, liquidity, equity**
- Grammar sketch: `DATE EMPLOYER@income -> Assets/checking +$500`, read as "they paid / with this account / to my checking account / of this amount".
- **"Debts are just assumed money.** If someone owes you a debt, then that's an asset to you. It's a marker of total value, if it is not a direct currency. In the same way you can describe debts you owe as illiquid losses."
- **"We define liquidity as the number of mobility in this system.** It defines the relationship between the accounts you hold which are largely directly interchangeable with other accounts. **That is to say, the number of hops to perform the transaction is zero.**" Liquidity is graph distance.
- Accounts can hold more than one kind of commodity (gold and silver).
- Commodities are linked through a system for defining price, in a price-history file.
- "Equity is value. Starting a ledger usually involves setting an initial value."

**3509: "We need a better theory of accounts"**
- **"Institution is the method of issuing identity.** By default, all transactions are assumed to occur against your own person (an institution of just you)."
- When transacting with others, "the place money comes from isn't always 1-to-1 with the semantics defined by its origin institution."
- **"If a fund deposits $100 into a checking account, it's still money tied to the fund; it can't be used willy-nilly, even though the account itself cannot [tell]. Generalized: if an account is comprised of money coming from organizations with conflicting semantics, no transaction can be performed without narrowing the ambiguity."**
- **"The auto-add feature of ledger can be expressed as: each new account creates a tighter view of the world. You need to specify accounts in transactions because of 'requirements': they can only occur in a world with enough ambiguity to specify."** Accounts are refinements: you write one only when ambiguity demands it.
- **"If you have grant money, you don't have money, you have a subclass of money dictated by the grant."** Restricted money is a subtype of money.
- "Slapdash comments … Don't want the whole meta K/V thing."

**3510: categories, gains, importers, selection**
- Basic categories: Expenses (where money is out), Assets (holdings), Income (input), Equity (value).
- "Think we could handle gain on assets by requiring it on asset entry: cost basis. Need to figure out an ergonomic way to deal with immediate taxation: sales, capital gains."
- "Commodities can really be anything. Stocks, Clash Royale gems … this makes the responsibility of importers many times more important."
- Ledger records gain explicitly: `{$20.00}` purchase and `@ $50.00` sale.
- **Selection by date and tag only**, not by value: "Sell everything from [2026–2027]", "Empty all holdings marked house: [#house]".
- "Better importers lead to more data, and more data could mean much more precision."

**3511: typed money, price vs cost, valuation**
- **"A means to providing typing against money makes control over balance much simpler. If you would like the relative cost of a commodity to be fixed at the time of construction, rather than synced, you would just encode this into the type."** Cost basis belongs in the type.
- "There's a difference between price and cost. Ledger can represent this through its cost basis syntax, but I find this very unstructured and unuseful." Example: `2026 shell gasoline 11 gal {=2.29} @ $2.30`. Ledger silently books the difference to capital losses ("feels devious"). **"Those differences should DEFINITELY be recorded."**
- On ledger's value lookup ("what was BTC worth on __ in USD"): **"I think this is bad and underdescriptive. In general, you can represent any current valuation as a state machine. This processing should be pure and happen in-language."**

**3512: declarations, balancing, check, typing**
- In account declarations, define the constraints of payees (regex) and the commodities they may transact in.
- Ledger has a general expression language for constraints and math.
- **A global balancing account ("the go-to when two accounts are not defined"): "bad idea".**
- Aliases and mappings of account names: "conceptually weak and breaks typing."
- assert vs check (warning only): **"I don't mind a relaxed mode where most missed constraints are only warnings, but not as the default, and so no 'check'."**
- Payee aliases: **"Disagree, it should be typed all the way down."**
- **Tags have a minimal system of constraints**: where a tag can be placed.

**3513: surface rules**
- **Folder structure enforced by default, but overridable.**
- **`AMOUNT CURRENCY`, no dollar signs.**
- Transactions across dates: "not a bad idea, yet should use the same mechanism as stocks' constraints."
- **"Instead of tags, codes"**, with a regex-like grammar for meta rules.
- Cleared/uncleared state: **"I don't like mutability in journals. It's not really possible to avoid it, but it is discouraged."**
- A general doc-comment system: "great idea, as long as it's separated from plain comments."

**3514: payees, virtual postings, zero, assertions**
- **"Payee should just be a natural optional extension of a transaction arm. Like `100 USD / John`."** It matters because the place of money is not identity: PayPal transactions always appear to or from PayPal, not the actual recipient. **"They are tree-like data, like accounts, and should be able to be nested."**
- Budgeting through virtual postings: "pretty smart, again, this sort of notation should be tracked and linked, usually elided."
- **"The only number that needs no currency is 0. Okay, but just have a term 'EMPTY'."**
- Fold assertions into transactions with `=`: senseless when already balanced; **good as an alternative to balancing.**
- Marking accounts as adjusted: bad if it looks like a regular transaction; **"should be part of the one class of escape hatches."**

**3515: order is law**
- "Order is convention … **Should be law, and consistent. So second should always be target.** `800 USD @ 50.00` for shares."
- **"Soft transactions should be enwrapped in parentheses. Like `(1000 AAPL @ $1)`, so as not to impact the [balance]."**
- Confused by `{{}}` and `@@`.
- **"Commodity swaps should work against base currency."**

**3516: automation, splitting, systems, extension**
- **Automated transactions matching a predicate: "a pretty bad idea … mixes the idea of a ledger, to record transactions."** They bring weird conditions (recursion, multiplication). For virtual postings, steal the association property and move it to tags.
- **"Splitting/recurring should link with the same primitive used for something like predicting cost recovery.** 2025 purchase $100 / 2026 would stretch it across that time."
- **Global tax or tithe** ("income with church tithe"): **"explicitly link the semantics of a particular account with a system."**
- **"Attributes of simple variety can be defined entirely in-language. Ones of greater complexity are allowed to use script, in some kind of language like Lean[?]."**

## original-request.txt (the first prompt, with the notebook attached)

- "a magical application that is **progressively complicated**, allows rich constraints, expresses much more complex financial situations, with strong error messages when violated (even prettier than janklang's, and as helpful)."
- "comprehensive budgeting/accounting … simple, fully typed, **runs forecasts easily**, a complete idea of **where your money lies and where it may go based on historical data**, tax reports generated **from the constraints of the systems you operate within**."
- **"Capture the nuance of a 401k or college savings, catch postings that try to transfer money in a way that violates their constraints, and infer it in most (if not all) cases. Constraints at all levels, down to country, state and city, letting the community define constraints to work against."**
- Advanced Rust typing and borrowing to avoid allocation, efficient "**especially at low monetary sizes**", deeply parallel, "**capable of dealing with gaps in its knowledge or externalities in transactions that may be missed**."
- "Language gorgeous and simple … progressive complexity … stocks, bonds and property tracked in full granularity. **No direct internet cooperation, but associated scripts** that define what happens on a sync (house prices)."
- "Find a massively simpler formulation … as much done at compile time as possible … SIMD accelerated … great crate separation … avoid Arc/Mutex … an order of magnitude drop in line count (no golfing)."

## codex-request-history.md

- "Should feel consistent in its authoring surface, end to end, and for most people incredibly simple. It never stops being simple … with **the ledger being the final source of truth**, and leveraging community effort to define many economic systems."
- "Be maximally CLEVER." Prototype data structures: **SoA, niches, frontier stuff, unsafe, tagless enums**.
- "More composable features … then more work can be done in the stdlib rather than the core."
- **"No schemas, all should be authored in this beancount-inspired language … even simpler than beancount at base due to better inference."**
- Q: "should an ordinary transaction containing named holes become a reusable pattern, with types inferred from its amounts, accounts and rules?" **A: "Yes, patterns in the ledger language, no schema declarations."**
- "Error reporting vastly clearer and beautiful, exceeding janklang."

## codex-rewrite-assessment.md (of canonical v1, about 71k lines)

- Diagnosis: **"many strong parts, but too many equally plausible centers."** There should be one center: source → typed forms → canonical claims → checked world → book interpretations → reports and closes.
- Keep: exactness and determinism, immutable evidence and correction lineage, explicit ambiguity, the strong domain laws, independent checking (the settlement certificate discipline), adversarial and differential tests.
- Uniform outcomes: `Proven(value, cert) | Alternatives | Missing(requirements) | Conflict | Incomplete`.
- `Claim { predicate: DefinitionId, arguments, phase, provenance }`, neither a giant enum nor string maps.
- Identities: RevisionId (bytes), DefinitionId, ModelSetId, OccurrenceId, ValueId, ClaimId, WorldId, ViewId, CloseId. **Comment edits give a new revision and the same world.**
- **Simplicity laws**:
  1. A new domain adds no parser production.
  2. A new form adds no kernel enum variant.
  3. A new book adds no world or close type.
  4. Packages use the stdlib's compiler.
  5. Every authoritative result goes through one certificate calculus.
  6. One hole and diagnostic behaviour.
  7. Packages derive candidates, never accepted truth.
  8. **Equal amount, date and party never imply identity.**
  9. Recognition is pure.
  10. Results survive restart.
  11. Warm equals clean.
  12. A second world, close or package type is a design failure.
- It argued *against* early set-theoretic types, ornaments and lenses (as unproven boundaries). **The user now asks for more type theory, so the v6 answer must show those ideas *reducing* the kernel, not adding boundaries.**

## What the notebook adds to the v6 direction

1. **Time is the flow of actions** ("constraints on future events apply once an action is filed at or beyond that date"). "Now" is the ledger's own frontier, never the wall clock. This is the user's "agnostic to current time".
2. **Constraints are narrowing tools, opt-in, mutable; an error resolves by loosening, or by "resolving it to a loss".** That is a reparation (FCL ⊗) whose final reparation is to recognize a loss.
3. **Restricted money is a subtype of money** ("a subclass of money dictated by the grant"), and **cost basis fixed at construction is in the type**. This is typed money with refinements.
4. **Accounts are refinements that narrow ambiguity**: you write one only when the world is ambiguous enough to need it, otherwise it is inferred. Hole narrowing over a finite set: unique gives inference; several gives "you must specify".
5. **Liquidity = hops** (graph distance). **Risk and inflation = the cost of action rising over many actions.**
6. **Valuation is a state machine**, pure and in-language (not an external price-lookup integral).
7. Surface laws:
   - `AMOUNT UNIT`; `EMPTY` (polymorphic zero);
   - **the second is always the target**; soft or pending is `( … )`;
   - **payee as an optional nested tree** `100 USD / John`;
   - codes not tags, with a regex-like grammar; selection by date range or code (`[2026-2027]`, `[#house]`);
   - doc comments separate from comments; folder structure enforced but overridable;
   - **one class of escape hatches** (adjustments); assertions `=` as an alternative to balancing; **no global balancing account**; relaxed mode exists but is not the default.
8. **No automated transactions matching a predicate** (they mix concerns, recurse and multiply). **Splitting, recurring and cost recovery share one primitive** (spreading over time). **Systems (tax, tithe) link explicitly to accounts.**
9. Extension: simple attributes in-language; complex ones by script (the user now wants AOT-compiled, total and small).
