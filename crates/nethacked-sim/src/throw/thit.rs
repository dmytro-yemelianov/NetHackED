//! A missile reaches a monster: C `thitmonst`, `omon_adj`, `tmiss`,
//! `should_mulch_missile` and the thrown hit (`hmon`).

use nethacked_arena::{ActorId, ActorRecord, ItemId, MApType};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{mondata, ItemKindId as K, Material, MonsterSize, MonsterSpeciesId, RaceId};
use nethacked_i18n::{Inside, Messages};
use nethacked_types::{Coord, ItemClass, Skill};

use super::Shot;
use crate::actions::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::mon_types::DogFood;
use crate::uhitm::Hmon;
use crate::weapon::{ammo_and_launcher, is_ammo, is_missile, is_weptool, Target, WeaponObj};
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// C `msize` (MZ_TINY 0 .. MZ_HUGE 4, MZ_GIGANTIC 7).
fn msize(size: MonsterSize) -> i32 {
    match size {
        MonsterSize::Tiny => 0,
        MonsterSize::Small => 1,
        MonsterSize::Medium => 2,
        MonsterSize::Large => 3,
        MonsterSize::Huge => 4,
        MonsterSize::Gigantic => 7,
    }
}

impl SimulationWorld {
    /// `obj` flies at `mon`: to-hit, then the hit or the miss; the engulfer
    /// the hero is inside is hit for sure. Returns whether the object is
    /// gone. Not modelled: the quest leader catching the quest artifact
    /// (M7); the heavy iron ball and a boulder (M6, M7); eggs, cream pies
    /// and venom (`hmon_hitmon_misc_obj` on a non-weapon: objects, M7); a potion's
    /// `potionhit` (M7); `passive_obj` (U-20); `cutworm` (U-08).
    // C: dothrow.c thitmonst
    pub(crate) fn thitmonst(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(defender) = self.arena.actors.get(mon).cloned() else {
            return false;
        };
        let Some(wobj) = self.weapon_obj(obj) else {
            return false;
        };
        // not modelled: HMON_APPLIED (use_pole, M7) and HMON_KICKED (M7)
        let target = self.weapon_target(&defender);
        let guaranteed_hit = self.engulfing_u(mon);
        let mut tmp = self.thitmonst_tmp(mon, &defender, &wobj, &target);
        if self.is_gift_to_unicorn(&defender, &wobj) {
            return self.unicorn_catches((mon, &defender), &wobj, shot, events);
        }
        let dex = self.acurr(Attr::Dex);
        let dieroll = self.rnd(20) as i32;
        let weaponlike = matches!(wobj.class, ItemClass::Weapon | ItemClass::Gem)
            || is_weptool(wobj.class, wobj.skill);
        if weaponlike {
            tmp += self.thrown_weapon_hit(&wobj, shot, &target);
            if tmp >= dieroll {
                let wasthrown = shot.thrown.is_some();
                let chopper = wobj.skill.is_some_and(|(s, _)| s == Skill::Axe);
                self.hmon_thrown(mon, &wobj, &target, shot, events);
                self.cut_thrown_worm(mon, shot.bhitpos, chopper, events); // dothrow.c:2207
                self.exercise(Attr::Dex, true, events);
                if wasthrown && shot.thrown.is_none() {
                    return true;
                }
                if self.mulch_missile(obj, &wobj, shot, events) {
                    return true;
                }
            } else {
                self.tmiss(&wobj, &defender, shot, true, events);
            }
        } else if matches!(
            wobj.otyp,
            Some(K::EGG | K::CREAM_PIE | K::BLINDING_VENOM | K::ACID_VENOM)
        ) && (guaranteed_hit || dex > self.rnd(25) as i32)
        {
            // not modelled: hmon_hitmon_misc_obj's effects (M7); hmon uses it up
            self.hmon_thrown(mon, &wobj, &target, shot, events);
            self.arena.destroy_item(obj);
            return true;
        } else if wobj.class == ItemClass::Potion && (guaranteed_hit || dex > self.rnd(25) as i32) {
            // not modelled: potionhit (M7); the potion is used up
            self.arena.destroy_item(obj);
            return true;
        } else {
            return self.thrown_treat(mon, &wobj, &defender, guaranteed_hit, shot, events);
        }
        false
    }

    /// dothrow.c:2219-2224: a broken missile is gone, billed first in a shop.
    // C: part of `thitmonst` (dothrow.c)
    fn mulch_missile(
        &mut self,
        obj: ItemId,
        wobj: &WeaponObj,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.should_mulch_missile(wobj) {
            return false;
        }
        if self.hero_rooms.ushops[0] != 0 || self.is_unpaid(obj) {
            self.check_shop_obj(obj, shot.bhitpos, true, events);
        }
        self.obfree(obj);
        true
    }

    /// The end of `thitmonst`: food that a domestic animal, or a pet that
    /// likes it, takes (`tamedog`), else the engulfer's inside, else a miss.
    /// Returns whether the object is gone.
    // C: dothrow.c thitmonst
    fn thrown_treat(
        &mut self,
        mon: ActorId,
        wobj: &WeaponObj,
        defender: &ActorRecord,
        guaranteed_hit: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.check_shop_obj(wobj.id, self.hero_coord(), false, events);
        let treat = self.befriend_with_obj(mon, wobj.id)
            || (defender.tameness > 0 && self.dogfood(mon, wobj.id) <= DogFood::Accfood);
        if !treat && guaranteed_hit {
            return self.vanishes_inside(mon, wobj.id, events);
        } else if !treat {
            self.tmiss(wobj, defender, shot, true, events);
            return false;
        }
        if self.tamedog(mon, Some(wobj.id), true, events) {
            return true;
        }
        self.tmiss(wobj, defender, shot, false, events);
        let m = &mut self.arena.actors[mon].mon;
        m.msleeping = false;
        m.mstrategy &= !STRAT_WAITMASK;
        false
    }

    /// The missile thrown inside an engulfer vanishes into it (dothrow.c: 2276-2299).
    // C: dothrow.c thitmonst
    fn vanishes_inside(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        // this assumes that guaranteed_hit is due to swallowing
        self.wakeup(mon, true, events);
        let md = self.mdat(mon).cloned();
        let corpse = self
            .corpsenm(obj)
            .filter(|_| self.otyp(obj) == Some(K::CORPSE));
        let petrifies = corpse.is_some_and(|m| mondata::touch_petrifies(&self.ruleset.monsters[m]));
        if petrifies && md.as_ref().is_some_and(mondata::is_animal) {
            self.minstapetrify(mon, true, events);
            // Don't leave a cockatrice corpse available in a statue
            if !self.plight.uswallow {
                self.delobj(obj, events);
                return true;
            }
        }
        let md = md.as_ref();
        let inside = match (
            md.is_some_and(mondata::digests),
            md.is_some_and(mondata::is_whirly),
        ) {
            (true, _) => Inside::Entrails,
            (false, true) => Inside::Currents,
            (false, false) => Inside::Bare,
        };
        let into = self.engulfer_inside(mon, inside);
        let view = self.observed_view(obj);
        let line = Messages::vanishes_into(&view, self.whose(obj), &into, self.locale);
        say(events, &line);
        false
    }

    /// C `befriend_with_obj(ptr, obj)` (mondata.h:255): a banana for a monkey
    /// or an ape; food for a domestic animal, only vegetables or a lichen for
    /// a unicorn.
    fn befriend_with_obj(&self, mon: ActorId, obj: ItemId) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let otyp = self.otyp(obj);
        if matches!(
            ptr.id,
            Some(MonsterSpeciesId::MONKEY | MonsterSpeciesId::APE)
        ) {
            return otyp == Some(K::BANANA);
        }
        let lichen = otyp == Some(K::CORPSE)
            && self.species_of(obj).and_then(|d| d.id) == Some(MonsterSpeciesId::LICHEN);
        mondata::is_domestic(ptr)
            && self.arena.items[obj].class == ItemClass::Food
            && (ptr.glyph != 'u' || self.material(obj) == Material::Veggy || lichen)
        // S_UNICORN
    }

    /// The to-hit base of a missile at `mon` before the die (dothrow.c
    /// thitmonst: Luck, AC, the rings of increase accuracy, level, Dex,
    /// distance, gloves, the target's size and speed, an Elf against an
    /// orc, and the sure hit on the engulfer the hero is inside).
    fn thitmonst_tmp(
        &mut self,
        mon: ActorId,
        defender: &ActorRecord,
        wobj: &WeaponObj,
        target: &Target,
    ) -> i32 {
        let level = self
            .arena
            .actors
            .get(self.player_id)
            .map_or(1, |p| p.level as i32);
        let mut tmp = -1 + self.player_luck + self.find_mac(mon) + self.progress.uhitinc + level;
        let dex = self.acurr(Attr::Dex);
        tmp += match dex {
            ..4 => -3,
            4..6 => -2,
            6..8 => -1,
            14.. => dex - 14,
            _ => 0,
        };
        let dist = self.hero_coord().chebyshev_distance(defender.coord) as i32;
        tmp += (3 - dist).max(-4);
        tmp += self.bow_glove_penalty();
        tmp += self.omon_adj(mon, wobj, target, true);
        let orc = self
            .ruleset
            .monster_for_actor(defender)
            .is_some_and(nethacked_data::mondata::is_orc);
        if orc && self.hero_race == RaceId::Elf {
            tmp += 1;
        }
        if self.engulfing_u(mon) {
            tmp += 1000; // Guaranteed hit
        }
        tmp
    }

    /// Gauntlets on a bow hand (dothrow.c:2057-2071).
    fn bow_glove_penalty(&self) -> i32 {
        let bow = self
            .uwep()
            .and_then(|w| self.weapon_obj(w))
            .is_some_and(|w| w.skill == Some((Skill::Bow, false)));
        let gloves = self
            .worn_in(ArmorSlot::Gloves)
            .and_then(|g| self.weapon_obj(g));
        match gloves.and_then(|g| g.otyp) {
            Some(K::GAUNTLETS_OF_POWER) if bow => -2,
            Some(K::GAUNTLETS_OF_FUMBLING) if bow => -3,
            _ => 0,
        }
    }

    /// The to-hit terms of a thrown weapon, ammunition or gem
    /// (dothrow.c:2156-2191). Not modelled: an artifact launcher's
    /// `spec_abon` (M7); the Samurai's yumi (not an engine role).
    fn thrown_weapon_hit(&self, wobj: &WeaponObj, shot: &Shot, _mon: &Target) -> i32 {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let mut tmp = 0;
        if is_ammo(wobj.class, wobj.skill) {
            match uwep.as_ref().filter(|u| ammo_and_launcher(wobj, Some(u))) {
                None => tmp -= 4,
                Some(u) => {
                    tmp += u.spe - u.erosion;
                    tmp += self.weapon_hit_bonus(Some(u));
                    let bow = u.skill == Some((Skill::Bow, false));
                    if self.hero_race == RaceId::Elf && bow && self.hero.polymorph.is_none() {
                        tmp += 1;
                        if u.otyp == Some(K::ELVEN_BOW) {
                            tmp += 1;
                        }
                    }
                }
            }
        } else {
            if wobj.otyp == Some(K::BOOMERANG) {
                tmp += 4;
            } else if super::flight::throwing_weapon(wobj) {
                tmp += 2;
            } else if shot.thrown == Some(wobj.id) {
                tmp -= 2;
            }
            tmp += self.weapon_hit_bonus(Some(wobj));
        }
        tmp
    }

    /// How easy `mon` is to hit with `obj`: its size, a sleeping or
    /// immobile target, the missile. A target that notices (`mon_notices`,
    /// the hero's throw) may come out of paralysis.
    // C: dothrow.c omon_adj
    pub(crate) fn omon_adj(
        &mut self,
        mon: ActorId,
        obj: &WeaponObj,
        target: &Target,
        mon_notices: bool,
    ) -> i32 {
        let m = &self.arena.actors[mon];
        let def = self.ruleset.monster_for_actor(m);
        let mut tmp = def.map_or(0, |d| msize(d.size) - msize(MonsterSize::Medium));
        if m.mon.msleeping {
            tmp += 2;
        }
        let mmove = def.map_or(0, |d| d.speed);
        if !m.mon.mcanmove || mmove == 0 {
            tmp += 4;
            if mon_notices && mmove != 0 && self.rn2(10) == 0 {
                let m = &mut self.arena.actors[mon].mon;
                m.mcanmove = true;
                m.mfrozen = 0;
            }
        }
        // some objects are more likely to hit than others
        let weaponlike = matches!(obj.class, ItemClass::Weapon | ItemClass::Gem)
            || is_weptool(obj.class, obj.skill);
        match obj.otyp {
            // not modelled: the hero's own ball, `uball` (M7)
            Some(K::HEAVY_IRON_BALL) => tmp += 2,
            Some(K::BOULDER) => tmp += 6,
            _ if weaponlike => tmp += self.hitval(obj, target),
            _ => {}
        }
        tmp
    }

    /// The thrown object misses `mon`.
    // C: dothrow.c tmiss
    pub(super) fn tmiss(
        &mut self,
        obj: &WeaponObj,
        mon: &nethacked_arena::ActorRecord,
        shot: &Shot,
        maybe_wakeup: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let name = self.obj_name_observe(obj.id);
        let ordinal = shot.ordinal(obj.otyp);
        // not "misses the mimic": one that looks like an object or furniture
        let ap = mon.mon.m_ap_type;
        let seen = matches!(ap, MApType::Nothing | MApType::Monster);
        let line = if self.canseemon(mon) && seen {
            let target = self.mon_nam(mon);
            Messages::missile_misses(name.obj(), ordinal, &target, self.locale)
        } else {
            Messages::missile_misses_unseen(name.obj(), name.whose(), ordinal, self.locale)
        };
        say(events, &line);
        events.push(GameEvent::AttackMissed {
            attacker: self.player_id,
            target: self.actor_at(mon.coord).unwrap_or(self.player_id),
        });
        if maybe_wakeup && self.rn2(3) == 0 {
            if let Some(id) = self.actor_at(mon.coord) {
                self.wakeup(id, true, events);
            }
        }
    }

    /// Whether a missile that hit breaks (`obfree`). Not modelled:
    /// `svc.context.mon_moving` (always the hero's).
    // C: dothrow.c should_mulch_missile
    pub(crate) fn should_mulch_missile(&mut self, obj: &WeaponObj) -> bool {
        let magic = self
            .arena
            .items
            .get(obj.id)
            .and_then(|i| resolve_item_def(i, &self.ruleset))
            .is_some_and(|d| d.oc_magic);
        let missile = is_ammo(obj.class, obj.skill) || is_missile(obj.class, obj.skill);
        if !missile || obj.otyp == Some(K::BOOMERANG) || magic {
            return false;
        }
        let chance = 3 + obj.erosion - obj.spe;
        let mut broken = if chance > 1 {
            self.rn2(chance as u32) != 0
        } else {
            self.rn2(4) == 0
        };
        let mon_moving = self.attack.mon_moving;
        if obj.blessed
            && (if mon_moving {
                self.rn2(3) == 0
            } else {
                self.rnl(4) == 0
            })
        {
            broken = false;
        }
        // Flint and hard gems don't break easily
        let tough = obj.class == ItemClass::Gem && obj.otyp.is_some_and(|k| self.oc_tough(k));
        if (tough || obj.otyp == Some(K::FLINT)) && self.rn2(2) == 0 {
            broken = false;
        }
        broken
    }

    /// C `thitmonst`'s `if (hmon(..)) { if (mon->wormno) cutworm(..) }`: the
    /// hit monster, if it lives and is a long worm, is cut where it was hit
    /// (`gb.bhitpos`, `at`): never on the head.
    // C: dothrow.c thitmonst
    fn cut_thrown_worm(
        &mut self,
        mon: ActorId,
        at: Coord,
        chopper: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(m) = self.arena.actors.get(mon).filter(|m| !m.is_dead) else {
            return;
        };
        if m.mon.wormno != 0 {
            self.cutworm(mon, at, chopper, events);
        }
    }

    /// C `hmon(mon, obj, HMON_THROWN, dieroll)` for a thrown weapon: the
    /// damage, C's hit line (`hit(mshot_xname(obj), mon, exclam(dmg))`),
    /// then the kill or the waking.
    // C: uhitm.c hmon_hitmon_msg_hit
    fn hmon_thrown(
        &mut self,
        mon: ActorId,
        wobj: &WeaponObj,
        target: &Target,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) {
        let anger_guards = self.anger_guards(mon);
        // hittxt: thitmonst says the missile's line
        let (damage, _) = self.hmon_hitmon(Some(wobj), target, Hmon::Thrown, 0, events);
        let lethal = match self.arena.actors.get_mut(mon) {
            Some(m) => {
                m.hp = m.hp.saturating_sub(damage);
                m.is_dead = m.hp == 0;
                m.is_dead
            }
            None => false,
        };
        events.push(GameEvent::AttackLanded {
            attacker: self.player_id,
            target: mon,
            damage,
            lethal,
        });
        self.hmon_hitmon_pet(mon, damage, lethal, events);
        let ordinal = shot.ordinal(wobj.otyp);
        if !lethal || ordinal.is_some() {
            let name = self.obj_name_observe(wobj.id);
            self.attack.bhitpos = Some(shot.bhitpos); // C gb.bhitpos
            let who = self.hit_target(mon);
            let it = who == Messages::ray_it(self.locale);
            let force = if damage <= 4 || it { "." } else { "!" };
            let line = Messages::missile_hits(name.obj(), ordinal, &who, force, self.locale);
            say(events, &line);
        }
        if lethal {
            self.hero_blow_kills(mon, Some(wobj.id), events);
        } else {
            self.wakeup(mon, true, events);
        }
        self.hmon_after(mon, anger_guards, events);
    }

    /// C `throwit`: a shopkeeper snatches up a pick-axe thrown at him.
    // C: dothrow.c throwit
    pub(super) fn shk_snatches_pick(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let isshk = self.arena.actors.get(mon).is_some_and(|a| a.mon.isshk);
        if !isshk || !self.is_tool_of(obj, Skill::PickAxe) {
            return false;
        }
        if self.cansee(at) {
            let name = self.obj_name_observe(obj);
            let line = Messages::snatches_up(&self.monster_view(mon), name.obj(), self.locale);
            say(events, &line);
        }
        if self.hero_rooms.ushops[0] != 0 || self.is_unpaid(obj) {
            self.check_shop_obj(obj, at, false, events);
        }
        self.mpickobj(mon, obj, events);
        true
    }
}
