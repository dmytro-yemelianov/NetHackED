//! A blow with what is no weapon: boulders, mirrors, corpses, eggs, garlic,
//! and the rest by its weight (C uhitm.c `hmon_hitmon_misc_obj`). What bursts
//! is in `splash.rs`.

use nethacked_arena::ItemId;
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::mondata::{is_undead, touch_petrifies};
use nethacked_data::{pmname, ItemKindId as K, Material, MonGender, MonsterSpeciesId as M, Prop};
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{EggBlow, Messages};
use nethacked_types::ItemClass;

use super::{HitData, Hmon};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::object_timers::ObjectTimerTarget;
use crate::weapon::{Target, WeaponObj};
use crate::world::{say, SimulationWorld};

/// C `explode`'s type of a pyrolisk's egg.
const PYROLISK_EGG: i32 = -11;

impl SimulationWorld {
    /// C `hmon_hitmon_misc_obj(hmd, mon, obj)`: `obj` is neither a weapon nor
    /// a potion.
    // C: uhitm.c hmon_hitmon_misc_obj
    pub(super) fn hmon_hitmon_misc_obj(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        match obj.otyp {
            Some(K::BOULDER | K::HEAVY_IRON_BALL | K::IRON_CHAIN) => {
                hmd.dmg = self.dmgval(obj, mon);
            }
            Some(K::MIRROR) => {
                if self.breaktest(obj.id) {
                    let mirror = self.ysimple_name(obj.id);
                    say(events, &Messages::mirror_breaks(&mirror, self.locale));
                    self.change_luck(-2);
                    self.useup(obj.id);
                    (hmd.get_dmg_bonus, hmd.hittxt) = (false, true);
                }
                hmd.dmg = 1;
            }
            Some(K::CORPSE) => self.hit_with_corpse(hmd, obj, mon, events),
            Some(K::EGG) => self.hit_with_egg(hmd, obj, mon, events),
            Some(K::CLOVE_OF_GARLIC) => {
                // no effect against demons
                let undead = self.mdat(mon.id).is_some_and(is_undead);
                if undead || self.is_vampshifter(mon.id) {
                    let fleetime = self.d(2, 4) as i32;
                    self.monflee(mon.id, fleetime, false, true, events);
                }
                hmd.dmg = 1;
            }
            _ if self.hmon_hitmon_splash(hmd, obj, mon, events) => {}
            _ => self.hit_by_weight(hmd, obj, mon),
        }
    }

    /// `munstone`, else `minstapetrify`: the hit ends here unless `mon` is proof
    /// against stone.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn hit_petrifies(&mut self, hmd: &mut HitData, mon: &Target, events: &mut Vec<GameEvent>) {
        if !self.munstone(mon.id, true, events) {
            self.minstapetrify(mon.id, true, events);
        }
        if !self.resists_elem(mon.id, Prop::StoneRes) {
            // note: hp may be <= 0 even if munstone() gave true
            hmd.doreturn = Some(!self.deadmonster(mon.id));
        }
    }

    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn hit_with_corpse(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let of = self.corpsenm(obj.id).map(|m| &self.ruleset.monsters[m]);
        if !of.is_some_and(touch_petrifies) {
            hmd.dmg = of.map_or(0, |d| crate::throw::msize(d.size)) + 1;
            return;
        }
        (hmd.dmg, hmd.hittxt) = (1, true);
        let dknown = self.arena.items[obj.id].obj.dknown;
        let cxn = Cxn {
            pfx_the: dknown,
            article: !dknown,
            ..Cxn::default()
        };
        let corpse = self.corpse_xname(obj.id, "", cxn);
        let who = self.monster_view(mon.id);
        let line = Messages::hit_with_corpse(&who, &corpse, self.locale);
        say(events, &line);
        self.observe_object(obj.id);
        self.hit_petrifies(hmd, mon, events);
    }

    /// An egg is always either used up or transformed.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn hit_with_egg(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        hmd.dmg = 1; // nominal physical damage
        if self.uwep() == Some(obj.id) {
            self.marks.unweapon = true;
        }
        (hmd.get_dmg_bonus, hmd.hittxt) = (false, true);
        let (cnt, known) = {
            let item = &self.arena.items[obj.id];
            (item.quantity, item.obj.known)
        };
        let of = self.corpsenm(obj.id).map(|m| &self.ruleset.monsters[m]);
        let (laid, petrifies) = (obj.spe != 0, of.is_some_and(touch_petrifies));
        let (hatches, species) = (of.is_some(), of.and_then(|d| d.id));
        if laid && hatches {
            self.change_luck(-(cnt.min(5) as i32));
        }
        let name = species.map(|id| pmname(id, MonGender::Neutral));
        let eggs = EggBlow {
            cnt,
            known: name.filter(|_| known),
        };
        let who = self.monster_view(mon.id);
        if petrifies {
            let line = Messages::hit_with_petrifying_eggs(&who, eggs, self.locale);
            say(events, &line);
            self.useup_eggs(hmd, obj.id);
            self.hit_petrifies(hmd, mon, events);
            return;
        }
        say(events, &Messages::hit_with_eggs(&who, eggs, self.locale));
        if self.mdat(mon.id).is_some_and(touch_petrifies) && !self.stale_egg(obj.id) {
            say(events, Messages::eggs_not_alive(cnt, self.locale));
            self.egg_turns_to_rock(hmd, obj.id, mon, events);
        } else if species == Some(M::PYROLISK) {
            self.useup_eggs(hmd, obj.id);
            let dam = self.d(3, 6) as i32;
            self.explode(mon.at, PYROLISK_EGG, dam, 0, EXPL_FIERY, events);
            hmd.doreturn = Some(!self.deadmonster(mon.id));
        } else {
            say(events, Messages::egg_splat(self.locale));
            self.useup_eggs(hmd, obj.id);
            self.exercise(Attr::Wis, false, events);
        }
    }

    /// C `useup_eggs(o)`: the whole stack is gone.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn useup_eggs(&mut self, hmd: &HitData, obj: ItemId) {
        match hmd.thrown {
            Hmon::Melee => self.useupall(obj),
            _ => self.obfree(obj),
        }
    }

    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn egg_turns_to_rock(
        &mut self,
        hmd: &HitData,
        obj: ItemId,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
        self.set_otyp(obj, K::ROCK);
        let item = &mut self.arena.items[obj];
        item.enchantment = 0;
        let state = &mut item.obj;
        (state.known, state.dknown, state.bknown) = (false, false, false);
        self.arena.items[obj].weight = self.weight(obj);
        if hmd.thrown != Hmon::Melee {
            self.place_object_with(obj, mon.at, events);
        }
    }

    /// Non-weapons can damage because of their weight, but not too much;
    /// vegetables and paper that is no book do none.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn hit_by_weight(&mut self, hmd: &mut HitData, obj: &WeaponObj, mon: &Target) {
        let soft = matches!(obj.material, Material::Veggy | Material::Paper);
        if soft && obj.class != ItemClass::Spellbook {
            (hmd.dmg, hmd.get_dmg_bonus) = (0, false);
            return;
        }
        hmd.dmg = match obj.owt.div_ceil(100) {
            0 | 1 => 1,
            heavy => (self.rnd(heavy) as i32).min(6),
        };
        // a wet towel has a modest bonus by its wetness
        if obj.otyp == Some(K::TOWEL) && obj.spe > 0 {
            let doubld = mon.species == Some(M::IRON_GOLEM);
            hmd.dmg += obj.spe * if doubld { 2 } else { 1 };
            // not capped at 6
            hmd.dmg = self.rnd(hmd.dmg as u32) as i32;
            // usually lose some wetness, after the hit message
            hmd.dryit = self.rn2(obj.spe as u32 + 1) > 0;
        }
        // things like silver wands can arrive here
        if obj.material == Material::Silver && mon.hates_silver {
            hmd.dmg += self.rnd(20) as i32;
            (hmd.silvermsg, hmd.silverobj) = (true, true);
        }
        if obj.blessed && mon.hates_blessings {
            hmd.dmg += self.rnd(4) as i32;
        }
    }

    /// C `shade_aware(obj)`: what affects shades, or is dealt with elsewhere
    /// when it comes to them.
    // C: uhitm.c shade_aware
    pub(super) fn shade_aware(obj: &WeaponObj) -> bool {
        // dmgval handles the first three; silver in the mirror's surface;
        // garlic causes shades to flee
        matches!(
            obj.otyp,
            Some(K::BOULDER | K::HEAVY_IRON_BALL | K::IRON_CHAIN | K::MIRROR | K::CLOVE_OF_GARLIC)
        ) || obj.material == Material::Silver
    }
}
