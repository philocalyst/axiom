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
    Total: "total", "total(target, window = ever, recognition = accrual)", ["target", "window", "recognition"], false,
        "Sum in, out, gain or a purpose over week, month, year or ever. Recognition is cash, accrual or accrual-rounded; amounts are valued at occurrence dates.";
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
                    || index == 2 && matches!(name, "cash" | "accrual" | "accrual-rounded") =>
            {
                Some(ArgumentLookup::Value)
            }
            _ => None,
        }
    }
}
