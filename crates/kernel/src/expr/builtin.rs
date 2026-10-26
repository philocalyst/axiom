//! Names, signatures and documentation for the evaluator's implemented builtins.
#[derive(Clone, Copy, Debug)]
pub struct Signature {
    pub name: &'static str,
    pub label: &'static str,
    pub parameters: &'static [&'static str],
    pub documentation: &'static str,
    pub variadic: bool,
}
macro_rules! builtins {
    ($($id:ident: $name:literal, $label:literal, [$($parameter:literal),*], $variadic:literal, $documentation:literal;)*) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Builtin { $($id,)* }
        impl Builtin {
            pub const ALL: &'static [Self] = &[$(Self::$id,)*];
            pub fn lookup(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$id),)* _ => None }
            }
            pub const fn signature(self) -> Signature {
                match self { $(Self::$id => Signature {
                    name: $name, label: $label, parameters: &[$($parameter),*],
                    documentation: $documentation, variadic: $variadic,
                },)* }
            }
        }
    };
}
builtins! {
    Abs: "abs", "abs(value)", ["value"], false,
        "Absolute value of a scalar or amount; the unit is retained.";
    Floor: "floor", "floor(value)", ["value"], false,
        "Round a scalar or amount toward minus infinity. Scalars remain exact.";
    Ceil: "ceil", "ceil(value)", ["value"], false,
        "Round a scalar or amount toward plus infinity. Scalars remain exact.";
    Min: "min", "min(first, ...values)", ["first", "values"], true,
        "The smallest matching scalar or amount. Requires at least one value.";
    Max: "max", "max(first, ...values)", ["first", "values"], true,
        "The largest matching scalar or amount. Requires at least one value.";
    Date: "date", "date(year, month, day)", ["year", "month", "day"], false,
        "Construct a valid calendar date from three exact integers.";
    Value: "value", "value(amount, unit)", ["amount", "unit"], false,
        "Convert an amount into the target commodity using prices at the event date. Missing prices are errors.";
    Total: "total", "total(purpose, window = ever, recognition = accrual)", ["purpose", "window", "recognition"], false,
        "Sum a purpose or gain over week, month, year or ever. Recognition is cash, accrual or accrual-rounded; amounts are valued at occurrence dates. Physical in/out totals take an optional Kind before recognition.";
    Peak: "peak", "peak(value, window)", ["value", "window"], false,
        "The greatest value observed in a month, year or ever, including intraday changes.";
    Low: "low", "low(value, window)", ["value", "window"], false,
        "The least value observed in a month, year or ever, including intraday changes.";
    Days: "days", "days(condition, window)", ["condition", "window"], false,
        "Count inclusive days whose final state satisfies a condition in a month, year or ever.";
    Open: "open", "open(code)", ["code"], false,
        "Read remaining receivable and payable claims bearing one exact source code, allocated per claim into the current owner's currency.";
    Tally: "tally", "tally(line, year = year)", ["line", "year"], false,
        "Read the owner's counted total for a line and year; the current recognition year is the default.";
    Progressive: "progressive", "progressive(schedule, amount)", ["schedule", "amount"], false,
        "Apply a parameter table's marginal tax brackets to an amount, rounding each bracket's tax to its commodity quantum.";
    StraightLine: "straight-line", "straight-line(cost, life, in_service, period, convention = actual)", ["cost", "life", "in_service", "period", "convention"], false,
        "Straight-line depreciation over the current window. Life is a whole-month span, period is month or year, and convention is actual or mid-month.";
}

/// The implemented builtin's literal argument namespace. These lookups precede
/// local evaluation; convention words and ordinary argument values do not.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ArgumentLookup {
    Unqualified,
    Value,
    Code,
}
impl ArgumentLookup {
    pub(crate) fn get(self, names: &crate::Names, text: &str) -> Option<crate::Sym> {
        match self {
            Self::Unqualified => names.get(text),
            Self::Value | Self::Code => names.get_in(crate::Namespace::Value, text),
        }
    }
}
impl Builtin {
    pub(crate) fn literal_argument(self, index: usize, name: &str) -> Option<ArgumentLookup> {
        match self {
            Self::Peak | Self::Low | Self::Days if index == 1 => Some(ArgumentLookup::Value),
            Self::Open if index == 0 => Some(ArgumentLookup::Code),
            Self::Tally if index == 0 => Some(ArgumentLookup::Unqualified),
            Self::StraightLine
                if index == 3 && matches!(name, "month" | "year")
                    || index == 4 && matches!(name, "actual" | "mid-month") =>
            {
                Some(ArgumentLookup::Value)
            }
            Self::Total
                if index == 0
                    && matches!(
                        name,
                        "in" | "out" | "gain" | "week" | "month" | "year" | "ever"
                    )
                    || index == 1 && matches!(name, "week" | "month" | "year" | "ever")
                    || (1..=3).contains(&index)
                        && matches!(name, "cash" | "accrual" | "accrual-rounded") =>
            {
                Some(ArgumentLookup::Value)
            }
            _ => None,
        }
    }
}

/// One overload plan for evaluation and authored name uses. Direction selectors
/// choose the physical overload; a Kind operand is never guessed from its text.
#[derive(Clone, Copy)]
pub(crate) struct CallPlan {
    builtin: Builtin,
    pub kind: Option<usize>,
    pub recognition: usize,
    pub shorthand: bool,
    dynamic: bool,
}
#[derive(Clone, Copy)]
pub(crate) enum ArgumentRole {
    Expression,
    Kind,
    Literal(ArgumentLookup),
}
impl CallPlan {
    pub(crate) fn check_arity(self, count: usize) -> Result<(), super::Error> {
        use Builtin::*;
        let (min, max) = match self.builtin {
            Min | Max => (1, usize::MAX),
            Abs | Floor | Ceil | Open => (1, 1),
            Date => (3, 3),
            Value | Progressive | Peak | Low | Days => (2, 2),
            Tally => (1, 2),
            StraightLine => (4, 5),
            Total => (
                usize::from(self.kind.is_some()),
                if self.kind.is_some() || self.dynamic {
                    4
                } else if self.shorthand {
                    2
                } else {
                    3
                },
            ),
        };
        if (min..=max).contains(&count) {
            Ok(())
        } else {
            Err(super::Error::Syntax("wrong number of builtin arguments"))
        }
    }
    /// A source name can evaluate to a direction selector; only evaluated values
    /// establish that the ordinary total overload has at most three operands.
    pub(crate) fn authored(mut self) -> Self {
        self.dynamic |= self.builtin == Builtin::Total && self.kind.is_none() && !self.shorthand;
        self
    }
    pub fn role(self, index: usize, name: Option<&str>) -> ArgumentRole {
        if self.kind == Some(index) {
            return ArgumentRole::Kind;
        }
        if self.builtin == Builtin::Total && index > 0 {
            let literal = name.is_some_and(|name| {
                if index == self.recognition {
                    name.parse::<crate::recognition::Recognition>().is_ok()
                } else {
                    !self.shorthand
                        && index == 1
                        && matches!(name, "week" | "month" | "year" | "ever")
                }
            });
            return if literal {
                ArgumentRole::Literal(ArgumentLookup::Value)
            } else {
                ArgumentRole::Expression
            };
        }
        name.and_then(|name| self.builtin.literal_argument(index, name))
            .map_or(ArgumentRole::Expression, ArgumentRole::Literal)
    }
}
impl Builtin {
    pub(crate) fn plan(self, first: Option<&str>) -> CallPlan {
        let physical = self == Self::Total && matches!(first, Some("in" | "out"));
        let shorthand =
            self == Self::Total && matches!(first, Some("week" | "month" | "year" | "ever"));
        CallPlan {
            builtin: self,
            dynamic: first.is_none(),
            kind: physical.then_some(2),
            recognition: if physical {
                3
            } else if shorthand {
                1
            } else {
                2
            },
            shorthand,
        }
    }
    pub fn signatures(self) -> impl Iterator<Item = Signature> {
        std::iter::once(self.signature()).chain((self == Self::Total).then_some([
            Signature {
                name: "total",
                label: "total(in | out, window = ever, kind = empty, recognition = accrual)",
                parameters: &["in | out", "window", "kind", "recognition"],
                documentation: "Without a Kind, consolidate the subject boundary. With a Kind, count matching members' receipt/disposal volumes for the current owner, including internal transfers. Use written empty before an explicit fourth recognition policy. A known Kind literal precedes ordinary locals.",
                variadic: false,
            },
            Signature {
                name: "total",
                label: "total(window = ever, recognition = accrual)",
                parameters: &["window", "recognition"],
                documentation: "Sum the current legal purpose with an optional recognition policy.",
                variadic: false,
            },
        ]).into_iter().flatten())
    }
    /// Signature selection shares the evaluator's overload selector. This also
    /// works for incomplete editor calls, before a full Program can be compiled.
    pub fn signature_index(self, first: Option<&str>) -> usize {
        let plan = self.plan(first);
        if plan.kind.is_some() {
            1
        } else if plan.shorthand {
            2
        } else {
            0
        }
    }
}
