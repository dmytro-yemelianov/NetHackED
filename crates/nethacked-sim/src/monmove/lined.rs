//! What a monster can do from afar, and whether it stands in line for it
//! (W2; C mthrowu.c `lined_up`, `linedup`, `m_has_launcher_and_ammo`, mhitu.c
//! `ranged_attk_available`, mondata.c `get_atkdam_type`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::throws_rocks;
use nethacked_data::ItemKindId as K;
use nethacked_types::{AttackType, Coord, DamageType, BOLT_LIM};

use crate::throw::zap_pos;
use crate::weapon::{ammo_and_launcher, is_launcher};
use crate::world::SimulationWorld;

/// C `enum m_seen_resistance` (monst.h:78): what a monster saw the hero
/// resist, the bits of `seen_resistance`.
pub const M_SEEN_NOTHING: u32 = 0x0000;
#[allow(missing_docs)]
pub const M_SEEN_MAGR: u32 = 0x0001;
#[allow(missing_docs)]
pub const M_SEEN_FIRE: u32 = 0x0002;
#[allow(missing_docs)]
pub const M_SEEN_COLD: u32 = 0x0004;
#[allow(missing_docs)]
pub const M_SEEN_SLEEP: u32 = 0x0008;
#[allow(missing_docs)]
pub const M_SEEN_DISINT: u32 = 0x0010;
#[allow(missing_docs)]
pub const M_SEEN_ELEC: u32 = 0x0020;
#[allow(missing_docs)]
pub const M_SEEN_POISON: u32 = 0x0040;
#[allow(missing_docs)]
pub const M_SEEN_ACID: u32 = 0x0080;
#[allow(missing_docs)]
pub const M_SEEN_REFL: u32 = 0x0100;

/// What a boulder on the line means to [`SimulationWorld::linedup`] (C's
/// `boulderhandling`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boulders {
    /// 0: it stops the shot.
    Block,
    /// 1: it does not matter.
    Ignore,
    /// 2: the more boulders, the likelier they stop it.
    Maybe,
}

/// C `cvt_adtyp_to_mseenres(adtyp)`: the resistance that a kind of damage
/// asks for.
// C: mondata.c cvt_adtyp_to_mseenres
pub fn cvt_adtyp_to_mseenres(adtyp: DamageType) -> u32 {
    match adtyp {
        DamageType::MagicMissile => M_SEEN_MAGR,
        DamageType::Fire => M_SEEN_FIRE,
        DamageType::Cold => M_SEEN_COLD,
        DamageType::Sleep => M_SEEN_SLEEP,
        DamageType::Disintegrate => M_SEEN_DISINT,
        DamageType::Elec => M_SEEN_ELEC,
        DamageType::DrainStr => M_SEEN_POISON,
        DamageType::Acid => M_SEEN_ACID,
        _ => M_SEEN_NOTHING,
    }
}

impl SimulationWorld {
    /// C `get_atkdam_type(adtyp)`: the damage of an attack; a random breath
    /// draws one of eight.
    // C: mondata.c get_atkdam_type
    pub fn get_atkdam_type(&mut self, adtyp: DamageType) -> DamageType {
        if adtyp != DamageType::RandomBreath {
            return adtyp;
        }
        match self.rn2(8) {
            0 => DamageType::MagicMissile,
            1 => DamageType::Fire,
            2 => DamageType::Cold,
            3 => DamageType::Sleep,
            4 => DamageType::Disintegrate,
            5 => DamageType::Elec,
            6 => DamageType::DrainStr,
            _ => DamageType::Acid,
        }
    }

    /// C `m_seenres(mon, mask)`: what of `mask` it saw the hero resist.
    // C: monst.h m_seenres
    pub fn m_seenres(&self, mon: ActorId, mask: u32) -> u32 {
        self.arena.actors[mon].mon.seen_resistance & mask
    }

    /// C `ranged_attk_available(mon)`: it spits, breathes, gazes or casts, and
    /// has not seen the hero resist that.
    // C: mhitu.c ranged_attk_available
    pub fn ranged_attk_available(&mut self, mon: ActorId) -> bool {
        let Some(attacks) = self.mdat(mon).map(|d| d.attacks.clone()) else {
            return false;
        };
        // C DISTANCE_ATTK_TYPE (monattk.h:31)
        let far = |at: AttackType| {
            matches!(
                at,
                AttackType::Spit | AttackType::Breath | AttackType::Magic | AttackType::Gaze
            )
        };
        attacks.iter().filter(|a| far(a.at)).any(|a| {
            let typ = self.get_atkdam_type(a.ad);
            self.m_seenres(mon, cvt_adtyp_to_mseenres(typ)) == 0
        })
    }

    /// C `m_has_launcher_and_ammo(mon)`: it wields a launcher and carries what
    /// it shoots.
    // C: mthrowu.c m_has_launcher_and_ammo
    pub fn m_has_launcher_and_ammo(&self, mon: ActorId) -> bool {
        let mwep = self.arena.actors[mon].mon.mw;
        let Some(mwep) = mwep.and_then(|id| self.weapon_obj(id)) else {
            return false;
        };
        is_launcher(mwep.class, mwep.skill)
            && (self.minvent(mon).into_iter())
                .filter_map(|id| self.weapon_obj(id))
                .any(|otmp| ammo_and_launcher(&otmp, Some(&mwep)))
    }

    /// C `blocking_terrain(x, y)`: nothing is thrown past it.
    // not modelled: walls of water and of lava (M6)
    // C: mthrowu.c blocking_terrain
    fn blocking_terrain(&self, c: Coord) -> bool {
        let tile = self.level.get_tile(c);
        !zap_pos(tile) || crate::throw::closed_door(tile)
    }

    /// C `linedup(ax, ay, bx, by, boulderhandling)`: something at `b` reaches
    /// `a` with a shot: a straight line, not too long, free of walls. `b` is
    /// where a monster stands, or `a` is the hero. C leaves `a - b` in `tbx`,
    /// `tby` for the shot; here the caller takes it from the two squares.
    // C: mthrowu.c linedup
    pub fn linedup(&mut self, a: Coord, b: Coord, boulders: Boulders) -> bool {
        let (tbx, tby) = (a.x as i32 - b.x as i32, a.y as i32 - b.y as i32);
        // a displaced image may be taken to be at the monster's own square
        if tbx == 0 && tby == 0 {
            return false;
        }
        let straight = tbx == 0 || tby == 0 || tbx.abs() == tby.abs();
        if !straight || tbx.abs().max(tby.abs()) >= BOLT_LIM {
            return false;
        }
        let clear = if a == self.hero_coord() {
            self.couldsee(b)
        } else {
            self.m_at(b).is_some_and(|mon| self.m_cansee(mon, a))
        };
        if clear {
            return true;
        }
        // no line of sight, but that may be due to boulders alone
        if boulders == Boulders::Block {
            return false;
        }
        let (dx, dy) = (tbx.signum(), tby.signum());
        let mut boulderspots = 0;
        for i in 1..=tbx.abs().max(tby.abs()) {
            let (x, y) = (b.x as i32 + dx * i, b.y as i32 + dy * i);
            let c = Coord::new_unchecked(x as usize, y as usize);
            if self.blocking_terrain(c) {
                return false;
            }
            boulderspots += u32::from(self.sobj_at(K::BOULDER, c));
        }
        boulders == Boulders::Ignore || self.rn2(2 + boulderspots) < 2
    }

    /// C `lined_up(mon)`, `m_lined_up(&youmonst, mon)`: `mon` stands in line
    /// with where it takes the hero to be, for a shot, a spell or a breath.
    // not modelled: a polymorphed hero who hides or mimics (M7); another
    // monster as the target, m_lined_up(mtarg, mon) (M5b)
    // C: mthrowu.c lined_up, m_lined_up
    pub fn lined_up(&mut self, mon: ActorId) -> bool {
        let ignore_boulders = self.mdat(mon).is_some_and(throws_rocks)
            || self.m_carrying(mon, K::WAN_STRIKING).is_some();
        let boulders = if ignore_boulders {
            Boulders::Ignore
        } else {
            Boulders::Maybe
        };
        self.linedup(self.mux(mon), self.arena.actors[mon].coord, boulders)
    }
}
