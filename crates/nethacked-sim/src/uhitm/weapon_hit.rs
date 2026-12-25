//! A hit with a weapon (C `uhitm.c` `hmon_hitmon_weapon` and its ranged
//! and melee halves).

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, Material, RaceId, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass, Skill, SkillLevel};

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
    /// silver or an artifact that glares at it.
    // C: uhitm.c hmon_hitmon_weapon_ranged
    fn hmon_hitmon_weapon_ranged(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let silver = obj.material == Material::Silver;
        hmd.dmg = if mon.shade && !self.shade_glare(obj.id) {
            0
        } else {
            self.rnd(2) as i32
        };
        if silver && mon.hates_silver {
            (hmd.silvermsg, hmd.silverobj) = (true, true);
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

    /// A hit with a weapon used as it should be.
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
        let hand_to_hand = self.hand_to_hand(hmd.thrown);
        // Healer with anatomy knowledge
        let knife = obj.class == ItemClass::Weapon && obj.skill == Some((Skill::Knife, false));
        if self.role_is(RoleId::Healer) && hand_to_hand && knife {
            let died = mon.species.and_then(|s| self.ending.died.get(&s).copied());
            hmd.dmg += i32::from(died.unwrap_or(0) / 6).min(3);
        }
        self.special_attack(hmd, obj, mon, events);
        if obj.artifact.is_some() && self.hmon_artifact(hmd, obj, mon, events) {
            return;
        }
        if obj.material == Material::Silver && mon.hates_silver {
            (hmd.silvermsg, hmd.silverobj) = (true, true);
        }
        hmd.lightobj = obj.lit && self.weapon_target(mon.id).hates_light;
        self.hmon_jousts(hmd, obj, mon.id);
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
            let item = &self.arena.items[obj.id];
            hmd.ispoisoned = item.poisoned && self.is_poisonable(item, obj.skill);
        }
        // permapoisoned is non-ammo/missile, limit the poison
        if self.permapoisoned(obj.id) && hmd.dieroll <= 5 {
            hmd.ispoisoned = true;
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

    /// `artifact_hit` in `hmon_hitmon_weapon_melee`: whether the hit ends
    /// there (`doreturn`).
    // C: uhitm.c hmon_hitmon_weapon_melee
    fn hmon_artifact(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let you = Some(self.player_id);
        if !self.artifact_hit(you, mon.id, obj.id, &mut hmd.dmg, hmd.dieroll, events) {
            return false;
        }
        if self.deadmonster(mon.id) {
            hmd.doreturn = Some(false); // artifact killed monster
        } else if hmd.dmg == 0 {
            hmd.doreturn = Some(true); // tried to behead a headless monster
        }
        hmd.hittxt = true;
        hmd.doreturn.is_some()
    }

    /// The special attacks of `hmon_hitmon_weapon_melee`: a Rogue strikes a
    /// fleeing or helpless monster from behind, for `rnd(u.ulevel)` more, and
    /// a skilled hero shatters a foe's weapon.
    // C: uhitm.c hmon_hitmon_weapon_melee
    fn special_attack(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let hand_to_hand = self.hand_to_hand(hmd.thrown);
        let mid = mon.id;
        // Cleaver can hit up to three targets at once
        let cleaver = hand_to_hand && obj.artifact.as_deref() == Some("ART_CLEAVER");
        let stuck = self.plight.ustuck == Some(mid);
        if !hmd.train_weapon_skill || stuck || self.worn().twoweap() || cleaver {
            return; // no special bonuses
        }
        let rogue = self.role_is(RoleId::Rogue) && !self.hero.upolyd() && hand_to_hand;
        if rogue && self.backstabbable(mid) {
            let line =
                Messages::strike_from_behind(&self.mon_nam(&self.arena.actors[mid]), self.locale);
            crate::world::say(events, &line);
            hmd.dmg += self.rnd(self.hero_level()) as i32;
            hmd.hittxt = true;
        } else if self.may_shatter(hmd, obj) {
            self.shatter_weapon(hmd, obj, mid, events);
        }
    }

    /// Whether the blow is one that may shatter a foe's weapon: the best roll
    /// but one, with a two-handed weapon (or a Samurai's katana) at Skilled.
    // C: part of `hmon_hitmon_weapon_melee` (uhitm.c)
    fn may_shatter(&self, hmd: &HitData, obj: &WeaponObj) -> bool {
        let katana = self.role_is(RoleId::Samurai)
            && obj.otyp == Some(K::KATANA)
            && self.worn.uarms.is_none();
        let skill = self.uwep_skill_type();
        hmd.dieroll == 2
            && self.uwep() == Some(obj.id)
            && obj.class == ItemClass::Weapon
            && (obj.bimanual || katana)
            && skill.is_some_and(|s| self.hero.skills.level(s) >= SkillLevel::Skilled)
    }

    /// "The orc's scimitar shatters from the force of your blow!"
    // C: part of `hmon_hitmon_weapon_melee` (uhitm.c)
    fn shatter_weapon(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(monwep) = self.arena.actors[mon].mon.mw else {
            return;
        };
        let worse =
            i32::from(self.greatest_erosion(obj.id)) - i32::from(self.greatest_erosion(monwep));
        let ochance = (50 + 15 * worse).max(0) as u32;
        if self.is_flimsy(monwep) || self.obj_resists(monwep, ochance, 100) {
            return;
        }
        self.setmnotwielded(mon, monwep, events);
        self.arena.actors[mon].mon.weapon_check = crate::mgear::NEED_WEAPON;
        let line = if self.canseemon(&self.arena.actors[mon]) {
            let name = self.yobjnam2_observe(monwep, Some("shatter"));
            Messages::shatters_from_blow(&name, self.locale)
        } else {
            let many = self.arena.items[monwep].quantity > 1;
            let who = self.monster_view(mon);
            Messages::its_weapon_shatters(&who, many, self.locale)
        };
        crate::world::say(events, &line);
        self.m_useupall(mon, monwep, events);
        // If someone just shattered MY weapon, I'd flee!
        if self.rn2(4) != 0 {
            let fleetime = self.d(2, 3) as i32;
            self.monflee(mon, fleetime, true, true, events);
        }
        hmd.hittxt = true;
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
