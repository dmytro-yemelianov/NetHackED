//! A monster uses an item (C muse.c). X1 wrote the seams; M5b fills them.

use std::sync::Arc;

use nethacked_arena::{ActorId, ActorSpecies, ItemId};
use nethacked_data::mondata::{
    haseyes, is_animal, is_floater, is_mercenary, is_unicorn, mindless, nohands, touch_petrifies,
};
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSpeciesId as Pm, Prop};
use nethacked_types::{BranchId, Buc, TrapType};

mod defensive;
mod escape;
mod mbhit;
mod misc;
mod offense;
mod offense_use;
mod precheck;
mod scroll_earth;
mod tele_level;

use crate::monmove::isok;
use crate::monmove::traps::ttyp;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;
use defensive::*;

/// C `nomore(x)` of `find_defensive` (muse.c:654): this pick is taken; the
/// rest of the object's tests are skipped.
macro_rules! nomore {
    ($w:expr, $x:expr) => {
        if $w.attack.muse.has_defense == $x {
            return;
        }
    };
}

impl SimulationWorld {
    /// C `find_defensive(mon, tryescape)` (muse.c): `mon` looks for an item
    /// or a stair to save itself. True when it found one, in
    /// `attack.muse.defensive` and `.has_defense`.
    // C: muse.c find_defensive
    pub fn find_defensive(&mut self, mon: ActorId, tryescape: bool) -> bool {
        self.attack.muse.defensive = None;
        self.attack.muse.has_defense = 0;
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        if is_animal(mdat) || mindless(mdat) {
            return false;
        }
        let at = self.arena.actors[mon].coord;
        if !tryescape && dist2(at, self.mux(mon)) > 25 {
            return false;
        }
        let next2u = dist2(at, self.hero_coord()) <= 2;
        let knox = self.current_branch == BranchId::FortLudios;
        if tryescape && knox && !next2u && self.m_next2m(mon) {
            return false;
        }
        let stuck = self.plight.ustuck == Some(mon);
        if self.plight.uswallow && stuck {
            return false;
        }
        if let Some(found) = self.defensive_cure(mon, mdat) {
            return found;
        }
        if !tryescape {
            if let Some(found) = self.wants_healing(mon, mdat) {
                return found;
            }
        }
        self.escape_route(mon, mdat, stuck);
        if nohands(mdat) {
            return self.attack.muse.has_defense != 0;
        }
        let bugle = is_mercenary(mdat).then(|| self.m_carrying(mon, K::BUGLE));
        if let Some(Some(bugle)) = bugle {
            if self.m_sees_sleepy_soldier(mon) {
                self.set_defense(Some(bugle), MUSE_BUGLE);
            }
        }
        if self.attack.muse.has_defense == 0 {
            self.defensive_pack(mon, mdat, stuck);
        }
        self.attack.muse.has_defense != 0
    }

    /// Sets C's `gm.m.defensive` and `has_defense`; true, as C returns.
    fn set_defense(&mut self, obj: Option<ItemId>, kind: i32) -> bool {
        self.attack.muse.defensive = obj;
        self.attack.muse.has_defense = kind;
        true
    }

    /// The cures of `find_defensive` (muse.c:476-540): a unicorn horn for a
    /// confused, stunned or blind monster, a lizard for a confused or stunned
    /// one, healing for a blind one, undead turning against a cockatrice
    /// corpse. `Some` when the search ends.
    // C: muse.c find_defensive
    fn defensive_cure(&mut self, mon: ActorId, mdat: &MonsterDef) -> Option<bool> {
        let m = &self.arena.actors[mon].mon;
        let (dazed, blind) = (m.mconf || m.mstun, !m.mcansee);
        if dazed || blind {
            let carried = |w: &Self, o: ItemId| {
                w.otyp(o) == Some(K::UNICORN_HORN) && w.arena.items[o].buc != Buc::Cursed
            };
            let pack = if nohands(mdat) {
                Vec::new()
            } else {
                self.minvent(mon)
            };
            let horn = pack.into_iter().find(|o| carried(self, *o));
            if horn.is_some() || is_unicorn(mdat) || mdat.id == Some(Pm::KI_RIN) {
                return Some(self.set_defense(horn, MUSE_UNICORN_HORN));
            }
        }
        if dazed {
            let mut liztin = None;
            for obj in self.minvent(mon) {
                let lizard = self.species_of(obj).and_then(|d| d.id) == Some(Pm::LIZARD);
                match self.otyp(obj) {
                    Some(K::CORPSE) if lizard => {
                        return Some(self.set_defense(Some(obj), MUSE_LIZARD_CORPSE));
                    }
                    Some(K::TIN) if lizard => liztin = Some(obj),
                    _ => {}
                }
            }
            // a confused or stunned monster might not be able to open a tin
            if liztin.is_some() && self.mcould_eat_tin(mon) && self.rn2(3) != 0 {
                return Some(self.set_defense(liztin, MUSE_LIZARD_CORPSE));
            }
        }
        let pestilence = mdat.id == Some(Pm::PESTILENCE);
        if blind && !nohands(mdat) && !pestilence && self.m_use_healing(mon) {
            return Some(true);
        }
        self.undead_turning(mon, mdat).then_some(true)
    }

    /// `find_defensive`'s wand of undead turning (muse.c:526-540), used now
    /// against a hero who wields a cockatrice corpse.
    // C: muse.c find_defensive
    fn undead_turning(&mut self, mon: ActorId, mdat: &MonsterDef) -> bool {
        let corpse = self.uwep().filter(|w| self.otyp(*w) == Some(K::CORPSE));
        let deadly = corpse
            .and_then(|c| self.species_of(c))
            .is_some_and(touch_petrifies);
        let able = !self.arena.actors[mon].is_peaceful && !nohands(mdat) && deadly;
        if !able || self.poly_when_stoned(mon) || self.resists_elem(mon, Prop::StoneRes) {
            return false;
        }
        if !self.lined_up(mon) {
            return false;
        }
        let charged = |w: &Self, o: ItemId| {
            w.otyp(o) == Some(K::WAN_UNDEAD_TURNING) && w.arena.items[o].enchantment > 0
        };
        let wand = self.minvent(mon).into_iter().find(|o| charged(self, *o));
        wand.is_some_and(|w| self.set_defense(Some(w), MUSE_WAN_UNDEAD_TURNING))
    }

    /// `find_defensive`'s "do we try to heal?" (muse.c:542-556): `Some` when
    /// the search ends, for a monster not hurt enough or a peaceful one.
    // C: muse.c find_defensive
    fn wants_healing(&mut self, mon: ActorId, mdat: &MonsterDef) -> Option<bool> {
        let ulevel = self.hero_level();
        let fraction = if ulevel < 10 {
            5
        } else if ulevel < 14 {
            4
        } else {
            3
        };
        let m = &self.arena.actors[mon];
        let (hp, max) = (i64::from(m.hp), i64::from(m.max_hp));
        if hp >= max || (hp >= 10 && hp * fraction >= max) {
            return Some(false);
        }
        if m.is_peaceful {
            return Some(!nohands(mdat) && self.m_use_healing(mon));
        }
        None
    }

    /// The pack search of `find_defensive` (muse.c:646-745), after the stairs,
    /// traps and the bugle found nothing.
    // C: muse.c find_defensive
    fn defensive_pack(&mut self, mon: ActorId, mdat: &MonsterDef, stuck: bool) {
        let at = self.arena.actors[mon].coord;
        // kludge to cut down on trap destruction (particularly portals)
        // not modelled: BEAR_TRAP, which the engine has not (M6)
        let pit = |t: TrapType| matches!(t, TrapType::Pit | TrapType::SpikedPit | TrapType::Web);
        let t = self.trap_at(at).filter(|t| !pit(*t));
        let dig_ok = !stuck && t.is_none() && self.may_dig_down(mon, mdat);
        for obj in self.minvent(mon) {
            // don't always use the same selection pattern
            let has = self.attack.muse.has_defense;
            if has != 0 && self.rn2(3) == 0 {
                break;
            }
            if has == MUSE_WAN_DIGGING {
                break;
            }
            self.defensive_pick(mon, mdat, obj, dig_ok);
        }
    }

    /// One object of `find_defensive`'s pack loop (muse.c:661-743); a C
    /// `continue` is a return.
    // C: muse.c find_defensive
    fn defensive_pick(&mut self, mon: ActorId, mdat: &MonsterDef, obj: ItemId, dig_ok: bool) {
        let otyp = self.otyp(obj);
        let item = &self.arena.items[obj];
        let (spe, cursed) = (item.enchantment, item.buc == Buc::Cursed);
        if otyp == Some(K::WAN_DIGGING) && spe > 0 && dig_ok {
            self.set_defense(Some(obj), MUSE_WAN_DIGGING);
        }
        nomore!(self, MUSE_WAN_TELEPORTATION_SELF);
        nomore!(self, MUSE_WAN_TELEPORTATION);
        if otyp == Some(K::WAN_TELEPORTATION) && spe > 0 && self.tele_useful(mon) {
            let amulet = self.mon_has_amulet(mon);
            let how = if amulet {
                MUSE_WAN_TELEPORTATION
            } else {
                MUSE_WAN_TELEPORTATION_SELF
            };
            self.set_defense(Some(obj), how);
        }
        nomore!(self, MUSE_SCR_TELEPORTATION);
        let m = &self.arena.actors[mon].mon;
        // not modelled: inhishop, a shopkeeper is in his shop (M5c)
        let keeper = m.isshk || m.isgd || m.ispriest;
        let reads = m.mcansee && haseyes(mdat) && (!cursed || !keeper);
        if otyp == Some(K::SCR_TELEPORTATION) && reads && self.tele_useful(mon) {
            self.set_defense(Some(obj), MUSE_SCR_TELEPORTATION);
        }
        let pick = |w: &mut Self, kind: K, how: i32| {
            if otyp == Some(kind) {
                w.set_defense(Some(obj), how);
            }
        };
        if mdat.id != Some(Pm::PESTILENCE) {
            nomore!(self, MUSE_POT_FULL_HEALING);
            pick(self, K::POT_FULL_HEALING, MUSE_POT_FULL_HEALING);
            nomore!(self, MUSE_POT_EXTRA_HEALING);
            pick(self, K::POT_EXTRA_HEALING, MUSE_POT_EXTRA_HEALING);
            nomore!(self, MUSE_WAN_CREATE_MONSTER);
            if spe > 0 {
                pick(self, K::WAN_CREATE_MONSTER, MUSE_WAN_CREATE_MONSTER);
            }
            nomore!(self, MUSE_POT_HEALING);
            pick(self, K::POT_HEALING, MUSE_POT_HEALING);
        } else {
            nomore!(self, MUSE_POT_FULL_HEALING);
            pick(self, K::POT_SICKNESS, MUSE_POT_FULL_HEALING);
            nomore!(self, MUSE_WAN_CREATE_MONSTER);
            if spe > 0 {
                pick(self, K::WAN_CREATE_MONSTER, MUSE_WAN_CREATE_MONSTER);
            }
        }
        nomore!(self, MUSE_SCR_CREATE_MONSTER);
        pick(self, K::SCR_CREATE_MONSTER, MUSE_SCR_CREATE_MONSTER);
    }

    /// The teleportation tests of `find_defensive` (muse.c:687, 702): the
    /// level lets it teleport, or it has not learnt that it does not.
    // C: muse.c find_defensive
    fn tele_useful(&self, mon: ActorId) -> bool {
        !self.noteleport_level(mon) || !self.mon_knows_traps(mon, ttyp(TrapType::Teleport))
    }

    /// The wand of digging's tests of `find_defensive` (muse.c:665-674) but
    /// the charges, the hero's hold and the trap.
    // C: muse.c find_defensive
    fn may_dig_down(&self, mon: ActorId, mdat: &MonsterDef) -> bool {
        let m = &self.arena.actors[mon];
        let keeper = m.mon.isshk || m.mon.isgd || m.mon.ispriest;
        let at = m.coord;
        let tile = self.level.get_tile(at);
        let wet = tile.is_ice() || self.is_pool(at) || tile.is_lava();
        let cham = match &m.mon.cham {
            Some(ActorSpecies::Vanilla(c)) => Pm::from_c_name(c),
            _ => None,
        };
        let vlad = mdat.id == Some(Pm::VLAD_THE_IMPALER) || cham == Some(Pm::VLAD_THE_IMPALER);
        let endgame = self.current_branch == BranchId::AstralPlane;
        // not modelled: W_NONDIGGABLE, the walls nobody digs (M6)
        !keeper
            && !is_floater(mdat)
            && !self.sokoban_rules()
            && !self.is_botlevel()
            && !endgame
            && !wet
            && (!vlad || self.current_branch != BranchId::VladsTower)
    }

    /// C `m_use_healing(mon)`: the best healing potion it carries.
    // C: muse.c m_use_healing
    fn m_use_healing(&mut self, mon: ActorId) -> bool {
        let kinds = [
            (K::POT_FULL_HEALING, MUSE_POT_FULL_HEALING),
            (K::POT_EXTRA_HEALING, MUSE_POT_EXTRA_HEALING),
            (K::POT_HEALING, MUSE_POT_HEALING),
        ];
        for (kind, how) in kinds {
            if let Some(obj) = self.m_carrying(mon, kind) {
                return self.set_defense(Some(obj), how);
            }
        }
        false
    }

    /// C `m_sees_sleepy_soldier(mon)`: a helpless soldier within three
    /// squares.
    // C: muse.c m_sees_sleepy_soldier
    fn m_sees_sleepy_soldier(&self, mon: ActorId) -> bool {
        let at = self.arena.actors[mon].coord;
        let (x, y) = (at.x as i32, at.y as i32);
        let near = (x - 3..=x + 3).flat_map(|xx| (y - 3..=y + 3).map(move |yy| (xx, yy)));
        for c in near
            .filter_map(|(xx, yy)| isok(xx, yy))
            .filter(|c| *c != at)
        {
            let Some(other) = self.m_at(c) else { continue };
            let o = &self.arena.actors[other];
            let soldier = self
                .ruleset
                .monster_for_actor(o)
                .filter(|d| is_mercenary(d));
            let guard = soldier.is_some_and(|d| d.id == Some(Pm::GUARD));
            // C helpless (monst.h:251)
            let helpless = o.mon.msleeping || !o.mon.mcanmove;
            if soldier.is_some() && !guard && helpless {
                return true;
            }
        }
        false
    }

    /// C `m_next2m(mon)`: another monster is next to it.
    // C: muse.c m_next2m
    fn m_next2m(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        // C mon_offmap (monst.h:255): `mstate != MON_FLOOR`
        if self.deadmonster(mon) || m.mon.mstate != 0 {
            return false;
        }
        let (x, y) = (m.coord.x as i32, m.coord.y as i32);
        let near = (x - 1..=x + 1).flat_map(|xx| (y - 1..=y + 1).map(move |yy| (xx, yy)));
        let mut squares = near.filter_map(|(xx, yy)| isok(xx, yy));
        squares.any(|c| self.m_at(c).is_some_and(|o| o != mon))
    }

    /// C `find_misc(mon)` (muse.c): `mon` looks for an item of other use.
    /// True when it found one. Stub (M5b): false.
    // C: muse.c find_misc
    pub fn find_misc(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("find_misc");
        false
    }
}
