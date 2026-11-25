//! The words a law is written with, from closed sets: its trigger, its steps, the words of its expressions, the
//! functions and fields it can name. Each is read once, when the law is scanned or lowered, and the lowered law holds
//! the enum, so nothing at run time compares a word.

use axiom_model::Period;
use axiom_syntax::vocabulary;

use crate::ir::Quantity;
use crate::scan::RawTrigger;

vocabulary! {
    /// The word a trigger line begins with.
    pub enum TriggerWord {
        On = "on",
        Each = "each",
        Always = "always",
        By = "by",
    }
}

vocabulary! {
    /// What `on` fires for: the flows into or out of the subject, the gains of its sales, any flow, or the spending of
    /// its restricted money.
    pub enum Occasion {
        In = "in",
        Out = "out",
        Gain = "gain",
        Flow = "flow",
        Spend = "spend",
    }
}

impl Occasion {
    pub(crate) const fn trigger(self) -> RawTrigger {
        match self {
            Occasion::In => RawTrigger::In,
            Occasion::Out => RawTrigger::Out,
            Occasion::Gain => RawTrigger::Gain,
            Occasion::Flow => RawTrigger::Flow,
            Occasion::Spend => RawTrigger::Spend,
        }
    }
}

vocabulary! {
    /// The period `each` takes.
    pub(crate) enum Each {
        Month = "month",
        Year = "year",
    }
}

impl Each {
    pub(crate) const fn period(self) -> Period {
        match self {
            Each::Month => Period::Month,
            Each::Year => Period::Year,
        }
    }

    /// The word for a period an `each` law runs over.
    pub(crate) const fn of_period(period: Period) -> Each {
        match period {
            Period::Month => Each::Month,
            Period::Year => Each::Year,
        }
    }
}

vocabulary! {
    /// The word a step of a law begins with.
    pub enum StepWord {
        When = "when",
        Unless = "unless",
        Let = "let",
        Require = "require",
        Warn = "warn",
        Count = "count",
        Owe = "owe",
        Consume = "consume",
        Carry = "carry",
    }
}

vocabulary! {
    /// Steps of an earlier Axiom this version does not model: kept as written, never evaluated.
    pub(crate) enum Unmodelled {
        Derive = "derive",
    }
}

vocabulary! {
    /// The words an expression or a step is joined with.
    pub enum Keyword {
        As = "as",
        And = "and",
        By = "by",
        Closing = "closing",
        Else = "else",
        From = "from",
        If = "if",
        In = "in",
        Is = "is",
        Let = "let",
        Not = "not",
        Or = "or",
        Overrides = "overrides",
        Per = "per",
        Then = "then",
        To = "to",
        Within = "within",
    }
}

vocabulary! {
    /// What a `tally` line says the tally holds, after its name. With no word it holds amounts.
    pub(crate) enum Holds {
        Amount = "amount",
        Number = "number",
    }
}

impl Holds {
    pub(crate) const fn quantity(self) -> Quantity {
        match self {
            Holds::Amount => Quantity::Money,
            Holds::Number => Quantity::Number,
        }
    }

    pub(crate) const fn of_quantity(quantity: Quantity) -> Holds {
        match quantity {
            Quantity::Money => Holds::Amount,
            Quantity::Number => Holds::Number,
        }
    }
}

vocabulary! {
    /// The functions an expression calls.
    pub enum Function {
        Value = "value",
        Min = "min",
        Max = "max",
        Abs = "abs",
        Date = "date",
        Progressive = "progressive",
        Tally = "tally",
        Total = "total",
        StraightLine = "straight-line",
        Filers = "filers",
        FilersTotal = "filers-total",
        FilersLeast = "filers-least",
        Known = "known",
        Dependents = "dependents",
        DependentsTotal = "dependents-total",
        PeopleTotal = "people-total",
        RoundDown = "round-down",
        RoundUp = "round-up",
        Round = "round",
        BusinessDay = "business-day",
        Here = "here",
        Home = "home",
        Sourced = "sourced",
    }
}

vocabulary! {
    /// Which way `total` counts.
    pub(crate) enum Way {
        In = "in",
        Out = "out",
    }
}

vocabulary! {
    /// Over what `total` counts: the month or year of the day, or ever.
    pub(crate) enum Reach {
        Month = "month",
        Year = "year",
        Ever = "ever",
    }
}

vocabulary! {
    /// How `straight-line` counts the month an asset goes into service in.
    pub(crate) enum Convention {
        MidMonth = "mid-month",
    }
}

vocabulary! {
    /// What an expression may ask of a thing with a dot: `amount.unit`, `self.age`, `house.in-service`.
    pub(crate) enum Field {
        Unit = "unit",
        Age = "age",
        Balance = "balance",
        Cost = "cost",
        /// The calendar year a date falls in: `self.born.year`.
        Year = "year",
        InService = "in-service",
        /// What the things an entity owns cost, by the end of the year: its property's unadjusted basis (IRC §199A(b)(6)).
        Property = "property",
        /// A place's kind is asked of the place (`owner is sole-proprietorship`), never read as a slot.
        Kind = "kind",
    }
}
