//! The hero's melee (C `uhitm.c`).

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_core::combat::{
    attack_hits, ordinary_hero_attribute_hit_bonus, ordinary_hero_strength_damage_bonus,
    to_hit_value,
};
use nethacked_types::{ArtifactKind, ItemClass};
use rand::RngCore;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::weapon::{is_ammo, is_launcher, is_missile, is_pole, is_weptool, Target, WeaponObj};
use crate::world::SimulationWorld;

/// C `struct _hitmon_data`: the fields of a hand-to-hand hit the engine has.
#[derive(Debug, Clone, Copy)]
struct HitData {
    dmg: i32,
    use_weapon_skill: bool,
    train_weapon_skill: bool,
    get_dmg_bonus: bool,
}

impl SimulationWorld {
    pub(crate) fn resolve_combat(
        &mut self,
        attacker_id: ActorId,
        defender_id: ActorId,
    ) -> Vec<GameEvent> {
        if attacker_id != self.player_id {
            return self.resolve_monster_attacks(attacker_id, defender_id).0;
        }
        let mut events = Vec::new();
        let Some(attacker) = self.arena.actors.get(attacker_id).cloned() else {
            return events;
        };
        let Some(defender) = self.arena.actors.get(defender_id).cloned() else {
            return events;
        };
        let weapon = self.uwep().and_then(|id| self.weapon_obj(id));
        let mon = self.weapon_target(&defender);
        let target_ac = self.defender_ac(defender_id, &defender);
        let to_hit = self.find_roll_to_hit(attacker.level, target_ac, weapon.as_ref(), &mon);
        // C hitum (uhitm.c:780): `mhit = tmp > rnd(20)`.
        let d20 = self.rnd(20);
        let hit = (attacker_id, &attacker, defender_id, &defender);
        if attack_hits(d20, to_hit) {
            // C hitum: `if (tmp > dieroll) exercise(A_DEX, TRUE)`.
            self.exercise(Attr::Dex, true, &mut events);
            let damage = self.hmon_hitmon(weapon.as_ref(), &mon, &mut events);
            let artifact = self.uwep_artifact();
            self.hero_lands_melee(hit, damage, artifact, &mut events);
        } else {
            self.push_miss(attacker_id, &attacker, defender_id, &defender, &mut events);
            // C missum (uhitm.c:5212-5213): `wakeup(mdef, TRUE)` -> setmangry.
            self.setmangry(defender_id, &mut events);
        }
        events
    }

    /// The hero's to-hit value against `mon` with `weapon` (`None`: bare
    /// hands): C's base terms the core has (`to_hit_value`, `abon`), then
    /// `hitval` and `weapon_hit_bonus` for the weapon attack. The other
    /// terms are listed at `to_hit_value`.
    // C: uhitm.c find_roll_to_hit
    fn find_roll_to_hit(
        &self,
        level: u32,
        target_ac: i32,
        weapon: Option<&WeaponObj>,
        mon: &Target,
    ) -> i32 {
        let mut tmp = to_hit_value(level as i32, self.player_luck, 0, 0, target_ac)
            .saturating_add(self.hero_attribute_hit_bonus(level));
        if let Some(w) = weapon {
            tmp += self.hitval(w, mon);
        }
        tmp + self.weapon_hit_bonus(weapon)
    }

    /// The damage of a landed hand-to-hand hit, with the skill's bonus and
    /// practice. Not modelled: poisoned weapons (`hmon_hitmon_poison`), and
    /// a shade's 0 damage and `shade_miss` (M7).
    // C: uhitm.c hmon_hitmon (the damage)
    fn hmon_hitmon(
        &mut self,
        obj: Option<&WeaponObj>,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) -> u32 {
        let mut hmd = HitData {
            dmg: 0,
            use_weapon_skill: false,
            train_weapon_skill: false,
            get_dmg_bonus: true,
        };
        self.hmon_hitmon_do_hit(&mut hmd, obj, mon);
        if hmd.dmg > 0 {
            self.hmon_hitmon_dmg_recalc(&mut hmd, obj, events);
        }
        if hmd.dmg < 1 {
            hmd.dmg = i32::from(hmd.get_dmg_bonus);
        }
        hmd.dmg as u32
    }

    // C: uhitm.c hmon_hitmon_do_hit
    fn hmon_hitmon_do_hit(&mut self, hmd: &mut HitData, obj: Option<&WeaponObj>, mon: &Target) {
        let Some(obj) = obj else {
            self.hmon_hitmon_barehands(hmd);
            return;
        };
        let weapon_class = matches!(obj.class, ItemClass::Weapon | ItemClass::Gem);
        if weapon_class || is_weptool(obj.class, obj.skill) {
            self.hmon_hitmon_weapon(hmd, obj, mon);
        } else {
            // not modelled: hmon_hitmon_potion and hmon_hitmon_misc_obj
            // (C's weight-based damage of a non-weapon, M4); the engine
            // rolls the item's die, else rnd(2).
            let die = if mon.big { obj.ldam } else { obj.sdam };
            let die = if die == 0 { 2 } else { die };
            hmd.dmg = self.rnd(die) as i32;
        }
    }

    /// Not modelled: a shade takes no damage (M7); `special_dmgval`,
    /// blessed gloves' and silver rings' extra damage (M3: K1's list
    /// leaves it out, and silver needs the material, an extraction).
    // C: uhitm.c hmon_hitmon_barehands
    fn hmon_hitmon_barehands(&mut self, hmd: &mut HitData) {
        hmd.dmg = self.rnd(if self.martial_bonus() { 4 } else { 2 }) as i32;
        hmd.use_weapon_skill = true;
        hmd.train_weapon_skill = hmd.dmg > 1;
    }

    /// A hand-to-hand hit with a weapon: a launcher, a missile, ammunition,
    /// or a polearm or lance when not riding hits as a ranged weapon.
    // C: uhitm.c hmon_hitmon_weapon
    fn hmon_hitmon_weapon(&mut self, hmd: &mut HitData, obj: &WeaponObj, mon: &Target) {
        let snickersnee = obj.artifact.as_deref() == Some("ART_SNICKERSNEE");
        if is_launcher(obj.class, obj.skill)
            || is_missile(obj.class, obj.skill)
            || is_ammo(obj.class, obj.skill)
            || (self.hero.mount.is_none() && is_pole(obj) && !snickersnee)
        {
            self.hmon_hitmon_weapon_ranged(hmd);
        } else {
            self.hmon_hitmon_weapon_melee(hmd, obj, mon);
        }
    }

    /// Only 1-2 points of damage and no skill. Not modelled: a shade
    /// (M7), silver (needs the material, M3) and a wielded boomerang's
    /// `rnl(4)` breaking (K3).
    // C: uhitm.c hmon_hitmon_weapon_ranged
    fn hmon_hitmon_weapon_ranged(&mut self, hmd: &mut HitData) {
        hmd.dmg = self.rnd(2) as i32;
    }

    /// Not modelled: the Healer's anatomy bonus with a knife, the Rogue's
    /// backstab and a two-hander shattering the target's weapon (M5).
    // C: uhitm.c hmon_hitmon_weapon_melee
    fn hmon_hitmon_weapon_melee(&mut self, hmd: &mut HitData, obj: &WeaponObj, mon: &Target) {
        hmd.use_weapon_skill = true;
        hmd.dmg = self.dmgval(obj, mon);
        // a minimal hit doesn't exercise proficiency
        hmd.train_weapon_skill = hmd.dmg > 1;
    }

    /// The Str and skill bonuses of a hand-to-hand hit, and its practice.
    /// Not modelled: `u.udaminc` (the ring of increase damage, S4), the
    /// two-weapon 3/4 Str scaling (K2), the two-hander's 3/2 (`bimanual`
    /// needs `oc_bimanual`, which the item data lacks: an extraction, M3)
    /// and the thrown and fired path (K3).
    // C: uhitm.c hmon_hitmon_dmg_recalc
    fn hmon_hitmon_dmg_recalc(
        &mut self,
        hmd: &mut HitData,
        obj: Option<&WeaponObj>,
        events: &mut Vec<GameEvent>,
    ) {
        let mut dmgbonus = 0;
        if hmd.get_dmg_bonus {
            dmgbonus += self.hero_strength_damage_bonus();
        }
        if hmd.use_weapon_skill {
            // C's skillwep is uwep only for fired ammunition (K3).
            dmgbonus += self.weapon_dam_bonus(obj);
            if hmd.train_weapon_skill {
                // [this assumes that `!thrown' implies wielded...]
                let wtype = self.uwep_skill_type();
                self.use_skill(wtype, 1, events);
            }
        }
        hmd.dmg += dmgbonus;
        // don't let penalty, if bonus is negative, turn a hit into a miss
        if hmd.dmg < 1 {
            hmd.dmg = 1;
        }
    }

    /// The wielded weapon's signature artifact (by its name).
    fn uwep_artifact(&self) -> Option<ArtifactKind> {
        let w = self.uwep().and_then(|wid| self.arena.items.get(wid))?;
        match w.name.to_lowercase().as_str() {
            "excalibur" => Some(ArtifactKind::Excalibur),
            "vorpal blade" => Some(ArtifactKind::VorpalBlade),
            "mjollnir" => Some(ArtifactKind::Mjollnir),
            "magicbane" => Some(ArtifactKind::Magicbane),
            "the eye of the aethiopica" | "eye of the aethiopica" => {
                Some(ArtifactKind::EyeOfTheAethiopica)
            }
            _ => None,
        }
    }

    /// C `abon()` for an ordinary hero. C's form branch needs adj_lev and a
    /// separate form-level term; leave that partial path unchanged rather
    /// than applying human bonuses.
    fn hero_attribute_hit_bonus(&self, level: u32) -> i32 {
        if self.hero.polymorph.is_some() {
            return 0;
        }
        ordinary_hero_attribute_hit_bonus(self.acurr(Attr::Str), self.acurr(Attr::Dex), level)
    }

    /// C `dbon()`, which returns zero while polymorphed.
    fn hero_strength_damage_bonus(&self) -> i32 {
        if self.hero.polymorph.is_some() {
            return 0;
        }
        ordinary_hero_strength_damage_bonus(self.acurr(Attr::Str))
    }

    /// A landed hero hit: the artifact's damage, the vorpal blade's
    /// beheading, the damage and the target's waking.
    fn hero_lands_melee(
        &mut self,
        (attacker_id, attacker, defender_id, defender): (
            ActorId,
            &ActorRecord,
            ActorId,
            &ActorRecord,
        ),
        damage: u32,
        artifact: Option<ArtifactKind>,
        events: &mut Vec<GameEvent>,
    ) {
        let is_demon_or_undead = self
            .ruleset
            .monster_for_actor(defender)
            .map(|m| m.is_demon_or_undead())
            .unwrap_or_else(|| {
                if defender.species.is_some() {
                    return false;
                }
                let lower = defender.name.to_lowercase();
                lower.contains("demon")
                    || lower.contains("lich")
                    || lower.contains("vampire")
                    || lower.contains("zombie")
                    || lower.contains("skeleton")
            });

        let mut final_damage = damage;
        if let Some(art) = artifact {
            final_damage = nethacked_core::artifacts_wands::resolve_artifact_damage(
                art,
                final_damage,
                is_demon_or_undead,
            );
        }

        let decap = artifact == Some(ArtifactKind::VorpalBlade) && (self.rng.next_u32() % 20) == 0;
        if decap {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::vorpal_decapitate(&defender.name, self.locale),
            });
        }
        let lethal = self.land_hit(
            attacker_id,
            attacker,
            defender_id,
            defender,
            final_damage,
            decap,
            events,
        );
        // C hmon_hitmon (uhitm.c:1923-1926): a surviving target is woken
        // with `wakeup(mon, TRUE)` -> setmangry.
        if !lethal {
            self.setmangry(defender_id, events);
        }
    }
}
