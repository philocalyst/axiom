//! The kinds of problem a diagnostic can be about: `error[statement]`, an editor's `code`, the word `axiom fix` takes.

use crate::vocabulary;

vocabulary! {
    /// A stable short name for the kind of problem a diagnostic is about. Several mistakes may share one (`syntax` is
    /// any line that does not read); a code is never renamed, because a book's `axiom fix CODE` and an editor's filters
    /// name it.
    pub enum Code {
        /// A flow of an asset dated after its sale, which the sale does not count.
        AfterSale = "after-sale",
        /// `all` of a commodity that the place does not hold, or that names none.
        All = "all",
        /// An `also` line of a term that does not read.
        Also = "also",
        /// A sale whose candidate lots would realize differently, with no policy to choose.
        Ambiguous = "ambiguous",
        /// An amount that is not written, or not typed, as its place needs.
        Amount = "amount",
        /// A contract with a second `area`.
        Area = "area",
        /// A function given the wrong number of arguments.
        Arity = "arity",
        /// A name that is not an asset where an asset goes.
        Asset = "asset",
        /// A `basis` that is `?`, or written where no units arrive.
        Basis = "basis",
        /// A budget overspent.
        Budget = "budget",
        /// A standing order's `buy` line that does not read.
        Buy = "buy",
        /// A law that carries a loss without watching gains.
        Carry = "carry",
        /// A claim between two parties neither of whom is the owner, or without an amount.
        Claim = "claim",
        /// A `^code` of no shape the book declares, or given on a line it does not touch.
        Code = "code",
        /// A law that takes an asset's basis where it cannot, or more than a part has left.
        Consume = "consume",
        /// A contract whose terms, dates or lines do not agree.
        Contract = "contract",
        /// A kind or a purpose that is, through its parents, under itself.
        Cycle = "cycle",
        /// A day that is not one.
        Date = "date",
        /// A date pattern of an import format that cannot be read.
        DatePattern = "date-pattern",
        /// A person who is a member of a return and a dependent claimed on it, or claimed by themselves.
        Dependent = "dependent",
        /// A contract's deposit that does not read.
        Deposit = "deposit",
        /// A name declared twice.
        Duplicate = "duplicate",
        /// A param with two rows for one key.
        DuplicateRow = "duplicate-row",
        /// A law whose first line is no trigger.
        ExpectedTrigger = "expected-trigger",
        /// An `extend` of a kind that is not declared, or holding more than laws.
        Extend = "extend",
        /// A law that could not be figured for a year.
        Figure = "figure",
        /// An import `format` that does not read.
        Format = "format",
        /// A line of a `format` that is not one.
        FormatKeyword = "format-keyword",
        /// A difference from a statement, accepted with `!`.
        Gap = "gap",
        /// A move of a commodity into a place that does not hold it.
        Holds = "holds",
        /// An `input` line of a contract, or a `+` that adds a share of one, that does not read.
        Input = "input",
        /// A `known-as` pattern that cannot read what it should.
        KnownAs = "known-as",
        /// Closing laws that read each other in a loop.
        LawCycle = "law-cycle",
        /// A loan that does not read.
        Loan = "loan",
        /// A loan that opens owing what its terms say on the day.
        LoanOpening = "loan-opening",
        /// A named lot the place does not hold.
        Lot = "lot",
        /// A measure used wrongly: a commodity that is held, an amount not given.
        Measure = "measure",
        /// A law with no trigger.
        MissingTrigger = "missing-trigger",
        /// A law set on an occasion its owner is never asked about, so it would never run: a closing law under a kind.
        NeverAsked = "never-asked",
        /// A return asked of a book in which no entity lives in a system.
        NoResident = "no-resident",
        /// A line under a declaration that says nothing there.
        NotRead = "not-read",
        /// A line of an earlier Axiom that this one does not read yet.
        NotYet = "not-yet",
        /// An opening that does not say what an asset cost.
        Opening = "opening",
        /// A flow between two places neither of which is the owner's.
        Outside = "outside",
        /// A promise past due.
        Overdue = "overdue",
        /// A promise the books end owing.
        Owed = "owed",
        /// An `owner` line that names no kind of entity.
        Owner = "owner",
        /// A param written without the keys it needs.
        ParamKey = "param-key",
        /// A row of a param that does not read.
        ParamRow = "param-row",
        /// A row of a param with a different shape from the first.
        ParamShape = "param-shape",
        /// A value of a param that is not one.
        ParamValue = "param-value",
        /// A place that is not held where its path says.
        Path = "path",
        /// A tally read by the portion of the year it was counted in (`here`, `home`, `sourced`) where no such portion exists: in a
        /// law of flows, which reads the running tally, or of a tally only closing laws count, whose counts are of the year.
        Portion = "portion",
        /// A price that is missing, or a trade that does not state its cash and its units on opposite sides.
        Price = "price",
        /// What a law owes for a flow, said for completeness.
        Priced = "priced",
        /// A law's `require` that was broken.
        Require = "require",
        /// A residence (`lives`) that does not read.
        Residence = "residence",
        /// A `sales-tax` that does not read.
        SalesTax = "sales-tax",
        /// A pending check settled, returned or voided when nothing carries its code.
        Settle = "settle",
        /// A shared term that does not say how much was shared.
        Share = "share",
        /// A sale of units a place does not hold.
        Short = "short",
        /// A type of a slot that is not one, or a value that is not of its type.
        Slot = "slot",
        /// A split that holds more than can be counted.
        Split = "split",
        /// A person who files jointly with a spouse the book does not have.
        Spouse = "spouse",
        /// A param with no row for the year asked, so that the latest is used.
        StaleFigure = "stale-figure",
        /// A statement the books disagree with.
        Statement = "statement",
        /// A `straight-line` that is misplaced or misapplied.
        StraightLine = "straight-line",
        /// An import source that does not read.
        Sync = "sync",
        /// A line of a `sync` source that is not one.
        SyncLine = "sync-line",
        /// A line that does not read.
        Syntax = "syntax",
        /// A `takes` line that does not read.
        Takes = "takes",
        /// A tally counted both as numbers and as money, or counted as the other of what its `tally` line says it holds.
        Tally = "tally",
        /// A `?` the statements cannot solve.
        UnknownAmount = "unknown-amount",
        /// A name that nothing declares.
        UnknownName = "unknown-name",
        /// `each` of something that is not a period.
        UnknownPeriod = "unknown-period",
        /// A step of a law that is not one.
        UnknownStep = "unknown-step",
        /// A tally nobody declares or counts.
        UnknownTally = "unknown-tally",
        /// `on` something that is not a trigger.
        UnknownTrigger = "unknown-trigger",
        /// A statement of a place nothing has moved into.
        Unopened = "unopened",
        /// An expression this version does not evaluate.
        Unsupported = "unsupported",
        /// A `waived` line for a claim nothing owed.
        Waive = "waive",
        /// A law's `warn` that was broken.
        Warn = "warn",
    }
}
