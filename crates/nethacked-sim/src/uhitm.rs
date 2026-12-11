//! The hero's melee (C `uhitm.c`).

use nethacked_arena::ActorId;
use nethacked_core::{
    combat::{
        attack_hits, dmgval, ordinary_hero_attribute_hit_bonus,
        ordinary_hero_strength_damage_bonus, resolve_melee_attack, to_hit_value, weapon_damage_die,
    },
    Combatant,
};
use nethacked_data::MonsterSize;
use rand::RngCore;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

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

        let def_combat = Combatant {
            hp: defender.hp,
            max_hp: defender.max_hp,
            ac: self.defender_ac(defender_id, &defender),
            level: defender.level,
            to_hit_bonus: 0,
            damage_bonus: 0,
            is_dead: defender.is_dead,
        };

        // Check attacker wielded weapon enchantment and signature artifact
        let (weapon_ench, artifact) = if attacker_id == self.player_id {
            if let Some(wid) = self.uwep() {
                if let Some(w) = self.arena.items.get(wid) {
                    let art = match w.name.to_lowercase().as_str() {
                        "excalibur" => Some(nethacked_types::ArtifactKind::Excalibur),
                        "vorpal blade" => Some(nethacked_types::ArtifactKind::VorpalBlade),
                        "mjollnir" => Some(nethacked_types::ArtifactKind::Mjollnir),
                        "magicbane" => Some(nethacked_types::ArtifactKind::Magicbane),
                        "the eye of the aethiopica" | "eye of the aethiopica" => {
                            Some(nethacked_types::ArtifactKind::EyeOfTheAethiopica)
                        }
                        _ => None,
                    };
                    (w.enchantment as i32, art)
                } else {
                    (0, None)
                }
            } else {
                (0, None)
            }
        } else {
            (0, None)
        };

        let mut skill_hit_bonus = 0;
        let mut skill_dmg_bonus = 0;
        if attacker_id == self.player_id {
            if let Some(wid) = self.uwep() {
                if let Some(w) = self.arena.items.get(wid) {
                    let sk = self
                        .ruleset
                        .item(&w.name)
                        .and_then(|item_def| item_def.weapon_skill());
                    if let Some(skill_class) = sk {
                        let level = self
                            .hero
                            .skills
                            .skills
                            .get(&skill_class)
                            .copied()
                            .unwrap_or(nethacked_types::SkillLevel::Unskilled);
                        skill_hit_bonus = nethacked_core::skills::skill_to_hit_bonus(level);
                        skill_dmg_bonus = nethacked_core::skills::skill_damage_bonus(level);
                    }
                }
            } else {
                let level = self
                    .hero
                    .skills
                    .skills
                    .get(&nethacked_types::SkillClass::BareHanded)
                    .copied()
                    .unwrap_or(nethacked_types::SkillLevel::Unskilled);
                // C weapon.c:1601: bare-handed uses its own table (+1/+2), not -4.
                skill_hit_bonus = nethacked_core::skills::bare_handed_hit_bonus(level);
                skill_dmg_bonus = nethacked_core::skills::skill_damage_bonus(level);
            }
        }

        let weapon_dice = if let Some(wid) = self.uwep() {
            if let Some(w) = self.arena.items.get(wid) {
                let dice = self
                    .ruleset
                    .item(&w.name)
                    .and_then(|i| i.weapon_damage_dice())
                    .unwrap_or((2, 2));
                Some(dice)
            } else {
                None
            }
        } else {
            None
        };

        let target_large = self
            .ruleset
            .monster_for_actor(&defender)
            .map(|m| m.size >= MonsterSize::Large)
            .unwrap_or(false);
        let martial_arts = self.role_name.eq_ignore_ascii_case("monk");

        let target_ac = def_combat.ac;
        // Hero attacker: C find_roll_to_hit (uhitm.c:365) vs rnd(20) (uhitm.c:780).
        // C's form branch needs adj_lev and a separate form-level term; leave
        // that partial path unchanged rather than applying human bonuses.
        let attribute_hit_bonus = if self.hero.polymorph.is_none() {
            ordinary_hero_attribute_hit_bonus(
                self.acurr(Attr::Str),
                self.acurr(Attr::Dex),
                attacker.level,
            )
        } else {
            0
        };
        let to_hit = to_hit_value(
            attacker.level as i32,
            self.player_luck,
            weapon_ench,
            skill_hit_bonus,
            target_ac,
        )
        .saturating_add(attribute_hit_bonus);
        let d20 = self.rnd(20);
        let hit = attack_hits(d20, to_hit);
        // C hitum: `if (tmp > dieroll) exercise(A_DEX, TRUE)`; then
        // hmon_hitmon's damage die (`dmgval`, bare hands) on a hit only.
        if hit {
            self.exercise(Attr::Dex, true, &mut events);
        }
        let base_roll = if hit {
            let die = weapon_damage_die(weapon_dice, target_large, martial_arts);
            let roll = if die == 0 { 0 } else { self.rnd(die) as _ };
            dmgval(weapon_dice, target_large, martial_arts, roll)
        } else {
            0
        };

        // C dbon returns zero while polymorphed.
        let strength_damage_bonus = if self.hero.polymorph.is_none() {
            ordinary_hero_strength_damage_bonus(self.acurr(Attr::Str))
        } else {
            0
        };
        let result = resolve_melee_attack(
            to_hit,
            def_combat,
            d20,
            base_roll,
            weapon_ench,
            skill_dmg_bonus.saturating_add(strength_damage_bonus),
            None,
        );

        if result.hit {
            let is_demon_or_undead = self
                .ruleset
                .monster_for_actor(&defender)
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

            let mut final_damage = result.damage_dealt;
            if let Some(art) = artifact {
                final_damage = nethacked_core::artifacts_wands::resolve_artifact_damage(
                    art,
                    final_damage,
                    is_demon_or_undead,
                );
            }

            let decap = if artifact == Some(nethacked_types::ArtifactKind::VorpalBlade) {
                (self.rng.next_u32() % 20) == 0
            } else {
                false
            };
            if decap {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::vorpal_decapitate(&defender.name, self.locale),
                });
            }
            let lethal = self.land_hit(
                attacker_id,
                &attacker,
                defender_id,
                &defender,
                final_damage,
                decap,
                &mut events,
            );
            // C hmon_hitmon (uhitm.c:1923-1926): a surviving target is woken
            // with `wakeup(mon, TRUE)` -> setmangry.
            if !lethal {
                self.setmangry(defender_id, &mut events);
            }
        } else {
            self.push_miss(attacker_id, &attacker, defender_id, &defender, &mut events);
            // C missum (uhitm.c:5212-5213): `wakeup(mdef, TRUE)` -> setmangry.
            self.setmangry(defender_id, &mut events);
        }

        events
    }
}
