//! Names, signatures and documentation for the evaluator's implemented builtins.
#[derive(Clone, Copy, Debug)]
pub struct Signature {
    pub name: &'static str,
    pub label: &'static str,
    pub parameters: &'static [SignatureParameter],
    pub documentation: &'static str,
}
/// Argument shape information; Any leaves the operand's shape unproven.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Expectation {
    Any,
    Numeric,
    Scalar,
    Amount,
    AmountOrZero,
    Date,
    Span,
    Name,
    Schedule,
    Condition,
    Ordered,
    Unit,
    Kind,
    Window,
    Recognition,
    Period,
    Convention,
}
impl Expectation {
    /// Whether this bare global name matches; expressions and lexical shadows
    /// remain unproven. This is a hint, not an evaluation guard.
    pub fn matches_name(self, book: &crate::Book, name: crate::Sym) -> Option<bool> {
        match self {
            Self::Unit => Some(book.commodities().contains_key(&name)),
            _ => self.matches_symbol(book.names(), name),
        }
    }
    pub(crate) fn matches_symbol(self, names: &crate::Names, name: crate::Sym) -> Option<bool> {
        let text = names.text(name);
        match self {
            Self::Kind => Some(name.namespace() == crate::Namespace::Kind),
            Self::Window => Some(
                name.namespace() == crate::Namespace::Value
                    && matches!(text, "week" | "month" | "year" | "ever"),
            ),
            Self::Recognition => Some(
                name.namespace() == crate::Namespace::Value
                    && text.parse::<crate::recognition::Recognition>().is_ok(),
            ),
            Self::Period => Some(
                name.namespace() == crate::Namespace::Value && matches!(text, "month" | "year"),
            ),
            Self::Convention => Some(
                name.namespace() == crate::Namespace::Value
                    && matches!(text, "actual" | "mid-month"),
            ),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cardinality {
    Required,
    Optional,
    Rest,
}
#[derive(Clone, Copy, Debug)]
pub struct SignatureParameter {
    pub name: &'static str,
    pub expectation: Expectation,
    pub cardinality: Cardinality,
}
impl SignatureParameter {
    pub const fn new(
        name: &'static str,
        expectation: Expectation,
        cardinality: Cardinality,
    ) -> Self {
        Self {
            name,
            expectation,
            cardinality,
        }
    }
}
impl Signature {
    pub fn active_parameter(self, index: usize) -> Option<usize> {
        (index < self.parameters.len())
            .then_some(index)
            .or_else(|| {
                self.parameters
                    .len()
                    .checked_sub(1)
                    .filter(|&last| self.parameters[last].cardinality == Cardinality::Rest)
            })
    }
    pub fn parameter(self, index: usize) -> Option<&'static SignatureParameter> {
        self.active_parameter(index)
            .map(|index| &self.parameters[index])
    }
    pub const fn accepts(self, count: usize) -> bool {
        self.bounds().accepts(count)
    }
    const fn bounds(self) -> Bounds {
        let mut min = 0;
        let mut index = 0;
        while index < self.parameters.len() {
            if matches!(self.parameters[index].cardinality, Cardinality::Required) {
                min += 1;
            }
            index += 1;
        }
        let max = match self.parameters.last() {
            Some(parameter) if matches!(parameter.cardinality, Cardinality::Rest) => usize::MAX,
            _ => self.parameters.len(),
        };
        Bounds { min, max }
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    min: usize,
    max: usize,
}
impl Bounds {
    const fn accepts(self, count: usize) -> bool {
        self.min <= count && count <= self.max
    }
}
macro_rules! builtins {
    ($($id:ident: $name:literal, $label:literal, [$(($parameter:literal, $expectation:ident, $cardinality:ident)),*], $documentation:literal;)*) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Builtin { $($id,)* }
        impl Builtin {
            pub const ALL: &'static [Self] = &[$(Self::$id,)*];
            pub fn lookup(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$id),)* _ => None }
            }
            fn bounds(self) -> Bounds {
                match self { $(Self::$id => const { Builtin::$id.signature().bounds() },)* }
            }
            pub const fn signature(self) -> Signature {
                match self { $(Self::$id => Signature {
                    name: $name, label: $label, parameters: const { &[$(SignatureParameter::new($parameter, Expectation::$expectation, Cardinality::$cardinality)),*] },
                    documentation: $documentation,
                },)* }
            }
        }
    };
}
builtins! {
    Abs: "abs", "abs(value)", [
        ("value", Numeric, Required)
    ],
        "Absolute value of a scalar or amount; the unit is retained.";
    Floor: "floor", "floor(value)", [
        ("value", Numeric, Required)
    ],
        "Round a scalar or amount toward minus infinity. Scalars remain exact.";
    Ceil: "ceil", "ceil(value)", [
        ("value", Numeric, Required)
    ],
        "Round a scalar or amount toward plus infinity. Scalars remain exact.";
    Min: "min", "min(first, ...values)", [
        ("first", Ordered, Required),
        ("values", Ordered, Rest)
    ],
        "The smallest matching scalar or amount. Requires at least one value.";
    Max: "max", "max(first, ...values)", [
        ("first", Ordered, Required),
        ("values", Ordered, Rest)
    ],
        "The largest matching scalar or amount. Requires at least one value.";
    Date: "date", "date(year, month, day)", [
        ("year", Scalar, Required),
        ("month", Scalar, Required),
        ("day", Scalar, Required)
    ],
        "Construct a valid calendar date from three exact integers.";
    Value: "value", "value(amount, unit)", [
        ("amount", AmountOrZero, Required),
        ("unit", Unit, Required)
    ],
        "Convert an amount into the target commodity using prices at the event date. Missing prices are errors.";
    Total: "total", "total(purpose, window = ever, recognition = accrual)", [
        ("purpose", Any, Optional),
        ("window", Window, Optional),
        ("recognition", Recognition, Optional)
    ],
        "Sum a purpose or gain over week, month, year or ever. Recognition is cash, accrual or accrual-rounded; amounts are valued at occurrence dates. Physical in/out totals take an optional Kind before recognition.";
    Peak: "peak", "peak(value, window)", [
        ("value", Ordered, Required),
        ("window", Window, Required)
    ],
        "The greatest value observed in a month, year or ever, including intraday changes.";
    Low: "low", "low(value, window)", [
        ("value", Ordered, Required),
        ("window", Window, Required)
    ],
        "The least value observed in a month, year or ever, including intraday changes.";
    Days: "days", "days(condition, window)", [
        ("condition", Condition, Required),
        ("window", Window, Required)
    ],
        "Count inclusive days whose final state satisfies a condition in a month, year or ever.";
    Stock: "stock", "stock(account, unit)", [
        ("account", Name, Required),
        ("unit", Unit, Required)
    ],
        "Read the account's exact quantity of one commodity in the current inventory phase, without valuing other holdings. Unknown selected quantities are errors.";
    Open: "open", "open(code)", [
        ("code", Any, Required)
    ],
        "Read remaining receivable and payable claims bearing one exact source code, allocated per claim into the current owner's currency.";
    Tally: "tally", "tally(line, year = year)", [
        ("line", Name, Required),
        ("year", Scalar, Optional)
    ],
        "Read the owner's counted total for a line and year; the current recognition year is the default.";
    Progressive: "progressive", "progressive(schedule, amount)", [
        ("schedule", Schedule, Required),
        ("amount", AmountOrZero, Required)
    ],
        "Apply a parameter table's marginal tax brackets to an amount, rounding each bracket's tax to its commodity quantum.";
    StraightLine: "straight-line", "straight-line(cost, life, in_service, period, convention = actual)", [
        ("cost", Amount, Required),
        ("life", Span, Required),
        ("in_service", Date, Required),
        ("period", Period, Required),
        ("convention", Convention, Optional)
    ],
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
    overload: Selector,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Selector {
    Ordinary,
    In,
    Out,
    Gain,
    Window,
    Deferred,
}
#[derive(Clone, Copy)]
pub(crate) enum ArgumentRole {
    Expression,
    Kind,
    Literal(ArgumentLookup),
}
impl CallPlan {
    pub(crate) fn check_arity(self, count: usize) -> Result<(), super::Error> {
        let ordinary = self.builtin.bounds().accepts(count);
        let physical = const { PHYSICAL_TOTAL.bounds() }.accepts(count);
        let window = const { WINDOW_TOTAL.bounds() }.accepts(count);
        let accepted = match self.overload {
            Selector::Ordinary | Selector::Gain => ordinary,
            Selector::In | Selector::Out => physical,
            Selector::Window => window,
            Selector::Deferred => {
                ordinary || self.builtin == Builtin::Total && (physical || window)
            }
        };
        if accepted {
            Ok(())
        } else {
            Err(super::Error::Syntax("wrong number of builtin arguments"))
        }
    }
    /// A source name can evaluate to a direction selector; only evaluated values
    /// establish that the ordinary total overload has at most three operands.
    pub(crate) fn authored(mut self) -> Self {
        if self.builtin == Builtin::Total && self.ordinary() {
            self.overload = Selector::Deferred;
        }
        self
    }
    pub(crate) fn ordinary(self) -> bool {
        matches!(self.overload, Selector::Ordinary | Selector::Gain)
    }
    pub(crate) fn deferred_selector(self) -> Option<Builtin> {
        (self.builtin == Builtin::Total && self.overload == Selector::Deferred)
            .then_some(self.builtin)
    }
    pub(crate) fn possible_kind(self, index: usize) -> bool {
        self.deferred_selector().is_some()
            && PHYSICAL_TOTAL
                .parameter(index)
                .is_some_and(|p| p.expectation == Expectation::Kind)
    }
    fn signature_index(self) -> usize {
        match self.overload {
            Selector::In | Selector::Out => 1,
            Selector::Window => 2,
            _ => 0,
        }
    }
    fn signature(self) -> Signature {
        match self.overload {
            Selector::In | Selector::Out => PHYSICAL_TOTAL,
            Selector::Window => WINDOW_TOTAL,
            _ => self.builtin.signature(),
        }
    }
    pub(crate) fn argument(self, expected: Expectation) -> Option<usize> {
        self.signature()
            .parameters
            .iter()
            .position(|p| p.expectation == expected)
    }
    pub(crate) fn selector(self) -> Selector {
        self.overload
    }
    pub(crate) fn shorthand(self) -> bool {
        self.overload == Selector::Window
    }
    pub(crate) fn expectation(self, index: usize) -> Expectation {
        let expected = self
            .signature()
            .parameter(index)
            .map_or(Expectation::Any, |p| p.expectation);
        if self.overload == Selector::Deferred
            && self
                .builtin
                .signatures()
                .any(|s| s.parameter(index).is_none_or(|p| p.expectation != expected))
        {
            Expectation::Any
        } else {
            expected
        }
    }
    pub fn role(self, index: usize, name: Option<&str>) -> ArgumentRole {
        let expected = self
            .signature()
            .parameter(index)
            .map_or(Expectation::Any, |p| p.expectation);
        if expected == Expectation::Kind {
            return ArgumentRole::Kind;
        }
        if self.builtin == Builtin::Total && index > 0 {
            let literal = match (expected, name) {
                (Expectation::Recognition, Some(name)) => {
                    name.parse::<crate::recognition::Recognition>().is_ok()
                }
                (Expectation::Window, Some("week" | "month" | "year" | "ever")) => true,
                _ => false,
            };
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
    pub(crate) fn evaluated(self, first: Option<(crate::Sym, &str)>) -> CallPlan {
        let mut plan = self.plan(first.map(|(_, text)| text));
        if self == Self::Total
            && first.is_some_and(|(name, _)| name.namespace() == crate::Namespace::Purpose)
        {
            plan.overload = Selector::Ordinary;
        }
        plan
    }
    pub(crate) fn plan(self, first: Option<&str>) -> CallPlan {
        let overload = if self == Self::Total {
            match first {
                Some("in") => Selector::In,
                Some("out") => Selector::Out,
                Some("gain") => Selector::Gain,
                Some("week" | "month" | "year" | "ever") => Selector::Window,
                None => Selector::Deferred,
                _ => Selector::Ordinary,
            }
        } else {
            Selector::Ordinary
        };
        CallPlan {
            builtin: self,
            overload,
        }
    }
    /// Expected shape at an authored argument, including incomplete editor calls.
    /// Dynamic total selectors keep ambiguous operand positions unproven.
    pub fn expectation(self, first: Option<&str>, index: usize) -> Expectation {
        self.plan(first).authored().expectation(index)
    }
    pub fn signatures(self) -> impl Iterator<Item = Signature> {
        std::iter::once(self.signature()).chain(
            (self == Self::Total)
                .then_some([PHYSICAL_TOTAL, WINDOW_TOTAL])
                .into_iter()
                .flatten(),
        )
    }
    /// Signature selection shares the evaluator's overload selector. This also
    /// works for incomplete editor calls, before a full Program can be compiled.
    pub fn signature_index(self, first: Option<&str>) -> usize {
        self.plan(first).signature_index()
    }
}

const PHYSICAL_TOTAL: Signature = Signature {
    name: "total",
    label: "total(in | out, window = ever, kind = empty, recognition = accrual)",
    parameters: &[
        SignatureParameter::new("in | out", Expectation::Any, Cardinality::Required),
        SignatureParameter::new("window", Expectation::Window, Cardinality::Optional),
        SignatureParameter::new("kind", Expectation::Kind, Cardinality::Optional),
        SignatureParameter::new(
            "recognition",
            Expectation::Recognition,
            Cardinality::Optional,
        ),
    ],
    documentation: "Without a Kind, consolidate the subject boundary. With a Kind, count matching members' receipt/disposal volumes for the current owner, including internal transfers. Use written empty before an explicit fourth recognition policy. A known Kind literal precedes ordinary locals.",
};

const WINDOW_TOTAL: Signature = Signature {
    name: "total",
    label: "total(window = ever, recognition = accrual)",
    parameters: &[
        SignatureParameter::new("window", Expectation::Window, Cardinality::Optional),
        SignatureParameter::new(
            "recognition",
            Expectation::Recognition,
            Cardinality::Optional,
        ),
    ],
    documentation: "Sum the current legal purpose with an optional recognition policy.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardinality_preserves_the_actual_builtin_defaults_and_rest_operands() {
        use Builtin::*;
        for (builtin, first, min, max) in [
            (Abs, None, 1, 1),
            (Floor, None, 1, 1),
            (Ceil, None, 1, 1),
            (Min, None, 1, usize::MAX),
            (Max, None, 1, usize::MAX),
            (Date, None, 3, 3),
            (Value, None, 2, 2),
            (Total, Some("gain"), 0, 3),
            (Total, Some("in"), 1, 4),
            (Total, Some("year"), 0, 2),
            (Total, None, 0, 4),
            (Peak, None, 2, 2),
            (Low, None, 2, 2),
            (Days, None, 2, 2),
            (Stock, None, 2, 2),
            (Open, None, 1, 1),
            (Tally, None, 1, 2),
            (Progressive, None, 2, 2),
            (StraightLine, None, 4, 5),
        ] {
            for count in 0..=8 {
                assert_eq!(
                    builtin.plan(first).check_arity(count).is_ok(),
                    (min..=max).contains(&count),
                    "{builtin:?} {first:?} {count}"
                );
            }
        }
        assert_eq!(Min.signature().active_parameter(20), Some(1));
        assert_eq!(Value.signature().active_parameter(2), None);
    }

    #[test]
    fn authored_roles_do_not_infer_a_selector_or_turn_unit_hints_into_unit_lookup() {
        assert_eq!(
            Builtin::Value.expectation(Some("amount"), 1),
            Expectation::Unit
        );
        assert!(matches!(
            Builtin::Value.plan(None).role(1, Some("local_unit")),
            ArgumentRole::Expression
        ));
        assert_eq!(Builtin::Total.expectation(Some("in"), 2), Expectation::Kind);
        for first in [None, Some("self.direction"), Some("selection"), Some("if")] {
            assert_eq!(Builtin::Total.expectation(first, 2), Expectation::Any);
            assert!(Builtin::Total.plan(first).authored().check_arity(4).is_ok());
        }
        assert!(Builtin::Total.plan(Some("gain")).check_arity(4).is_err());
        assert!(Builtin::Total.plan(None).authored().check_arity(5).is_err());
    }

    #[test]
    fn native_contract_layouts_are_small_without_changing_expression_storage() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::size_of::<Signature>(), 64);
            assert_eq!(std::mem::size_of::<SignatureParameter>(), 24);
        }
        assert_eq!(std::mem::size_of::<CallPlan>(), 2);
    }
}

#[cfg(test)]
mod const_arity_tests;
