//! What C keeps about the hero in globals that no other record holds: the
//! reminder of bashing, the remembered target of a polearm, the trap being
//! set and the sequence numbers of her moves.

use nethacked_types::{ActorId, ItemId};
use serde::{Deserialize, Serialize};

/// C `gt.trapinfo` (hack.h): the trap she is busy setting.
// C: apply.c use_trap, set_trap
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrapInfo {
    pub tobj: Option<ItemId>,
    pub tx: i32,
    pub ty: i32,
    pub time_needed: i32,
    pub force_bungle: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeroMarks {
    /// C `gu.unweapon`: the next blow first says that she bashes. A load
    /// sets it again (restore.c).
    #[serde(skip)]
    pub unweapon: bool,
    /// C `context.polearm.hitmon`: whom a polearm or a grapple hit last.
    pub polearm_hitmon: Option<ActorId>,
    /// C `context.snickersnee_turn`: the turn Snickersnee last struck from
    /// a distance.
    pub snickersnee_turn: i64,
    /// C `gt.trapinfo`, which C does not save: a load clears it unless the
    /// world waits in the middle of the setting (`restore_marks`).
    pub trapinfo: TrapInfo,
    /// C `gh.hero_seq`: `moves * 8 + n` for her n'th move of the turn. Not
    /// saved: a load computes it (restore.c).
    #[serde(skip)]
    pub hero_seq: i64,
    /// C `context.stethoscope_seq`: the move that used a stethoscope last.
    pub stethoscope_seq: i64,
    /// C `gb.bcrestriction`: ball and chain may not be lifted or placed.
    #[serde(skip)]
    pub bc_restriction: i32,
    /// C `clockwise` of `hitum_cleave`, a static: the way the next cleave turns.
    #[serde(skip)]
    pub clockwise: bool,
    /// C `ate_brains`, a static of eat.c: the turn she last ate brains.
    #[serde(skip)]
    pub ate_brains: i64,
    /// C `gi.in_steed_dismounting`.
    #[serde(skip)]
    pub in_steed_dismounting: bool,
    /// The line C keeps in `gn.nomovemsg` for "You totally digest %s.", with
    /// the name as it was at the swallowing.
    pub digest_line: String,
}

impl Default for HeroMarks {
    fn default() -> Self {
        Self {
            unweapon: false,
            polearm_hitmon: None,
            snickersnee_turn: 0,
            trapinfo: TrapInfo::default(),
            hero_seq: 1 << 3, // C: decl.c g_init_h
            stethoscope_seq: 0,
            bc_restriction: 0,
            clockwise: false,
            ate_brains: 0,
            in_steed_dismounting: false,
            digest_line: String::new(),
        }
    }
}

impl HeroMarks {
    /// Whether what a save keeps is the default (the wire omits it).
    pub fn is_default(&self) -> bool {
        let fresh = Self::default();
        self.polearm_hitmon.is_none()
            && self.snickersnee_turn == fresh.snickersnee_turn
            && self.trapinfo == fresh.trapinfo
            && self.stethoscope_seq == fresh.stethoscope_seq
            && self.digest_line.is_empty()
    }
}
