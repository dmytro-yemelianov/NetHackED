//! The state of an object as far as the hero knows it: what `doname` would tell her.

use nethacked_types::Buc;
use serde::{Deserialize, Serialize};

/// Every field at its default tells nothing, never that a thing is not so.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenState {
    pub lit: bool,
    /// A candle that has burnt for a while.
    pub partly_used: bool,
    /// The candles on a candelabrum.
    pub candles: u8,
    /// C `oeroded` and `oeroded2`, with the words the material takes.
    pub wear: Vec<(SeenWear, u8)>,
    /// Known to be safe from that.
    pub proof: bool,
    pub greased: bool,
    pub poisoned: bool,
    pub diluted: bool,
    pub eaten: bool,
    pub buc: Option<Buc>,
    pub lock: Option<SeenLock>,
    pub trapped: bool,
    /// Known to hold nothing.
    pub empty: bool,
    /// How many of a stack; 0 for one, and for a stack she cannot count.
    pub count: u32,
    pub shop: Option<SeenShop>,
}

impl SeenState {
    /// Nothing to tell.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// The words of C's `add_erosion_words`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeenWear {
    Rusty,
    Burnt,
    Cracked,
    Corroded,
    Rotted,
}

/// A box's lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeenLock {
    Locked,
    Unlocked,
    Broken,
}

/// Where an object stands with a shopkeeper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeenShop {
    ForSale,
    Unpaid,
    NoCharge,
}
