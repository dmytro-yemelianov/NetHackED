//! C's monster extensions of `mextra.h` for shops, temples and vaults: the shopkeeper
//! (`struct eshk`, :123), the temple priest (`struct epri`, :95) and the vault guard (`struct egd`, :77). C allocates each
//! with `neweshk`, `newepri` and `newegd` and frees it with `free_eshk`, `free_epri` and
//! `free_egd`; here the constructor is the allocator and the `Option` of
//! [`crate::MonState`] being `None` is the freed extension (only `free_epri` is a function).

use serde::{Deserialize, Serialize};

use crate::MCoord;

/// C `BILLSZ` (mextra.h:114): the most entries of a shopkeeper's bill.
pub const BILLSZ: usize = 200;

/// C `FCSIZ` (mextra.h:67): `ROWNO + COLNO`, the squares of a guard's fake corridor.
pub const FCSIZ: usize = 21 + 80;

/// C `d_level` (dungeon.h:9): a level of a dungeon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DLevel {
    /// `dnum`: the dungeon's number.
    pub dnum: i16,
    /// `dlevel`: the level's number in it.
    pub dlevel: i16,
}

/// C `struct bill_x` (mextra.h:116): one entry of a shopkeeper's bill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillX {
    /// `bo_id`: the `o_id` of the object.
    pub bo_id: u32,
    /// `useup`: the object is used up.
    pub useup: bool,
    /// `price`: per unit.
    pub price: i64,
    /// `bquan`: the amount used up.
    pub bquan: i64,
}

/// C `struct eshk` (mextra.h:123): a shopkeeper's extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eshk {
    pub parentmid: u32,
    /// Amount stolen by the most recent customer.
    pub robbed: i64,
    pub credit: i64,
    pub debit: i64,
    /// Shop gold picked up (part of the debit).
    pub loan: i64,
    /// The `rtype` of the shop's room.
    pub shoptype: i32,
    /// Index of the shop's room; set by `inshop`.
    pub shoproom: i8,
    pub following: bool,
    pub surcharge: bool,
    pub dismiss_kops: bool,
    /// The shopkeeper's usual position.
    pub shk: MCoord,
    /// The shop's door.
    pub shd: MCoord,
    pub shoplevel: DLevel,
    /// The entries of the bill in use: `billct` is its length (at most [`BILLSZ`]).
    pub bill: Vec<BillX>,
    pub break_seq: i64,
    pub seq_peaceful: bool,
    pub visitct: i32,
    pub customer: String,
    pub shknam: String,
    /// C `bill_p == (struct bill_x *) -1000` (shk.c:295, :776, read at :5001):
    /// the shopkeeper is out of his shop and his bill is left behind.
    pub bill_left: bool,
}

impl Eshk {
    // C: shknam.c neweshk
    pub fn neweshk(parentmid: u32) -> Box<Self> {
        Box::new(Self {
            parentmid,
            ..Self::default()
        })
    }

    /// C's `billct`.
    pub fn billct(&self) -> usize {
        self.bill.len()
    }
}

/// C `struct epri` (mextra.h:95): a temple priest's extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Epri {
    pub parentmid: u32,
    /// Alignment of the priest's shrine.
    pub shralign: i8,
    /// Index of the shrine's room.
    pub shroom: i8,
    pub shrpos: MCoord,
    pub shrlevel: DLevel,
    pub cheapskate_count: u32,
    pub intone_time: i64,
    pub enter_time: i64,
    pub hostile_time: i64,
    pub peaceful_time: i64,
}

impl Epri {
    // C: priest.c newepri
    pub fn newepri(parentmid: u32) -> Self {
        Self {
            parentmid,
            ..Self::default()
        }
    }
}

/// C `struct fakecorridor` (mextra.h:71): a square the guard's corridor made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FakeCorridor {
    pub fx: i16,
    pub fy: i16,
    /// `ftyp`: from `struct rm`'s `typ`.
    pub ftyp: i8,
    pub flags: u8,
}

/// C `struct egd` (mextra.h:77): a vault guard's extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Egd {
    pub parentmid: u32,
    /// `fcbeg`.
    pub fcbeg: i32,
    /// `fcend`: first unused position.
    pub fcend: i32,
    /// Room number of the vault.
    pub vroom: i32,
    /// Goal of the guard's walk.
    pub gdx: i16,
    pub gdy: i16,
    /// The guard's last position.
    pub ogx: i16,
    pub ogy: i16,
    /// The level the guard was made on.
    pub gdlevel: DLevel,
    /// Number of warnings to follow.
    pub warncnt: i8,
    /// Number of demands to drop gold.
    pub dropgoldcnt: i8,
    /// The guard has released the hero.
    pub gddone: bool,
    /// The guard saw the hero do something (2 bits).
    pub witness: u8,
    /// `fakecorr[FCSIZ]`.
    pub fakecorr: Vec<FakeCorridor>,
}

impl Egd {
    // C: vault.c newegd
    pub fn newegd(parentmid: u32) -> Box<Self> {
        Box::new(Self {
            parentmid,
            fakecorr: vec![FakeCorridor::default(); FCSIZ],
            ..Self::default()
        })
    }
}
