//! Pure economic model, deterministic evaluation, and immutable editor snapshots.
//! Hosts supply bytes and persist changes. No filesystem, clock, network or UI is
//! reachable from this crate; the same book runs natively and in a browser.
mod addresses;
mod against;
pub mod allocation;
pub mod budget;
pub mod compile;
pub mod depreciation;
pub mod dimension;
pub mod editor;
pub mod expr;
pub mod flow;
pub mod forecast;
pub mod governance;
pub mod inference;
pub mod journal;
pub mod ledger;
mod lexical;
mod linear;
pub mod model;
pub mod modules;
pub mod ownership;
pub mod pattern;
mod placement;
mod purpose;
pub use against::Against;
pub use purpose::{PurposeFrom, Purposed};
pub mod provenance;
pub mod query;
pub mod recognition;
mod references;
pub mod rename;
pub mod scalar;
pub mod schedule;
pub mod schema;
pub mod session;
pub mod temporal;
mod valuation;
mod watch;
pub use axiom_syntax::{Edit, Span};
pub use compile::compile;
pub use ledger::{Run, evaluate};
pub use lexical::{ScopeView, ScopedBinding};
pub use model::*;
pub use provenance::{EventId, PartId, RuleStepId};
pub use scalar::{Day, Money, Quantity};
pub use session::{Session, Snapshot};

pub(crate) fn map<'a, T: Sync, R: Send>(
    items: &'a [T],
    f: impl Fn(&'a T) -> R + Sync + Send,
) -> Vec<R> {
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        items.par_iter().map(f).collect()
    }
    #[cfg(not(feature = "parallel"))]
    {
        items.iter().map(f).collect()
    }
}
