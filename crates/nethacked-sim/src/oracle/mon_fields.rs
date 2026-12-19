//! The fields of a `mon` line that are one number of the engine's record
//! (C's `struct monst`, monst.h:96), each with its reader and writer, and
//! the fields the engine cannot hold.

use nethacked_arena::{ActorRecord, ActorSex, MApType, MSpeed};
use nethacked_types::MResist;

pub(super) type Get = fn(&ActorRecord) -> i64;
pub(super) type Set = fn(&mut ActorRecord, i64);

/// The fields of a `mon` line that are one number of the engine's record:
/// (name, get, set). A field written when not 0.
const INTS: [(&str, Get, Set); 49] = [
    ("mux", |a| a.mon.mux as i64, |a, v| a.mon.mux = v as i16),
    ("muy", |a| a.mon.muy as i64, |a, v| a.mon.muy = v as i16),
    ("mhp", |a| a.hp as i64, |a, v| a.hp = v.max(0) as u32),
    (
        "mhpmax",
        |a| a.max_hp as i64,
        |a, v| a.max_hp = v.max(0) as u32,
    ),
    (
        "m_lev",
        |a| a.level as i64,
        |a, v| a.level = v.max(0) as u32,
    ),
    (
        "movement",
        |a| a.movement as i64,
        |a, v| a.movement = v.max(0) as u32,
    ),
    (
        "mtame",
        |a| a.tameness as i64,
        |a, v| (a.tameness, a.is_tame) = (v as u32, v > 0),
    ),
    (
        "mpeaceful",
        |a| a.is_peaceful as i64,
        |a, v| a.is_peaceful = v != 0,
    ),
    ("malign", |a| a.malign as i64, |a, v| a.malign = v as i32),
    (
        "mcansee",
        |a| a.mon.mcansee as i64,
        |a, v| a.mon.mcansee = v != 0,
    ),
    (
        "mcanmove",
        |a| a.mon.mcanmove as i64,
        |a, v| a.mon.mcanmove = v != 0,
    ),
    (
        "mappearance",
        |a| a.mon.mappearance as i64,
        |a, v| a.mon.mappearance = v as u32,
    ),
    (
        "m_ap_type",
        |a| a.mon.m_ap_type as i64,
        |a, v| a.mon.m_ap_type = ap_type(v),
    ),
    (
        "mintrinsics",
        |a| a.mon.mintrinsics.0 as i64,
        |a, v| a.mon.mintrinsics = MResist(v as u16),
    ),
    (
        "mextrinsics",
        |a| a.mon.mextrinsics.0 as i64,
        |a, v| a.mon.mextrinsics = MResist(v as u16),
    ),
    (
        "seen_resistance",
        |a| a.mon.seen_resistance as i64,
        |a, v| a.mon.seen_resistance = v as u32,
    ),
    (
        "mspec_used",
        |a| a.mspec_used as i64,
        |a, v| a.mspec_used = v as u8,
    ),
    (
        "female",
        |a| (a.sex == Some(ActorSex::Female)) as i64,
        // C make_corpse: not female is male, unless the species is neuter
        |a, v| {
            a.sex = Some(if v != 0 {
                ActorSex::Female
            } else {
                ActorSex::Male
            })
        },
    ),
    (
        "minvis",
        |a| a.mon.minvis as i64,
        |a, v| a.mon.minvis = v != 0,
    ),
    (
        "invis_blkd",
        |a| a.mon.invis_blkd as i64,
        |a, v| a.mon.invis_blkd = v != 0,
    ),
    (
        "perminvis",
        |a| a.mon.perminvis as i64,
        |a, v| a.mon.perminvis = v != 0,
    ),
    (
        "mcan",
        |a| a.is_cancelled as i64,
        |a, v| a.is_cancelled = v != 0,
    ),
    (
        "mundetected",
        |a| a.mon.mundetected as i64,
        |a, v| a.mon.mundetected = v != 0,
    ),
    (
        "mspeed",
        |a| a.mon.mspeed as i64,
        |a, v| a.mon.mspeed = speed(v),
    ),
    (
        "permspeed",
        |a| a.mon.permspeed as i64,
        |a, v| a.mon.permspeed = speed(v),
    ),
    (
        "mrevived",
        |a| a.mon.mrevived as i64,
        |a, v| a.mon.mrevived = v != 0,
    ),
    (
        "mcloned",
        |a| a.mon.mcloned as i64,
        |a, v| a.mon.mcloned = v != 0,
    ),
    (
        "mavenge",
        |a| a.mon.mavenge as i64,
        |a, v| a.mon.mavenge = v != 0,
    ),
    (
        "mflee",
        |a| a.is_fleeing as i64,
        |a, v| a.is_fleeing = v != 0,
    ),
    (
        "mfleetim",
        |a| a.mon.mfleetim as i64,
        |a, v| a.mon.mfleetim = v as u8,
    ),
    (
        "msleeping",
        |a| a.mon.msleeping as i64,
        |a, v| a.mon.msleeping = v != 0,
    ),
    (
        "mblinded",
        |a| a.mon.mblinded as i64,
        |a, v| a.mon.mblinded = v as u8,
    ),
    ("mstun", |a| a.mon.mstun as i64, |a, v| a.mon.mstun = v != 0),
    (
        "mfrozen",
        |a| a.mon.mfrozen as i64,
        |a, v| a.mon.mfrozen = v as u8,
    ),
    ("mconf", |a| a.mon.mconf as i64, |a, v| a.mon.mconf = v != 0),
    (
        "mtrapped",
        |a| a.mon.mtrapped as i64,
        |a, v| a.mon.mtrapped = v != 0,
    ),
    ("isshk", |a| a.mon.isshk as i64, |a, v| a.mon.isshk = v != 0),
    (
        "isminion",
        |a| a.mon.isminion as i64,
        |a, v| a.mon.isminion = v != 0,
    ),
    ("isgd", |a| a.mon.isgd as i64, |a, v| a.mon.isgd = v != 0),
    (
        "ispriest",
        |a| a.mon.ispriest as i64,
        |a, v| a.mon.ispriest = v != 0,
    ),
    ("iswiz", |a| a.mon.iswiz as i64, |a, v| a.mon.iswiz = v != 0),
    (
        "meverseen",
        |a| a.mon.meverseen as i64,
        |a, v| a.mon.meverseen = v != 0,
    ),
    (
        "mspotted",
        |a| a.mon.mspotted as i64,
        |a, v| a.mon.mspotted = v != 0,
    ),
    (
        "mwandexp",
        |a| a.mon.mwandexp as i64,
        |a, v| a.mon.mwandexp = v != 0,
    ),
    (
        "mgenmklev",
        |a| a.mon.mgenmklev as i64,
        |a, v| a.mon.mgenmklev = v != 0,
    ),
    (
        "mstrategy",
        |a| a.mon.mstrategy as i64,
        |a, v| a.mon.mstrategy = v as u32,
    ),
    ("mtrapseen", |a| a.mon.mtrapseen, |a, v| a.mon.mtrapseen = v),
    ("mlstmv", |a| a.mon.mlstmv, |a, v| a.mon.mlstmv = v),
    ("mstate", |a| a.mon.mstate, |a, v| a.mon.mstate = v),
];

/// More numbers of the record (the table above is at its length).
const INTS2: [(&str, Get, Set); 4] = [
    ("migflags", |a| a.mon.migflags, |a, v| a.mon.migflags = v),
    (
        "misc_worn_check",
        |a| a.mon.misc_worn_check as i64,
        |a, v| a.mon.misc_worn_check = v as u32,
    ),
    (
        "weapon_check",
        |a| a.mon.weapon_check as i64,
        |a, v| a.mon.weapon_check = v as u8,
    ),
    (
        "meating",
        |a| a.mon.meating as i64,
        |a, v| a.mon.meating = v as i32,
    ),
];

/// Fields the engine has no place for: neither applied nor compared, and
/// every report names them. Each has a note: who needs it and what is lacking.
pub const SKIPPED_MON_FIELDS: [&str; 8] = [
    // C `mburied`: nobody reads it in the files of M5a; engine: mon_state.rs
    // leaves it out for M6 (buried monsters)
    "mburied",
    // C `mleashed`: dog_move dogmove.c:1093,:1199 (P2), mon_arrive dog.c:436 (P);
    // engine: mon_state.rs leaves it out for M7 (leashes)
    "mleashed",
    // C `wormno`: makemon makemon.c:1405 (C1 must add the segments), mon_arrive
    // dog.c:436, mm_displacement mon.c:2467; engine: M5b (long worms)
    "wormno",
    // C `mtemplit`: nothing in the C files of M5a reads it; light sources of monsters, M6
    "mtemplit",
    // C `mextra->epri`: set_malign makemon.c:2328 (C1), score_targ dogmove.c:756 (P2);
    // engine: `ispriest` only, no temple data: M5c (priests)
    "epri",
    // C `mextra->eshk`: losedogs dog.c:330, logdeadmon mon.c:3026; engine: `isshk`
    // only, shop data is in `billing`: M5c (shops)
    "eshk",
    // C `mextra->emin`: makemon makemon.c:1420 and m_initweap :339 (C1/C3), set_malign
    // makemon.c:2330, score_targ dogmove.c:754, clone_mon :922; engine: `isminion` only: M5c
    "emin",
    // O7: a long worm's tail squares and growth time (`wtail`): worm.c wtails, wgrowtime;
    // X2 reads it
    "wtail",
];

/// The fields that are not one number: handled by name.
pub(super) const SPECIAL: [&str; 12] = [
    "offlevel",
    "mnum",
    "species",
    "cham",
    "x",
    "y",
    "mtrack",
    "mgoal",
    "mw",
    "mgivenname",
    "mcorpsenm",
    "edog",
];

fn ap_type(v: i64) -> MApType {
    match v & 7 {
        1 => MApType::Furniture,
        2 => MApType::Object,
        3 => MApType::Monster,
        _ => MApType::Nothing,
    }
}

fn speed(v: i64) -> MSpeed {
    match v {
        1 => MSpeed::Slow,
        2 => MSpeed::Fast,
        _ => MSpeed::Normal,
    }
}

pub(super) fn all_ints() -> impl Iterator<Item = &'static (&'static str, Get, Set)> {
    INTS.iter().chain(INTS2.iter())
}

pub(super) fn known(key: &str) -> bool {
    all_ints().any(|f| f.0 == key)
        || SPECIAL.contains(&key)
        || SKIPPED_MON_FIELDS.contains(&key)
        || key == "minvent"
}
