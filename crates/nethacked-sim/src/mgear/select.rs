//! Which weapon a monster takes: the best for the hand, the best to throw or
//! fire (C weapon.c `select_hwep`, `select_rwep`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{
    is_animal, is_giant, likes_gems, mindless, strongmonst, throws_rocks, touch_petrifies,
};
use nethacked_data::monster_tables::{ThrowAndReturn, ARWEP, HWEP, PWEP, RWEP};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{item_skill_id, ItemKindId as K, Material, Prop, WornMask};
use nethacked_types::{Buc, ItemClass, Skill};

use super::wield::NO_WEAPON_WANTED;
use crate::mon_types::Launcher;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_carrying(mtmp, type)` (mthrowu.c): the first object of the kind in
    /// the pack.
    // C: mthrowu.c m_carrying
    pub(super) fn first_carried(&self, mon: ActorId, kind: K) -> Option<ItemId> {
        let mut pack = self.minvent(mon).into_iter();
        pack.find(|id| self.otyp(*id) == Some(kind))
    }

    /// C `oselect(mtmp, type)`: the first object of the kind that the monster
    /// can touch; of corpses and eggs only a cockatrice's.
    // C: weapon.c oselect
    fn oselect(&self, mon: ActorId, kind: K) -> Option<ItemId> {
        self.minvent(mon).into_iter().find(|otmp| {
            if self.otyp(*otmp) != Some(kind) {
                return false;
            }
            // never select non-cockatrice corpses
            if matches!(kind, K::CORPSE | K::EGG) {
                let species = self.corpsenm(*otmp);
                if !species.is_some_and(|m| touch_petrifies(&self.ruleset.monsters[m])) {
                    return false;
                }
            }
            self.can_touch_safely(mon, *otmp)
        })
    }

    /// C `autoreturn_weapon(otmp)`: its entry in the table of weapons that
    /// come back (an aklys on its tether).
    // C: weapon.c autoreturn_weapon
    pub fn autoreturn_weapon(&self, obj: ItemId) -> Option<ThrowAndReturn> {
        let otyp = self.otyp(obj);
        ARWEP.iter().find(|arw| Some(arw.otyp) == otyp).copied()
    }

    /// C `monmightthrowwep(obj)`: a kind of weapon that any monster knows how
    /// to throw.
    // C: weapon.c monmightthrowwep
    pub fn monmightthrowwep(&self, obj: ItemId) -> bool {
        self.otyp(obj).is_some_and(|otyp| RWEP.contains(&otyp))
    }

    /// C `objects[type].oc_bimanual`.
    fn oc_bimanual(&self, kind: K) -> bool {
        self.ruleset.item_by_id(kind).is_some_and(|d| d.bimanual())
    }

    /// C `mon_hates_silver(mon)`.
    // C: mondata.c mon_hates_silver
    pub fn mon_hates_silver(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        self.is_vampshifter(mon) || self.weapon_target(m).hates_silver
    }

    /// C `is_vampshifter(mon)`: a vampire, whatever its shape now.
    // C: monst.h is_vampshifter
    pub fn is_vampshifter(&self, mon: ActorId) -> bool {
        use nethacked_arena::ActorSpecies::Vanilla;
        let Some(Vanilla(cham)) = &self.arena.actors[mon].mon.cham else {
            return false;
        };
        [Pm::VAMPIRE, Pm::VAMPIRE_LEADER, Pm::VLAD_THE_IMPALER]
            .iter()
            .any(|pm| pm.c_name() == cham)
    }

    /// Whether the monster can hold the kind: a two-handed weapon needs
    /// `both_hands`, silver must not burn it.
    // C: part of select_rwep, select_hwep (weapon.c)
    fn can_hold(&self, mon: ActorId, kind: K, both_hands: bool) -> bool {
        (both_hands || !self.oc_bimanual(kind))
            && (self.oc_material(kind) != Material::Silver || !self.mon_hates_silver(mon))
    }

    /// C `select_rwep(mtmp)`: the ranged weapon, and C's `gp.propellor`: what
    /// the monster must wield to use it.
    // C: weapon.c select_rwep
    pub fn select_rwep(&mut self, mon: ActorId) -> (Option<ItemId>, Launcher) {
        let m = &self.arena.actors[mon];
        let Some(data) = self.ruleset.monster_for_actor(m) else {
            return (None, Launcher::NoneNeeded);
        };
        let mut first = vec![K::EGG]; // cockatrice egg
        if data.glyph == 'K' {
            first.push(K::CREAM_PIE); // S_KOP: pies are first choice for Kops
        }
        if throws_rocks(data) {
            first.push(K::BOULDER); // ...boulders for giants
        }
        for kind in first {
            if let Some(otmp) = self.oselect(mon, kind) {
                return (Some(otmp), Launcher::NoneNeeded);
            }
        }
        // force the monster to wield it
        if let Some(otmp) = self.select_held_rwep(mon, data) {
            return (Some(otmp), Launcher::Item(otmp));
        }
        self.select_missile(mon, data)
    }

    /// `select_rwep`'s polearms and weapons that come back: the monster
    /// strikes or throws with what it wields.
    // C: part of select_rwep (weapon.c)
    fn select_held_rwep(&self, mon: ActorId, data: &MonsterDef) -> Option<ItemId> {
        let m = &self.arena.actors[mon];
        let mwep = m.mon.mw;
        // NO_WEAPON_WANTED means we already tried to wield and failed; then
        // we'd never have a chance to throw non-wielding missiles
        let mweponly = self.mwelded(mwep) && m.mon.weapon_check == NO_WEAPON_WANTED;
        let (dx, dy) = (
            m.coord.x as i64 - i64::from(m.mon.mux),
            m.coord.y as i64 - i64::from(m.mon.muy),
        );
        let dist2 = dx * dx + dy * dy;
        let no_shield = m.mon.misc_worn_check & WornMask::W_ARMS.bits() == 0;
        let usable = |kind: K, both_hands: bool| {
            let otmp = self
                .can_hold(mon, kind, both_hands)
                .then(|| self.oselect(mon, kind))??;
            (Some(otmp) == mwep || !mweponly).then_some(otmp)
        };
        // The limit of 13 here is based on the monster polearm range limit:
        // one space beyond a distance of 2 in one direction and 1 in another.
        // Polearms first; they do more damage and aren't expendable.
        if dist2 <= 13 && self.couldsee(m.coord) {
            let snickersnee = |id: &ItemId| {
                self.arena.items[*id].artifact_id.as_deref() == Some("ART_SNICKERSNEE")
            };
            if let Some(mwep) = mwep.filter(snickersnee) {
                return Some(mwep);
            }
            // Only strong monsters can wield big (esp. long) weapons.
            let both_hands = strongmonst(data) && no_shield;
            if let Some(otmp) = PWEP.iter().find_map(|kind| usable(*kind, both_hands)) {
                return Some(otmp);
            }
        }
        // Next, a throw-and-return weapon, since they are also not as expendable.
        ARWEP.iter().find_map(|arw| {
            let can = !mindless(data)
                && !is_animal(data)
                && !mweponly
                && dist2 <= i64::from(arw.range)
                && self.couldsee(m.coord);
            can.then(|| usable(arw.otyp, no_shield)).flatten()
        })
    }

    /// The loop of `select_rwep` over C's `rwep[]`: the most potent missile to
    /// hand, and the launcher it needs.
    // C: part of select_rwep (weapon.c)
    fn select_missile(&self, mon: ActorId, data: &MonsterDef) -> (Option<ItemId>, Launcher) {
        let mwep = self.arena.actors[mon].mon.mw;
        let welded = mwep.filter(|_| self.mwelded(mwep));
        let not_cursed = |id: &ItemId| self.arena.items[*id].buc != Buc::Cursed;
        let mut propellor = Launcher::NoneNeeded;
        for &kind in RWEP {
            // shooting gems from slings; this goes just before the darts
            // (shooting rocks is already handled via the rwep[] ordering)
            let sling = (kind == K::DART && !likes_gems(data))
                .then(|| self.first_carried(mon, K::SLING))
                .flatten();
            if let Some(sling) = sling {
                let gem = self.minvent(mon).into_iter().find(|id| {
                    self.oclass(*id) == Some(ItemClass::Gem)
                        && (self.otyp(*id) != Some(K::LOADSTONE) || not_cursed(id))
                });
                if gem.is_some() {
                    return (gem, Launcher::Item(sling));
                }
            }
            propellor = self.propellor_for(mon, kind, welded);
            if propellor == Launcher::Missing {
                continue;
            }
            let found = if kind == K::LOADSTONE {
                // cannot use m_carrying: maybe the monster is carrying two but
                // only the first is unthrowable
                let mut pack = self.minvent(mon).into_iter();
                pack.find(|id| self.otyp(*id) == Some(kind) && not_cursed(id))
            } else {
                // Don't throw a cursed weapon-in-hand or an artifact
                self.oselect(mon, kind).filter(|otmp| {
                    self.arena.items[*otmp].artifact_id.is_none() && Some(*otmp) != welded
                })
            };
            if found.is_some() {
                return (found, propellor);
            }
        }
        (None, propellor)
    }

    /// C's `gp.propellor` for a missile of the kind. `welded`: the weapon the
    /// monster cannot let go.
    // C: part of select_rwep (weapon.c)
    fn propellor_for(&self, mon: ActorId, kind: K, welded: Option<ItemId>) -> Launcher {
        let Some((skill, true)) = item_skill_id(kind) else {
            return Launcher::NoneNeeded;
        };
        let launchers: &[K] = match skill {
            Skill::Bow => &[K::YUMI, K::ELVEN_BOW, K::BOW, K::ORCISH_BOW],
            Skill::Sling => &[K::SLING],
            Skill::Crossbow => &[K::CROSSBOW],
            _ => &[], // a dart or a shuriken: hands will do
        };
        let launcher = launchers.iter().find_map(|k| self.oselect(mon, *k));
        let tried = self.arena.actors[mon].mon.weapon_check == NO_WEAPON_WANTED;
        if tried && welded.is_some_and(|w| Some(w) != launcher) {
            return Launcher::Missing;
        }
        match launcher {
            Some(id) => Launcher::Item(id),
            None if launchers.is_empty() => Launcher::NoneNeeded,
            None => Launcher::Missing,
        }
    }

    /// C `select_hwep(mtmp)`: the hand-to-hand weapon.
    // C: weapon.c select_hwep
    pub fn select_hwep(&self, mon: ActorId) -> Option<ItemId> {
        let m = &self.arena.actors[mon];
        let data = self.ruleset.monster_for_actor(m)?;
        let worn = |mask: WornMask| m.mon.misc_worn_check & mask.bits() != 0;
        // only strong monsters can wield big (esp. long) weapons
        let both_hands = strongmonst(data) && !worn(WornMask::W_ARMS);
        // prefer artifacts to everything else
        let artifact = self.minvent(mon).into_iter().find(|otmp| {
            self.oclass(*otmp) == Some(ItemClass::Weapon)
                && self.arena.items[*otmp].artifact_id.is_some()
                // not modelled: touch_artifact, an artifact that refuses the
                // monster (artifact.c:908, M7)
                && (both_hands || !self.bimanual(Some(*otmp)))
        });
        if artifact.is_some() {
            return artifact;
        }
        let favorite = if is_giant(data) {
            Some(K::CLUB) // giants just love to use clubs
        } else if data.id == Some(Pm::BALROG) && self.uwep().is_some() {
            Some(K::BULLWHIP)
        } else {
            None
        };
        if let Some(otmp) = favorite.and_then(|kind| self.oselect(mon, kind)) {
            return Some(otmp);
        }
        HWEP.iter().find_map(|&kind| {
            let bare = kind == K::CORPSE && !worn(WornMask::W_ARMG);
            if bare && !self.mon_resists_elem(mon, Prop::StoneRes) {
                return None;
            }
            let can = self.can_hold(mon, kind, both_hands);
            can.then(|| self.oselect(mon, kind)).flatten()
        })
    }
}
