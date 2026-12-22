//! The part of C's `struct monst` (monst.h:96) that [`crate::ActorRecord`] lacks,
//! and the birth number that gives the monsters of a level C's order (`fmon`).
//!
//! The record already has `movement`, `tameness`, `is_peaceful`, `is_fleeing`,
//! `is_cancelled`, `mspec_used`, `malign` and `sex`: they are not copied here.
//! Left out on purpose: `mleashed` (M7), `mburied` (`bury_monst`, which C never calls),
//! `mtemplit` and `mspare1` (not needed); `mnum` is the species.
//! A default `MonState` is not written to a save. The birth number of a new
//! monster is one more than the highest of the level ([`spawn_newest`]), so
//! no counter is saved.

#[path = "mon_ext.rs"]
mod mon_ext;
pub use mon_ext::*; // the shopkeeper's, priest's and guard's extensions

use nethacked_types::{ActorId, ItemId, MResist};
use serde::{Deserialize, Serialize};

use crate::{ActorRecord, ActorSpecies, ActorStorage};

/// A square as C's `coord` or `mux`, `muy` keep it: signed, so that "none" is
/// representable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MCoord {
    pub x: i16,
    pub y: i16,
}

/// C `m_ap_types` (monst.h:55): what `mappearance` describes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MApType {
    /// `M_AP_NOTHING`: the monster appears as itself.
    #[default]
    Nothing,
    /// `M_AP_FURNITURE`: stairs, a door, an altar, ...
    Furniture,
    /// `M_AP_OBJECT`: an object.
    Object,
    /// `M_AP_MONSTER`: a monster.
    Monster,
}

/// C `MON_DETACH` (monst.h:60): a bit of `mstate`, set when `m_detach` has
/// run for the monster.
pub const MON_DETACH: i64 = 0x02;

/// C `mspeed` and `permspeed` (monst.h:225): `0`, `MSLOW`, `MFAST`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MSpeed {
    #[default]
    Normal,
    /// `MSLOW`.
    Slow,
    /// `MFAST`.
    Fast,
}

/// C `struct edog` (mextra.h:172): a pet's extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edog {
    /// `parentmid`: the `m_id` of the monster it belongs to.
    pub parentmid: u32,
    /// `droptime`: the moment the dog dropped an object.
    pub droptime: i64,
    /// `dropdist`: the distance of the dropped object from the hero.
    pub dropdist: u32,
    /// `apport`: the amount of training.
    pub apport: i32,
    /// `whistletime`: the last time the hero whistled.
    pub whistletime: i64,
    /// `hungrytime`: when it gets hungry.
    pub hungrytime: i64,
    /// `ogoal`: the previous goal.
    pub ogoal: MCoord,
    /// `abuse`: the abuses of this pet.
    pub abuse: i32,
    /// `revivals`: the count of its deaths.
    pub revivals: i32,
    /// `mhpmax_penalty`: the points taken from its maximum while starving.
    pub mhpmax_penalty: i32,
    /// `killed_by_u`: the hero tried to kill it.
    pub killed_by_u: bool,
}

/// C `struct emin` (mextra.h:151): a minion's extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Emin {
    /// `parentmid`: the `m_id` of the monster it belongs to.
    pub parentmid: u32,
    /// `min_align`: the alignment of the minion (the god it serves).
    pub min_align: i8,
    /// `renegade`: a hostile co-aligned priest or Angel.
    pub renegade: bool,
}

/// What C's `struct monst` keeps and the record lacks (see the module head).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonState {
    /// The birth number: a higher number is newer, so nearer the head of C's
    /// `fmon`. Only [`crate::EntityArena::spawn_actor`] sets it; 0 is an old or
    /// hand-made record.
    pub birth: u64,
    /// C `m_id`.
    pub m_id: u32,
    /// C `cham`: the shapeshifter's own species while it wears another shape.
    pub cham: Option<ActorSpecies>,
    /// C `mux`, `muy`: where the monster thinks the hero is.
    pub mux: i16,
    pub muy: i16,
    /// C `mtrack`: the last four squares it stood on (`MTSZ`).
    pub mtrack: [MCoord; 4],
    /// C `mappearance`, described by `m_ap_type`.
    pub mappearance: u32,
    /// C `m_ap_type` (without the flag bits).
    pub m_ap_type: MApType,
    /// C `M_AP_F_DKNOWN` of `m_ap_type` (monst.h:70): the hero has seen the object it poses as
    /// up close.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub m_ap_dknown: bool,
    /// C `mintrinsics`: resistances it has gained.
    pub mintrinsics: MResist,
    /// C `mextrinsics`: resistances its worn items give.
    pub mextrinsics: MResist,
    /// C `seen_resistance`: `M_SEEN_*` (monst.h:78), what it saw the hero resist.
    pub seen_resistance: u32,
    /// C `minvis`: currently invisible.
    pub minvis: bool,
    /// C `invis_blkd`: invisibility blocked.
    pub invis_blkd: bool,
    /// C `perminvis`: intrinsic `minvis`.
    pub perminvis: bool,
    /// C `mundetected`: hiding.
    pub mundetected: bool,
    /// C `mcansee`: not blind.
    pub mcansee: bool,
    /// C `mblinded`: turns of temporary blindness.
    pub mblinded: u8,
    /// C `mspeed`: current speed.
    pub mspeed: MSpeed,
    /// C `permspeed`: intrinsic speed.
    pub permspeed: MSpeed,
    /// C `mrevived`.
    pub mrevived: bool,
    /// C `mcloned`.
    pub mcloned: bool,
    /// C `mavenge`: did something to deserve retaliation.
    pub mavenge: bool,
    /// C `mfleetim`: timeout of `mflee` (the record's `is_fleeing`).
    pub mfleetim: u8,
    /// C `msleeping`: asleep until woken.
    pub msleeping: bool,
    /// C `mstun`.
    pub mstun: bool,
    /// C `mfrozen`: turns of paralysis.
    pub mfrozen: u8,
    /// C `mcanmove`: false while paralysed.
    pub mcanmove: bool,
    /// C `mconf`.
    pub mconf: bool,
    /// C `mtrapped`: in a pit, web or bear trap.
    pub mtrapped: bool,
    /// C `isshk`.
    pub isshk: bool,
    /// C `isminion`.
    pub isminion: bool,
    /// C `isgd`.
    pub isgd: bool,
    /// C `ispriest`.
    pub ispriest: bool,
    /// C `iswiz`.
    pub iswiz: bool,
    /// C `meverseen`.
    pub meverseen: bool,
    /// C `mspotted`.
    pub mspotted: bool,
    /// C `mwandexp`.
    pub mwandexp: bool,
    /// C `mgenmklev`: made by the level generation.
    pub mgenmklev: bool,
    /// C `mstrategy` (`STRAT_*`).
    pub mstrategy: u32,
    /// C `mgoal`.
    pub mgoal: MCoord,
    /// C `mtrapseen`: bitmap of the traps it has been caught in.
    pub mtrapseen: i64,
    /// C `mlstmv`: for catching up with lost time.
    pub mlstmv: i64,
    /// C `mstate`.
    pub mstate: i64,
    /// C `migflags`.
    pub migflags: i64,
    /// C `mw`: the weapon in its hand.
    pub mw: Option<ItemId>,
    /// C `misc_worn_check`: the bits of `WornMask` of what it wears.
    pub misc_worn_check: u32,
    /// C `weapon_check` (`wpn_chk_flags`).
    pub weapon_check: u8,
    /// C `meating`: eating timeout.
    pub meating: i32,
    /// C `MGIVENNAME`: the name the hero gave it.
    pub mgivenname: Option<String>,
    /// C `MCORPSENM`: a species, a fruit or an altar mask (makemon.c:2528).
    pub mcorpsenm: Option<i32>,
    /// C `EDOG`: a pet's extension.
    pub edog: Option<Edog>,
    /// C `wormno`: the slot of a long worm in `wheads`, `wtails` (1..`MAX_NUM_WORMS`), 0 for none.
    pub wormno: u8,
    /// C `EMIN`: a minion's extension.
    pub emin: Option<Emin>,
    /// C `ESHK`: a shopkeeper's extension (`MmFlags::ESHK` and `neweshk` set it).
    pub eshk: Option<Box<Eshk>>,
    /// C `EPRI`: a temple priest's extension.
    pub epri: Option<Epri>,
    /// C `EGD`: a vault guard's extension.
    pub egd: Option<Box<Egd>>,
}

/// A monster of which nothing is set: it sees and it can move.
const BLANK: MonState = MonState {
    birth: 0,
    m_id: 0,
    cham: None,
    mux: 0,
    muy: 0,
    mtrack: [MCoord { x: 0, y: 0 }; 4],
    mappearance: 0,
    m_ap_type: MApType::Nothing,
    m_ap_dknown: false,
    mintrinsics: MResist(0),
    mextrinsics: MResist(0),
    seen_resistance: 0,
    minvis: false,
    invis_blkd: false,
    perminvis: false,
    mundetected: false,
    mcansee: true,
    mblinded: 0,
    mspeed: MSpeed::Normal,
    permspeed: MSpeed::Normal,
    mrevived: false,
    mcloned: false,
    mavenge: false,
    mfleetim: 0,
    msleeping: false,
    mstun: false,
    mfrozen: 0,
    mcanmove: true,
    mconf: false,
    mtrapped: false,
    isshk: false,
    isminion: false,
    isgd: false,
    ispriest: false,
    iswiz: false,
    meverseen: false,
    mspotted: false,
    mwandexp: false,
    mgenmklev: false,
    mstrategy: 0,
    mgoal: MCoord { x: 0, y: 0 },
    mtrapseen: 0,
    mlstmv: 0,
    mstate: 0,
    migflags: 0,
    mw: None,
    misc_worn_check: 0,
    weapon_check: 0,
    meating: 0,
    mgivenname: None,
    mcorpsenm: None,
    edog: None,
    wormno: 0,
    emin: None,
    eshk: None,
    epri: None,
    egd: None,
};

impl Default for MonState {
    fn default() -> Self {
        BLANK
    }
}

impl MonState {
    // C: makemon.c newmextra (no extension is held: every `Option` is `None`)
    pub fn newmextra() -> Self {
        Self::default()
    }

    /// It poses as `look` of the kind `shape`; what C's assignment of `m_ap_type` does, the
    /// flag `M_AP_F_DKNOWN` goes with the old pose.
    pub fn pose(&mut self, shape: MApType, look: u32) {
        (self.m_ap_type, self.mappearance, self.m_ap_dknown) = (shape, look, false);
    }

    // C: makemon.c init_mextra
    pub fn init_mextra(&mut self) {
        self.mgivenname = None;
        self.egd = None;
        self.epri = None;
        self.eshk = None;
        self.emin = None;
        self.edog = None;
        self.mcorpsenm = None; // NON_PM
    }

    // C: mon.c copy_mextra (the name, then egd, epri, eshk, emin, edog and mcorpsenm)
    pub fn copy_mextra(&mut self, src: &MonState) {
        self.mgivenname = src.mgivenname.clone();
        self.egd = src.egd.clone();
        self.epri = src.epri.clone();
        self.eshk = src.eshk.clone();
        self.emin = src.emin.clone();
        self.edog = src.edog.clone();
        self.mcorpsenm = src.mcorpsenm;
    }

    // C: makemon.c newmcorpsenm
    pub fn newmcorpsenm(&mut self) {
        self.mcorpsenm = None; // NON_PM
    }

    // C: shknam.c free_eshk
    pub fn free_eshk(&mut self) {
        self.eshk = None;
    }

    // C: priest.c free_epri
    pub fn free_epri(&mut self) {
        self.epri = None;
    }

    // C: vault.c free_egd
    pub fn free_egd(&mut self) {
        self.egd = None;
    }

    // C: mon.c dealloc_monst (the extension goes with the value)
    pub fn dealloc_monst(self) {}

    /// Whether this is the default state (the wire omits it).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// C `fmon`: the actors of the arena, the newest birth first. Equal numbers
/// (old or hand-made records, birth 0) keep the later slot first. The dead and
/// the hero are in it; the caller filters.
// C: mon.c fmon (the chain `makemon` puts a new monster at the head of)
pub fn fmon_order(actors: &ActorStorage) -> Vec<ActorId> {
    let mut ids: Vec<ActorId> = actors.iter().map(|(id, _)| id).collect();
    ids.reverse();
    ids.sort_by_key(|id| std::cmp::Reverse(actors[*id].mon.birth));
    ids
}

/// Insert an actor with the next birth number: one more than the newest living
/// record's, so it is the newest, at the head of C's `fmon`. A record that is
/// freed leaves its number free again, which cannot disturb the order of the
/// others.
// C: makemon.c makemon (`mtmp->nmon = fmon; fmon = mtmp`)
pub fn spawn_newest(actors: &mut ActorStorage, mut actor: ActorRecord) -> ActorId {
    let newest = actors.iter().map(|(_, a)| a.mon.birth).max().unwrap_or(0);
    actor.mon.birth = newest + 1;
    actors.insert(actor)
}
