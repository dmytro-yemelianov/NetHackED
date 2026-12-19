//! C's globals of the monsters' attacks, kept as one record of the world (X1).
//! Each is a field of C's `decl.h`, `context.h` or `flag.h`, named as there.

use nethacked_arena::{ActorId, ItemId};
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
    /// C `svc.context.made_amulet` (context.h:164): the Amulet of Yendor has been made.
    pub made_amulet: bool,
    /// C `iflags.last_msg` (flag.h:282), kept across commands.
    pub last_msg: PlnMsg,
    /// C `gm.m` (decl.h:634).
    pub muse: Musable,
    /// C `gm.m_shot` (decl.h:597).
    pub m_shot: MultiShot,
}

impl AttackGlobals {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
