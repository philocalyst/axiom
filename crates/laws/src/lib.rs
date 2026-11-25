//! The tax laws of Axiom, written in the language itself and evaluated as stratified views (DESIGN §2.7).
//!
//! The systems the language ships (`us`, `us/ca`, `us/401k`, ...) are `.ax` documents whose `law` and `param` items
//! say what counts as income, what is capped and what is owed. This crate reads them from a [`Book`]'s sources,
//! checks them (every name resolved, every tally counted by someone, every param keyed as it was written), and
//! evaluates them in four strata over the flow columns:
//!
//! 1. **tallies**: each law that watches a flow admits the rows its leading conditions let through (a mask over the
//!    flow columns), and counts from them, each count in (owner, year, name) with the flow behind it kept as
//!    provenance; a law that watches a balance is asked at the end of each day the balance changed;
//! 2. **limits**: a `require` or `warn` over a running tally is broken at its first crossing, once per year, with a
//!    reading of what was counted against what is allowed;
//! 3. **days set for laws**: a `by` law on the day it names and an `each` law at the end of every month or year;
//! 4. **closings**: `each year closing 04-15` laws, arithmetic over the tallies in the order of what reads what, for
//!    the years whose closing day is on or before the `through` day the caller names. No clock is ever read.
//!
//! Stages 1 and 2 run in parallel. A law that reads no tally counts what its rows are, whatever any other law counts,
//! so such laws are asked apart; a law that reads a tally waits for the laws that count it. The laws are put in strata
//! when they are compiled (the `strata` module), the laws of a stratum are evaluated at once on every core, and what they
//! leave is put back in the order a single walk of the days would have left it, so that a limit's first crossing, a
//! closing's tallies and every diagnostic are the same on one thread as on sixteen.
//!
//! A law written under a place governs that place; one written in a kind governs every place of it, for the place's
//! owner, and what a member of a household counts is counted into the household's return too. The systems an entity
//! lives in govern it on the days its residences cover.
//!
//! An asset (`asset house : rental-home`) is bought in parts, the purchase and each improvement. A law that `consume`s
//! takes basis from each part at the end of each period, kept in the run and never written to the book, and a sale of
//! the asset (the receipts `of` it under `#sale`, less what it cost to sell under `#selling-cost`) is a gain, at the
//! basis that was left, for the laws that watch gains.
//!
//! A law that watches gains may `carry` a loss into the lots bought around the sale (`us/securities`: a wash sale). The
//! effect belongs inside the walk of a commodity's lots, so the run walks again the commodities such a law admits
//! (`Book::walk`), asking the law about each slice sold at a loss, and the laws that watch gains are asked about that
//! walk's gains, at their taxable amount. The carried basis is kept in the run and its [`Outcome`], never written to the
//! book.
//!
//! A law this version cannot evaluate, or one its owner would never be asked about, is an error, never dropped in silence.

mod assets;
mod compile;
mod depreciation;
mod eval;
mod held;
mod ir;
mod lower;
mod outcome;
mod params;
mod report;
mod resident;
mod run;
mod scan;
mod sourcing;
mod strata;
mod syntax;
mod tally;
mod value;
mod view;
mod words;

pub use assets::{Bought, Consumed, Part, PartKind, Realization, Sale};
pub use compile::compile;
pub use ir::{Declared, Governing, Law, LawId, Laws, Mode, Origin, Owner, Quantity, Resident, Stay, System, TallyId, Trigger, Var};
pub use outcome::{Closing, Outcome, Owed, Reading, Tallies, TallyTotal};
pub use params::Param;
pub use report::{limits_report, tax_report};
pub use run::evaluate;
pub use scan::Doc;
pub use sourcing::{Source, Sourcing};
pub use tally::{Count, count_text};
pub use words::{Function, Keyword, Occasion, StepWord, TriggerWord};
