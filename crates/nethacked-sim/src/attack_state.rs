//! C's globals of the monsters' attacks, kept as one record of the world (X1).
//! Each is a field of C's `decl.h`, `context.h` or `flag.h`, named as there.

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::{AttackType, Coord};
use serde::{Deserialize, Serialize};

/// C `iflags.last_msg` values (flag.h:531): what the last message was about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlnMsg {
    /// `PLNMSG_UNKNOWN`.
    #[default]
    Unknown,
    /// `PLNMSG_ONE_ITEM_HERE`.
    OneItemHere,
    /// `PLNMSG_TOWER_OF_FLAME`.
    TowerOfFlame,
    /// `PLNMSG_CAUGHT_IN_EXPLOSION`.
    CaughtInExplosion,
    /// `PLNMSG_ENVELOPED_IN_GAS`.
    EnvelopedInGas,
    /// `PLNMSG_OBJ_GLOWS`.
    ObjGlows,
    /// `PLNMSG_OBJNAM_ONLY`.
    ObjnamOnly,
    /// `PLNMSG_OK_DONT_DIE`.
    OkDontDie,
    /// `PLNMSG_BACK_ON_GROUND`.
    BackOnGround,
    /// `PLNMSG_GROWL`.
    Growl,
    /// `PLNMSG_HIDE_UNDER`.
    HideUnder,
    /// `PLNMSG_MON_TAKES_OFF_ITEM`.
    MonTakesOffItem,
    /// `PLNMSG_enum`: no message since it was set (muse.c:887).
    Enum,
}

/// Where an attack sits, as C's pointer into `mattk[]` names it: the form
/// whose attacks hold it (an index into the ruleset's monsters) and its slot.
/// After a change of form, the new form's slot is never the one after the
/// last (mhitu.c:73-80).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackSlot {
    /// The form, a `Mndx`.
    pub form: usize,
    /// The index into that form's attacks.
    pub slot: usize,
}

/// C `struct musable` (hack.h:670), the `gm.m` of decl.h:634: what a monster
/// found to use. A `has_*` of 0 is no capability; otherwise a `MUSE_*` value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Musable {
    /// `offensive`.
    pub offensive: Option<ItemId>,
    /// `defensive`.
    pub defensive: Option<ItemId>,
    /// `misc`.
    pub misc: Option<ItemId>,
    /// `has_offense`.
    pub has_offense: i32,
    /// `has_defense`.
    pub has_defense: i32,
    /// `has_misc`.
    pub has_misc: i32,
}

/// C `struct multishot` (hack.h:664), the `gm.m_shot` of decl.h:597.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiShot {
    /// `n`: the number of shots.
    pub n: i32,
    /// `i`: the index of the current one.
    pub i: i32,
    /// `o`: the object type (`otyp`) of the missile.
    pub o: i16,
    /// `s`: shot (true) or thrown.
    pub s: bool,
}

/// The globals of C that `mattacku`, `mattackm`, `m_throw`, `castmu` and their callees share.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AttackGlobals {
    /// C `gm.mhitu_dieroll` (decl.h:613): the to-hit roll of the attack in progress.
    pub mhitu_dieroll: i32,
    /// C `gm.m_using` (decl.h:633): a monster uses an item, so `mondied` is used instead of `killed`.
    pub m_using: bool,
    /// C `gm.mtarget` (decl.h:629): the monster being shot by another monster.
    pub mtarget: Option<ActorId>,
    /// C `gm.marcher` (decl.h:630): the monster that is shooting.
    pub marcher: Option<ActorId>,
    /// C `gm.mesg_given` (decl.h:628): `m_throw` or `thitu` gave its "miss" message (0 or 1).
    pub mesg_given: i32,
    /// C `gm.mswallower` (decl.h:610): a gas spore's swallower, for its explosion.
    pub mswallower: Option<ActorId>,
    /// C `gl.last_hider` (decl.h:545): the `m_id` of a hides-under monster seen going into hiding.
    pub last_hider: u32,
    /// C `gm.mkcorpstat_norevive` (decl.h:625): the corpse about to be made does not revive (trolls).
    pub mkcorpstat_norevive: bool,
    /// C `stealoid` (decl.h:913): the `o_id` of the object to be stolen.
    pub stealoid: u32,
    /// C `stealmid` (decl.h:914): the `m_id` of the monster doing the stealing.
    pub stealmid: u32,
    /// C `svc.context.no_of_wizards` (context.h:145): 0, 1 or 2 (the Wizard and his shadow).
    pub no_of_wizards: u32,
    /// C `svc.context.mon_moving` (context.h:165): it is the monsters' turn to move.
    pub mon_moving: bool,
    /// C `in_tele_trap` (teleport.c:1497): the hero is being sent by a teleportation trap.
    pub in_tele_trap: bool,
    /// C `svc.context.made_amulet` (context.h:164): the Amulet of Yendor has been made.
    pub made_amulet: bool,
    /// C `iflags.last_msg` (flag.h:282), kept across commands.
    pub last_msg: PlnMsg,
    /// The line that set `last_msg`: any other line said after it clears the
    /// flag, as C's `pline` does (pline.c:281). `None` with no flag.
    pub last_msg_line: Option<String>,
    /// C `gh.hitmsg_mid` (decl.h:457): the `m_id` of the monster whose hit `hitmsg` last told.
    pub hitmsg_mid: u32,
    /// C `gh.hitmsg_prev` (decl.h:458), a pointer into the monster's attacks: its form and slot, and its `aatyp`.
    pub hitmsg_prev: Option<(AttackSlot, AttackType)>,
    /// C `mattk` as `mattacku` hands it on (mhitu.c:786): the form and slot of
    /// the attack under way, `None` for the copy `getmattk` makes or outside
    /// `mattacku`. `hitmsg` reads it when its caller passes no slot.
    pub hitmsg_cur: Option<AttackSlot>,
    /// C `gv.vis` (decl.h:1000): set by `mattackm` (mhitm.c:358), read by `mhitm_mgc_atk_negated`.
    pub vis: bool,
    /// C `gs.skipdrin` (decl.h:876): a mind flayer against a headless target.
    pub skipdrin: bool,
    /// C `gn.notonhead` (decl.h:681): the target was hit on its tail (long worms).
    pub notonhead: bool,
    /// C `gz.zombify` (decl.h:1095): the monster killed is to rise as a zombie.
    pub zombify: bool,
    /// C `gs.stoned` (decl.h:850): done to monsters hit by `c`.
    pub stoned: bool,
    /// C `gc.corpsenm_digested` (decl.h:297): the monster type being digested, set by `gulpum`.
    /// It starts at `NON_PM` (decl.c:285), which is `None`, and `Finish_digestion` resets it there.
    pub corpsenm_digested: Option<crate::mkobj::species::Mndx>,
    /// C `gf.far_noise` (decl.h:382): the noise of a fight out of sight.
    pub far_noise: bool,
    /// C `gn.noisetime` (decl.h:671): when that noise was made.
    pub noisetime: i64,
    /// C `gb.buzzer` (decl.h:215): the zapper, caster or breather who starts `buzz()`.
    pub buzzer: Option<ActorId>,
    /// C `gc.current_wand` (decl.h:246): the wand being zapped or applied.
    pub current_wand: Option<ItemId>,
    /// C `gz.zap_oseen` (decl.h:1098): the zap was seen, for wands that use `mbhitm`.
    pub zap_oseen: bool,
    /// C `gt.trapx` (decl.h:945): the trap square a monster flees to (`coordxy`).
    pub trapx: i16,
    /// C `gt.trapy` (decl.h:945).
    pub trapy: i16,
    /// C `gt.tbx` (decl.h:928): `m_throw`'s target x (`schar`).
    pub tbx: i8,
    /// C `gt.tby` (decl.h:928): `m_throw`'s target y (`schar`).
    pub tby: i8,
    /// C `gw.were_changes` (decl.h:1050): how many times a were creature changed.
    pub were_changes: i64,
    /// C `gb.bhitpos` (decl.h:196): where a throw, zap or attack hits or stops. `throw.rs`'s
    /// `Shot.bhitpos` is the hero throw's own copy; the attacks of monsters set this one.
    pub bhitpos: Option<Coord>,
    /// C `gt.thrownobj` (decl.h:931): the object in flight due to throwing.
    pub thrownobj: Option<ItemId>,
    /// C `gk.kickedobj` (decl.h:510): the object in flight due to kicking.
    pub kickedobj: Option<ItemId>,
    /// C `gm.m` (decl.h:634).
    pub muse: Musable,
    /// C `gm.m_shot` (decl.h:597).
    pub m_shot: MultiShot,
    /// C `mon_currwep`, a file-static of mhitu.c (mhitu.c:9): `mattacku` clears it before each attack slot (mhitu.c:785) and sets it to the wielded weapon for `AT_WEAP` (mhitu.c:901); `passiveum` drains it (mhitu.c:2509-2512).
    pub mon_currwep: Option<ItemId>,
    /// C `do_not_annoy`, a static of `return_from_mtoss` (mthrowu.c:883): the
    /// turn of the last "returns to its hand" line, said once in 500 moves.
    /// Not saved: a restore starts a new process, where C's static is 0.
    #[serde(skip)]
    pub do_not_annoy: i64,
    /// C's monster left in the chain but off the map, which `m_at` skips: the defender `gulpmm` took in, whose square its engulfer holds (mhitm.c:898-905); a dying one put back on its square becomes the engulfer (mhitm.c:1075-1079).
    pub off_map: Option<ActorId>,
}

impl AttackGlobals {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
