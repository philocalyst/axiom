//! The engine of Axiom v6 (DESIGN §1, §3): a book's flows as columns, balances as prefix sums, relief as rank
//! queries, and laws as stratified views over them. Generic over what an amount is (`axiom_core::Knowledge`), so the
//! books, a hole, an assumption range and a forecast's paths are one computation.

pub mod flows;
pub mod forecast;
pub mod laws;
pub mod positions;
pub mod relief;

pub use flows::{Admit, Flows, Modality, Place, Purpose, Row, Unit};
pub use laws::{Breach, Filter};
pub use positions::{Key, Positions};
pub use relief::{Lot, Lots, Open, Order, Position, Short, Slice, relieve_fifo};
