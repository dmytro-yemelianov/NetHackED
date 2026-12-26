//! The `ALLOW_*` bits of `mfndpos` (C mfndpos.h) and what a monster may do
//! (W1; C mon.c `mon_allowflags`, `m_poisongas_ok`, mondata.c `passes_bars`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSound, MonsterSpeciesId as M, Prop};
use nethacked_types::{AttackType, DamageType};

use crate::monmove::resist::dmgtype;
use crate::progress::A_CHA;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

/// C `ALLOW_MDISP`: it can displace a monster out of its way.
pub const ALLOW_MDISP: u32 = 0x0000_1000;
/// C `ALLOW_TRAPS`: it can enter traps.
pub const ALLOW_TRAPS: u32 = 0x0002_0000;
/// C `ALLOW_U`: it can attack the hero.
pub const ALLOW_U: u32 = 0x0004_0000;
/// C `ALLOW_M`: it can attack other monsters.
pub const ALLOW_M: u32 = 0x0008_0000;
/// C `ALLOW_TM`: it can attack tame monsters.
pub const ALLOW_TM: u32 = 0x0010_0000;
/// C `ALLOW_ALL`.
pub const ALLOW_ALL: u32 = ALLOW_U | ALLOW_M | ALLOW_TM | ALLOW_TRAPS;
/// C `NOTONL`: it avoids a direct line to the hero.
pub const NOTONL: u32 = 0x0020_0000;
/// C `OPENDOOR`: it opens closed doors.
pub const OPENDOOR: u32 = 0x0040_0000;
/// C `UNLOCKDOOR`: it unlocks locked doors.
pub const UNLOCKDOOR: u32 = 0x0080_0000;
/// C `BUSTDOOR`: it breaks any door.
pub const BUSTDOOR: u32 = 0x0100_0000;
/// C `ALLOW_ROCK`: it pushes rocks.
pub const ALLOW_ROCK: u32 = 0x0200_0000;
/// C `ALLOW_WALL`: it walks through walls.
pub const ALLOW_WALL: u32 = 0x0400_0000;
/// C `ALLOW_DIG`: it digs.
pub const ALLOW_DIG: u32 = 0x0800_0000;
/// C `ALLOW_BARS`: it may pass through iron bars.
pub const ALLOW_BARS: u32 = 0x1000_0000;
/// C `ALLOW_SANCT`: it enters temples.
pub const ALLOW_SANCT: u32 = 0x2000_0000;
/// C `ALLOW_SSM`: it ignores scare monster.
pub const ALLOW_SSM: u32 = 0x4000_0000;
/// C `NOGARLIC`: it hates garlic.
pub const NOGARLIC: u32 = 0x8000_0000;

/// C `M_POISONGAS_*` (hack.h): how a monster takes poison gas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoisonGas {
    /// `M_POISONGAS_BAD`.
    Bad,
    /// `M_POISONGAS_MINOR`.
    Minor,
    /// `M_POISONGAS_OK`.
    Ok,
}

/// C `NODIAG(monnum)` (hack.h:1414): the grid bug.
pub(crate) fn nodiag(mdat: &MonsterDef) -> bool {
    mdat.id == Some(M::GRID_BUG)
}

/// C `passes_bars(mptr)`: the type gets past iron bars, or through them.
// C: mondata.c passes_bars
pub fn passes_bars(mptr: &MonsterDef) -> bool {
    passes_walls(mptr)
        || amorphous(mptr)
        || unsolid(mptr)
        || is_whirly(mptr)
        || verysmall(mptr)
        // rust monsters and some puddings can destroy bars
        || dmgtype(mptr, DamageType::Rust)
        || dmgtype(mptr, DamageType::Corrode)
        // rock moles can eat bars
        || metallivorous(mptr)
        || (slithy(mptr) && !bigmonst(mptr))
}

impl SimulationWorld {
    /// C `mon->data`.
    pub(crate) fn mdat(&self, mon: ActorId) -> Option<&MonsterDef> {
        if mon == self.player_id {
            return self.youmonst_data();
        }
        self.ruleset.monster_for_actor(self.arena.actors.get(mon)?)
    }

    /// C `mon_allowflags(mon)`: the `ALLOW_*` and door bits `mon` has for
    /// [`Self::mfndpos`]. Conflict draws `rnd(20)`.
    // C: mon.c mon_allowflags
    pub fn mon_allowflags(&mut self, mon: ActorId) -> u32 {
        let rules = Arc::clone(&self.ruleset);
        let m = &self.arena.actors[mon];
        let Some(mdat) = rules.monster_for_actor(m) else {
            return 0;
        };
        let (tame, peaceful) = (m.tameness > 0, m.is_peaceful);
        let (isshk, ispriest, iswiz) = (m.mon.isshk, m.mon.ispriest, m.mon.iswiz);
        let mut allowflags = if tame {
            ALLOW_M | ALLOW_TRAPS | ALLOW_SANCT | ALLOW_SSM
        } else if peaceful {
            ALLOW_SANCT | ALLOW_SSM
        } else {
            ALLOW_U
        };
        if self.conflict() && !self.resist_conflict(mon) {
            allowflags |= ALLOW_U;
        }
        let can_open = !(nohands(mdat) || verysmall(mdat));
        let can_unlock = (can_open && self.monhaskey(mon, true)) || iswiz || is_rider(mdat);
        let pushes = throws_rocks(mdat) || self.m_can_break_boulder(mon);
        // a unicorn may not be able to avoid the hero on a noteleport level
        let shy = is_unicorn(mdat) && !self.noteleport_level(mon);
        let garlic = (is_undead(mdat) && mdat.glyph != ' ') || self.is_vampshifter(mon);
        // one that holds the hero cannot take her through iron bars, but for
        // a small part of the forms that pass them
        let thin = |you: &MonsterDef| unsolid(you) || verysmall(you);
        let taken_along = self.plight.ustuck != Some(mon) || self.youmonst_data().is_some_and(thin);
        let bars = passes_bars(mdat) && taken_along;
        for (has, bits) in [
            (isshk, ALLOW_SSM),
            (ispriest, ALLOW_SSM | ALLOW_SANCT),
            (passes_walls(mdat), ALLOW_ROCK | ALLOW_WALL),
            (pushes, ALLOW_ROCK),
            (self.may_tunnel(mon, mdat), ALLOW_DIG),
            (is_giant(mdat), BUSTDOOR),
            (can_open, OPENDOOR),
            (can_unlock, UNLOCKDOOR),
            (bars, ALLOW_BARS),
            (is_minion(mdat) || is_rider(mdat), ALLOW_SANCT),
            (shy, NOTONL),
            (is_human(mdat) || mdat.id == Some(M::MINOTAUR), ALLOW_SSM),
            (garlic, NOGARLIC),
        ] {
            if has {
                allowflags |= bits;
            }
        }
        allowflags
    }

    /// `can_tunnel` of C's `mon_allowflags` and `m_move`: it digs, not on the
    /// Rogue level, and not with a pick when it is hostile and so close to
    /// the hero that it would rather have a weapon.
    // C: mon.c mon_allowflags
    pub(super) fn may_tunnel(&self, mon: ActorId, mdat: &MonsterDef) -> bool {
        if !tunnels(mdat) || self.is_rogue_level() {
            return false;
        }
        let m = &self.arena.actors[mon];
        !(needspick(mdat)
            && (!m.is_peaceful || self.conflict())
            && dist2(m.coord, self.mux(mon)) <= 8)
    }

    /// C `resist_conflict(mon)`: the hero's charisma and level against the
    /// monster's level; always a small chance.
    // C: mondata.c resist_conflict
    pub fn resist_conflict(&mut self, mon: ActorId) -> bool {
        let m_lev = self.arena.actors[mon].level as i32;
        let resist_chance = 19.min(self.hero_attr(A_CHA) - m_lev + self.hero_level() as i32);
        self.rnd(20) as i32 > resist_chance
    }

    /// C `m_can_break_boulder(mon)`: the Riders, and a shopkeeper, a priest or
    /// a quest leader whose special attack is ready.
    // C: monmove.c m_can_break_boulder
    pub fn m_can_break_boulder(&self, mon: ActorId) -> bool {
        let (m, Some(mdat)) = (&self.arena.actors[mon], self.mdat(mon)) else {
            return false;
        };
        is_rider(mdat)
            || (m.mspec_used == 0
                && (m.mon.isshk || m.mon.ispriest || mdat.msound == MonsterSound::Leader))
    }

    /// C `monhaskey(mon, for_unlocking)`: it carries a lock tool; a credit
    /// card counts for unlocking only.
    // C: monmove.c monhaskey
    pub fn monhaskey(&self, mon: ActorId, for_unlocking: bool) -> bool {
        (for_unlocking && self.m_carrying(mon, K::CREDIT_CARD).is_some())
            || self.m_carrying(mon, K::SKELETON_KEY).is_some()
            || self.m_carrying(mon, K::LOCK_PICK).is_some()
    }

    /// C `m_in_air(mon)`: it flies, floats, or hides on the ceiling.
    // C: mon.c m_in_air
    pub fn m_in_air(&self, mon: ActorId) -> bool {
        self.mdat(mon).is_some_and(|mdat| {
            is_flyer(mdat)
                || is_floater(mdat)
                || (is_clinger(mdat)
                    && self.has_ceiling()
                    && self.arena.actors[mon].mon.mundetected)
        })
    }

    /// C `m_poisongas_ok(mon)`: whether poison gas would trouble a monster
    /// or the hero. The square is not asked for gas.
    // C: mon.c m_poisongas_ok
    pub fn m_poisongas_ok(&self, mon: ActorId) -> PoisonGas {
        let is_you = mon == self.player_id;
        let mdat = match is_you {
            true => self.youmonst_data(),
            false => self.mdat(mon),
        };
        let Some(mdat) = mdat else {
            return PoisonGas::Bad;
        };
        if nonliving(mdat) || self.is_vampshifter(mon) || breathless(mdat) || immune_poisongas(mdat)
        {
            return PoisonGas::Ok;
        }
        // non-fish breathe the air above the water, which the Plane of Water lacks
        if (mdat.glyph == ';' || self.is_waterlevel()) && self.is_pool(self.arena.actors[mon].coord)
        {
            return PoisonGas::Ok;
        }
        // a green dragon, the Chromatic Dragon
        let breathes_gas = mdat.attacks.iter().any(|a| {
            a.at == AttackType::Breath
                && matches!(a.ad, DamageType::DrainStr | DamageType::RandomBreath)
        });
        let resists = match is_you {
            true => self.poison_resistance(),
            false => self.resists_elem(mon, Prop::PoisonRes),
        };
        if breathes_gas
            || (is_you && (self.gods.uinvulnerable || self.breathless() || self.plight.uinwater))
        {
            PoisonGas::Ok
        } else if resists {
            PoisonGas::Minor
        } else {
            PoisonGas::Bad
        }
    }
}
