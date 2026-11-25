//! The vocabulary of Axiom v6: calendar days, exact quantities and ratios, the knowledge algebra the engine is
//! generic over, typed ids and pre-ordered trees, narrowing over finite types, and exact division of totals.
//!
//! Nothing here reads a clock, a file or the network: a day is always given.

pub mod day;
pub mod id;
pub mod knowledge;
pub mod narrow;
pub mod par;
pub mod qty;
pub mod schedule;
pub mod spread;
pub mod tree;

pub use day::{Day, Span};
pub use id::{Arena, Id, Run};
pub use knowledge::{Interval, Knowledge, Lanes, Maybe};
pub use narrow::{Bits, Cascade, Narrowed, Step};
pub use qty::{AmountError, Qty, Ratio};
pub use schedule::{Every, On, Schedule};
pub use tree::Tree;
