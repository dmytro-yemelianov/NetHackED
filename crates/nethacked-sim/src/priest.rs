//! Temples and priests (priest.c): cards T1 and L3's `make`.

mod enter;
mod make;
mod name;
mod query;
mod talk;
mod temple;
pub(crate) use query::amask2align;
pub(crate) use temple::forget_temple_times;
mod wrath;

pub use talk::PriestAsk;
