//! The shopkeepers' names and the texts of the level's sounds, read from C (shknam.c, sounds.c, priest.c).
//!
//! Each array is as C has it, in C's order and with C's prefix characters kept (`-`, `_`, `+`, `|`
//! and `=` say a name's gender and kind, shknam.c:21): the shopkeeper's creation reads them.

pub use crate::monster_tables::SHTYPES;

include!("generated/shop_tables.rs");
