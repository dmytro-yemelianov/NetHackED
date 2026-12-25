//! A hit with a weapon (C `uhitm.c` `hmon_hitmon_weapon` and its ranged
//! and melee halves).

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, Material, RaceId, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass, Skill};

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
            self.hmon_hitmon_weapon_melee(hmd, obj, mon, uwep.as_ref(), events);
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
            self.uwepgone(events);
        }
        self.useup(obj.id);
    }

    // not modelled: a two-hander shattering the target's weapon on a
    // dieroll of 2, with `obj_resists`, `setmnotwielded`, `Yobjnam2`,
    // `Monnam`, `mon_nam`, `m_useupall` and `monflee` (M7b); poison,
    // of a weapon and of one that is permapoisoned (M7b);
    // a lit artifact light on a monster that hates it, `mon_hates_light`
    // and its line (M7)
    // C: uhitm.c hmon_hitmon_weapon_melee
    fn hmon_hitmon_weapon_melee(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        uwep: Option<&WeaponObj>,
        events: &mut Vec<GameEvent>,
    ) {
        hmd.use_weapon_skill = true;
        hmd.dmg = self.dmgval(obj, mon);
        // a minimal hit doesn't exercise proficiency
        hmd.train_weapon_skill = hmd.dmg > 1;
        let hand_to_hand = hmd.thrown == Hmon::Melee;
        // Healer with anatomy knowledge
        let knife = obj.class == ItemClass::Weapon && obj.skill == Some((Skill::Knife, false));
        if self.role_is(RoleId::Healer) && hand_to_hand && knife {
            let died = mon.species.and_then(|s| self.ending.died.get(&s).copied());
            hmd.dmg += i32::from(died.unwrap_or(0) / 6).min(3);
        }
        self.backstab(hmd, obj, mon, events);
        let ammo = is_ammo(obj.class, obj.skill);
        if hmd.thrown == Hmon::Thrown && (ammo || is_missile(obj.class, obj.skill)) {
            if let Some(u) = uwep.filter(|u| ammo_and_launcher(obj, Some(u))) {
                // elves and samurai do extra damage using their own bows with their own arrows
                let own = |arrow, bow| obj.otyp == Some(arrow) && u.otyp == Some(bow);
                let ya = self.role_is(RoleId::Samurai) && own(K::YA, K::YUMI);
                let elven = self.hero_race == RaceId::Elf && own(K::ELVEN_ARROW, K::ELVEN_BOW);
                hmd.dmg += i32::from(ya || elven);
                hmd.train_weapon_skill = hmd.dmg > 0;
            }
        }
    }

    /// Elves and Samurai are highly trained with bows, more so with their own; polymorphing
    /// won't make her a bow expert.
    // C: part of dothrow.c thitmonst
    pub(crate) fn trained_with_bow(&self, bow: &WeaponObj) -> i32 {
        let elf = self.hero_race == RaceId::Elf;
        let samurai = self.role_is(RoleId::Samurai);
        let own_form =
            !self.hero.upolyd() || self.youmonst_data().is_some_and(|d| self.your_race(d));
        if !(elf || samurai) || !own_form || bow.skill != Some((Skill::Bow, false)) {
            return 0;
        }
        let own_bow =
            (elf && bow.otyp == Some(K::ELVEN_BOW)) || (samurai && bow.otyp == Some(K::YUMI));
        1 + i32::from(own_bow)
    }

    /// The special attack of `hmon_hitmon_weapon_melee`: a Rogue strikes a
    /// fleeing or helpless monster from behind, for `rnd(u.ulevel)` more.
    // C: uhitm.c hmon_hitmon_weapon_melee
    fn backstab(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let hand_to_hand = hmd.thrown == Hmon::Melee;
        let mid = self.m_at(mon.at);
        // Cleaver can hit up to three targets at once
        let cleaver = hand_to_hand && obj.artifact.as_deref() == Some("ART_CLEAVER");
        let stuck = mid.is_some() && mid == self.plight.ustuck;
        if !hmd.train_weapon_skill || stuck || self.worn().twoweap() || cleaver {
            return; // no special bonuses
        }
        let Some(mid) = mid.filter(|m| self.backstabbable(*m)) else {
            return;
        };
        if self.role_is(RoleId::Rogue) && !self.hero.upolyd() && hand_to_hand {
            let line =
                Messages::strike_from_behind(&self.mon_nam(&self.arena.actors[mid]), self.locale);
            crate::world::say(events, &line);
            hmd.dmg += self.rnd(self.hero_level()) as i32;
            hmd.hittxt = true;
        }
    }

    /// C `backstabbable(mon)`: a solid monster the hero sees, fleeing or
    /// helpless.
    // C: uhitm.c backstabbable
    fn backstabbable(&self, mon: ActorId) -> bool {
        use nethacked_data::mondata::{amorphous, is_whirly, noncorporeal};
        let Some(d) = self.mdat(mon) else {
            return false;
        };
        let m = &self.arena.actors[mon];
        !amorphous(d)
            && !is_whirly(d)
            && !noncorporeal(d)
            && !matches!(d.glyph, 'b' | 'e' | 'F')
            && self.canseemon(m)
            && (m.is_fleeing || self.mon_helpless(mon))
    }
}
