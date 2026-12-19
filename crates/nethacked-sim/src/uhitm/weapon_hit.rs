//! A hit with a weapon (C `uhitm.c` `hmon_hitmon_weapon` and its ranged
//! and melee halves).

use nethacked_data::{ItemKindId as K, Material, RaceId};
use nethacked_types::Coord;

use super::{HitData, Hmon};
use crate::events::GameEvent;
use crate::weapon::{
    ammo_and_launcher, is_ammo, is_launcher, is_missile, is_pole, Target, WeaponObj,
};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// A hit with a weapon: a launcher, a missile or ammunition in hand, a
    /// polearm when not riding, or ammunition not fired from its launcher
    /// hits as a ranged weapon.
    // C: uhitm.c hmon_hitmon_weapon
    pub(super) fn hmon_hitmon_weapon(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let in_hand = hmd.thrown == Hmon::Melee;
        let snickersnee = obj.artifact.as_deref() == Some("ART_SNICKERSNEE");
        let uwep = self.uwep().and_then(|id| self.weapon_obj(id));
        let ammo = is_ammo(obj.class, obj.skill);
        if is_launcher(obj.class, obj.skill)
            || (in_hand && (is_missile(obj.class, obj.skill) || ammo))
            || (in_hand && self.hero.mount.is_none() && is_pole(obj) && !snickersnee)
            || (ammo && (hmd.thrown != Hmon::Thrown || !ammo_and_launcher(obj, uwep.as_ref())))
        {
            self.hmon_hitmon_weapon_ranged(hmd, obj, mon, events);
        } else {
            self.hmon_hitmon_weapon_melee(hmd, obj, mon, uwep.as_ref());
        }
    }

    /// Only 1-2 points of damage and no skill; none to a shade unless
    /// silver. Not modelled: an artifact's glare at a shade (M7).
    // C: uhitm.c hmon_hitmon_weapon_ranged
    fn hmon_hitmon_weapon_ranged(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let silver = obj.material == Material::Silver;
        hmd.dmg = if mon.shade && !silver {
            0
        } else {
            self.rnd(2) as i32
        };
        if silver && mon.hates_silver {
            hmd.dmg += self.rnd(if hmd.dmg != 0 { 20 } else { 10 }) as i32;
        }
        if hmd.thrown == Hmon::Melee
            && Some(obj.id) == self.uwep()
            && obj.otyp == Some(K::BOOMERANG)
            && self.rnl(4) == 4 - 1
        {
            self.boomerang_splinters(obj, mon.at, events);
            hmd.hittxt = true;
            if !mon.shade {
                hmd.dmg += 1;
            }
        }
    }

    /// "As you hit it, your boomerang breaks into splinters."
    fn boomerang_splinters(&mut self, obj: &WeaponObj, mon_at: Coord, events: &mut Vec<GameEvent>) {
        let more_than_1 = obj.quan > 1;
        let mon = self.actor_at(mon_at).and_then(|m| self.arena.actors.get(m));
        let it = nethacked_i18n::monnam::unseen_monster(self.locale);
        let target = mon.map_or_else(|| it.to_string(), |m| self.mon_nam(m));
        let name = self.obj_name_observe(obj.id);
        let line = nethacked_i18n::Messages::boomerang_splinters(
            &target,
            more_than_1,
            name.obj(),
            self.locale,
        );
        crate::world::say(events, &line);
        if !more_than_1 {
            self.uwepgone();
        }
        self.useup(obj.id);
    }

    /// Not modelled: the Healer's anatomy bonus with a knife, the Rogue's
    /// backstab and a two-hander shattering the target's weapon (M7);
    /// poison (U-61). The Samurai's ya from a yumi is not an engine role.
    // C: uhitm.c hmon_hitmon_weapon_melee
    fn hmon_hitmon_weapon_melee(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        uwep: Option<&WeaponObj>,
    ) {
        hmd.use_weapon_skill = true;
        hmd.dmg = self.dmgval(obj, mon);
        // a minimal hit doesn't exercise proficiency
        hmd.train_weapon_skill = hmd.dmg > 1;
        let ammo = is_ammo(obj.class, obj.skill);
        if hmd.thrown == Hmon::Thrown && (ammo || is_missile(obj.class, obj.skill)) {
            if let Some(u) = uwep.filter(|u| ammo_and_launcher(obj, Some(u))) {
                let elven = obj.otyp == Some(K::ELVEN_ARROW) && u.otyp == Some(K::ELVEN_BOW);
                if self.hero_race == RaceId::Elf && elven {
                    hmd.dmg += 1;
                }
                hmd.train_weapon_skill = hmd.dmg > 0;
            }
        }
    }
}
