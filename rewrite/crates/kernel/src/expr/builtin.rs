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
    Tally: "tally", "tally(line, year = year)", ["line", "year"], false,
        "Read the owner's counted total for a line and year; the current recognition year is the default.";
    Progressive: "progressive", "progressive(schedule, amount)", ["schedule", "amount"], false,
        "Apply a parameter table's marginal tax brackets to an amount, rounding each bracket's tax to its commodity quantum.";
    StraightLine: "straight-line", "straight-line(cost, life, in_service, period, convention = actual)", ["cost", "life", "in_service", "period", "convention"], false,
        "Straight-line depreciation over the current window. Life is a whole-month span, period is month or year, and convention is actual or mid-month.";
}
