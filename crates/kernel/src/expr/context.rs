//! Contextual names have one policy for evaluation and source binding.
use crate::model::Trigger;

#[derive(Clone, Copy, Debug)]
pub(crate) enum EvaluationSite {
    Law(Trigger),
    OrdinarySource,
    Deadline,
    Budget,
    CallerDependentTerm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Availability {
    Available,
    Unavailable,
    CallerDependent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ContextName {
    Amount,
    Gain,
    Basis,
    Proceeds,
    Held,
    Remaining,
    From,
    To,
    Subject,
    Owner,
    Purpose,
    Date,
    Year,
    Balance,
    Month,
    Payee,
    Flow,
    Description,
}
impl ContextName {
    pub(crate) fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "amount" => Self::Amount,
            "gain" => Self::Gain,
            "basis" => Self::Basis,
            "proceeds" => Self::Proceeds,
            "held" => Self::Held,
            "remaining" => Self::Remaining,
            "from" => Self::From,
            "to" => Self::To,
            "self" => Self::Subject,
            "owner" => Self::Owner,
            "purpose" => Self::Purpose,
            "date" | "day" | "today" => Self::Date,
            "year" => Self::Year,
            "balance" => Self::Balance,
            "month" => Self::Month,
            "payee" => Self::Payee,
            "flow" => Self::Flow,
            "description" => Self::Description,
            _ => return None,
        })
    }
    pub(crate) fn availability(self, site: EvaluationSite) -> Availability {
        use EvaluationSite::*;
        if matches!(site, CallerDependentTerm) {
            return Availability::CallerDependent;
        }
        let available = match self {
            Self::Subject | Self::Owner => true,
            Self::Date | Self::Year | Self::Month => !matches!(site, Deadline),
            Self::Amount
            | Self::From
            | Self::To
            | Self::Purpose
            | Self::Flow
            | Self::Description => matches!(
                site,
                OrdinarySource
                    | Law(Trigger::In
                        | Trigger::Out
                        | Trigger::Gain
                        | Trigger::Spend
                        | Trigger::Post)
            ),
            Self::Payee => matches!(
                site,
                OrdinarySource | Law(Trigger::In | Trigger::Out | Trigger::Spend | Trigger::Post)
            ),
            Self::Gain | Self::Basis | Self::Proceeds | Self::Held => {
                matches!(site, Law(Trigger::Gain))
            }
            Self::Balance => matches!(site, Law(Trigger::Always)),
            Self::Remaining => matches!(
                site,
                Law(Trigger::Spend
                    | Trigger::Month
                    | Trigger::Year
                    | Trigger::Date(_)
                    | Trigger::By(_))
            ),
        };
        if available {
            Availability::Available
        } else {
            Availability::Unavailable
        }
    }
}
