//! Melee combat resolution and damage application.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_core::{
    combat::{
        is_melee_attack, mattacku_die, mhitm_to_hit, monster_attack_damage, monster_attack_hits,
        monster_hit_damage, monster_to_hit_value, resisted,
    },
    peace::{adjalign, alignlim},
};
use nethacked_data::monsters::MonsterSound;
use nethacked_i18n::monnam::{mon_nam, monnam_cap, MonsterView};
use nethacked_types::{Attack, AttackType, DamageType, Locale};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// Attack used for an actor whose name resolves to no bestiary archetype
/// (custom or renamed actors): a single `d(1, 6)` hand-to-hand hit, the
/// pre-D2 sim's one-d6 monster attack. Not a C rule; documented divergence.
pub(crate) const FALLBACK_ATTACK: Attack = Attack {
    at: AttackType::Claw,
    ad: DamageType::Phys,
    n: 1,
    d: 6,
};

mod kill_line;
pub(crate) use kill_line::you_kill;

impl SimulationWorld {
    /// Copy the player actor's `hp`/`max_hp` (the single source of truth for
    /// hero HP) into the hero's current form before damage resolution: the
    /// polyform (`u.mh`/`u.mhmax`) when polymorphed, else the base form
    /// (`u.uhp`/`u.uhpmax`). C keeps one pair per form (`hack.c:4256` losehp).
    pub(crate) fn sync_hero_form_from_actor(hero: &mut nethacked_types::Hero, actor: &ActorRecord) {
        let hp = i32::try_from(actor.hp).unwrap_or(i32::MAX);
        let max_hp = i32::try_from(actor.max_hp).unwrap_or(i32::MAX);
        if let Some(poly) = &mut hero.polymorph {
            poly.hp = hp;
            poly.max_hp = max_hp;
        } else {
            hero.base_hp = hp;
            hero.base_max_hp = max_hp;
        }
    }

    /// Apply `damage` to the hero through C `losehp` (`hack.c:4256`): the
    /// player actor's hp/max_hp are authoritative (healing, breath, traps,
    /// prayer and regeneration change only them), so they are copied into the
    /// current form first, then [`nethacked_core::polymorph::apply_poly_damage`]
    /// runs (`u.mh < 1` -> `rehumanize`, else `u.uhp < 1` -> death) and the
    /// result is written back. Pushes "You revert to your normal form!" on
    /// rehumanize. Returns `true` when the hero died. Shared by melee
    /// (`land_hit`), breath and gaze damage.
    pub(crate) fn damage_hero(&mut self, damage: i32, events: &mut Vec<GameEvent>) -> bool {
        let Some(target) = self.arena.actors.get_mut(self.player_id) else {
            return false;
        };
        Self::sync_hero_form_from_actor(&mut self.hero, target);
        // Unchanging is not tracked on Hero yet; pass false.
        let poly_res = nethacked_core::polymorph::apply_poly_damage(&mut self.hero, damage, false);
        match poly_res {
            nethacked_core::polymorph::PolyDamageResult::Absorbed
            | nethacked_core::polymorph::PolyDamageResult::BaseDamaged => {
                if let Some(poly) = &self.hero.polymorph {
                    target.hp = poly.hp.max(0) as u32;
                    target.max_hp = poly.max_hp.max(0) as u32;
                } else {
                    target.hp = self.hero.base_hp.max(0) as u32;
                    target.max_hp = self.hero.base_max_hp.max(0) as u32;
                }
                false
            }
            nethacked_core::polymorph::PolyDamageResult::Reverted => {
                target.hp = self.hero.base_hp.max(0) as u32;
                target.max_hp = self.hero.base_max_hp.max(0) as u32;
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::revert_form(self.locale).to_string(),
                });
                false
            }
            nethacked_core::polymorph::PolyDamageResult::Dead => {
                target.hp = 0;
                target.is_dead = true;
                true
            }
        }
    }

    /// Apply a landed hit's damage to the defender and emit the hit/kill events
    /// (shared by hero, monster and pet attacks). Returns `true` when lethal
    /// (not for a hero the amulet of life saving brought back).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn land_hit(
        &mut self,
        attacker_id: ActorId,
        attacker: &ActorRecord,
        defender_id: ActorId,
        defender: &ActorRecord,
        final_damage: u32,
        decap: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut lethal = false;
        if defender_id == self.player_id {
            let mut actual_damage = i32::try_from(final_damage).unwrap_or(i32::MAX);
            if decap {
                actual_damage = actual_damage.saturating_add(9999); // Force fatal
            }
            lethal = self.damage_hero(actual_damage, events);
        } else if let Some(target) = self.arena.actors.get_mut(defender_id) {
            let (new_hp, dead) = if decap {
                nethacked_core::artifacts_wands::apply_vorpal_strike(target.hp, decap)
            } else {
                (
                    target.hp.saturating_sub(final_damage),
                    target.hp <= final_damage,
                )
            };
            target.hp = new_hp;
            target.is_dead = dead || target.hp == 0;
            lethal = target.is_dead;
        }
        let landed = events.len();
        events.push(GameEvent::AttackLanded {
            attacker: attacker_id,
            target: defender_id,
            damage: final_damage,
            lethal,
        });
        let (a, d) = self.names_in_a_blow(attacker, defender);
        let text = nethacked_i18n::Messages::attack_hit(&a, &d, final_damage, self.locale);
        events.push(GameEvent::LogMessage { text });
        if lethal && defender_id == self.player_id {
            self.done_in_by(attacker, crate::end::EndHow::Died, events);
            // C done returns from life saving; mattacku's next attack rolls.
            lethal = self.ending.game.is_some();
            if let Some(GameEvent::AttackLanded { lethal: l, .. }) = events.get_mut(landed) {
                *l = lethal;
            }
        } else if lethal {
            self.on_actor_killed(attacker_id, defender_id, events);
            // an amulet may have saved it
            lethal = self.arena.actors[defender_id].hp == 0;
        }
        self.attacked_hero(defender_id, events);
        lethal
    }

    /// C `iter_mons(anger_quest_guardians)` (`mon.c:3733-3739`): each quest
    /// guardian gets `setmangry(mtmp, TRUE)` (`mon.c:4265-4318`). Only a
    /// peaceful, non-tame guardian turns hostile, costing `adjalign(-1)`.
    /// `setmangry` never calls `set_malign`, so the guardian keeps its peaceful
    /// `malign`. Not modelled: the per-guardian Elbereth hypocrisy check and the
    /// "gets angry!" messages.
    pub fn anger_quest_guardians(&mut self) {
        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let guardian_ids: Vec<ActorId> = self
            .fmon()
            .into_iter()
            .map(|id| (id, &self.arena.actors[id]))
            .filter(|(_, actor)| {
                !actor.is_dead
                    && (actor.name.eq_ignore_ascii_case(quest_cfg.guardian_name)
                        || self
                            .ruleset
                            .monster_for_actor(actor)
                            .is_some_and(|m| m.msound == MonsterSound::Guardian))
            })
            .map(|(id, _)| id)
            .collect();

        let lim = alignlim(self.scheduler.turn);
        for id in guardian_ids {
            let Some(mon) = self.arena.actors.get_mut(id) else {
                continue;
            };
            if !mon.is_peaceful || mon.is_tame {
                continue;
            }
            mon.is_peaceful = false;
            self.alignment_record = adjalign(self.alignment_record, -1, lim);
        }
    }

    /// A blow, a missile or a spell of `attacker` killed `defender`: C's
    /// `xkilled` when the hero struck, else `monkilled` (mhitm.c
    /// `mdamagem`), after which the killer may grow up.
    // C: uhitm.c hmon_hitmon_msg_hit; mhitm.c mdamagem
    pub fn on_actor_killed(
        &mut self,
        attacker_id: ActorId,
        defender_id: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors.get(defender_id).is_none() || defender_id == self.player_id {
            return;
        }
        if attacker_id == self.player_id {
            self.xkilled(defender_id, crate::mdeath::XKILL_GIVEMSG, events);
            return;
        }
        let how = crate::mdeath::KilledHow::Attack(DamageType::Phys);
        self.monkilled(defender_id, Some(""), how, events);
        let dead = self.arena.actors[defender_id].hp == 0;
        if dead && attacker_id != defender_id && self.arena.actors.get(attacker_id).is_some() {
            self.grow_up(attacker_id, Some(defender_id), events);
        }
    }

    /// A monster's full melee attack round against the hero (C `mattacku`,
    /// `mhitu.c:491`) or another monster (C `mattackm`, `mhitm.c:293`).
    ///
    /// Loops the archetype's `mattk[]` in slot order (`mhitu.c:768`,
    /// `mhitm.c:375`); only the adjacent hand-to-hand types
    /// ([`is_melee_attack`]) act here. Breath and gaze are handled as ranged
    /// abilities in `monsters.rs`; AT_MAGC spells by the spellcaster abilities;
    /// AT_NONE is passive. An actor whose name has no archetype falls back to
    /// [`FALLBACK_ATTACK`].
    ///
    /// RNG draws, in C order:
    /// 1. Hero defender only, once per round: `rnd(-u.uac)` for `AC_VALUE` when
    ///    `u.uac < 0` (`mhitu.c:709`).
    /// 2. Per melee slot `i`: `rnd(20 + i)` (`mhitu.c:806` / `mhitm.c:441`).
    /// 3. On a hit: `d(n, d)` against a monster (`mhitm.c:1025`); against
    ///    the hero `n` draws `rnd(d)` (`mhitu.c:1187`), none when `d == 0`.
    /// 4. Hero defender, damage > 0 and `u.uac < 0`: `rnd(-u.uac)` absorption
    ///    (`mhitu.c:1208`).
    ///
    /// The round stops when the defender dies (C: hero death ends the game; `mhitm.c:380` skips attacks once `DEADMONSTER(mdef)`).
    #[allow(clippy::obfuscated_if_else)] // keeps the function as short as it was
    pub(crate) fn resolve_monster_attacks(
        &mut self,
        attacker_id: ActorId,
        defender_id: ActorId,
    ) -> (Vec<GameEvent>, bool) {
        let mut events = Vec::new();
        let Some(attacker) = self.arena.actors.get(attacker_id).cloned() else {
            return (events, false);
        };
        let Some(defender) = self.arena.actors.get(defender_id).cloned() else {
            return (events, false);
        };
        let rs = std::sync::Arc::clone(&self.ruleset);
        let fallback_slice = [FALLBACK_ATTACK];
        let attacks: &[Attack] = rs
            .monster_for_actor(&attacker)
            .map(|arch| arch.attacks.as_slice())
            .unwrap_or(&fallback_slice);
        let hero_defender = defender_id == self.player_id;
        let def_ac = hero_defender
            .then_some(defender.ac)
            .unwrap_or_else(|| self.find_mac(defender_id));
        let m_lev = attacker.level as i32;
        // C mhitu.c:709: tmp = AC_VALUE(u.uac) + 10 + m_lev, computed once.
        let hero_tmp = if hero_defender {
            let ac_roll = (def_ac < 0)
                .then(|| self.rnd(def_ac.unsigned_abs()))
                .unwrap_or(1);
            Some(monster_to_hit_value(m_lev, def_ac, ac_roll))
        } else {
            None
        };

        for (i, attack) in attacks.iter().enumerate() {
            if !is_melee_attack(attack.at) {
                continue;
            }
            if self.arena.actors.get(defender_id).is_none_or(|d| d.is_dead) {
                break;
            }
            let i = i as u32;
            let (tmp, die) = match hero_tmp {
                Some(tmp) => (tmp, mattacku_die(i)),
                None => mhitm_to_hit(m_lev, def_ac, i),
            };
            let roll = self.rnd(die) as _;
            if !monster_attack_hits(tmp, die, roll) {
                self.push_miss(attacker_id, &attacker, defender_id, &defender, &mut events);
                continue;
            }
            // C mhitm.c:1025 mdamagem's d(damn, damd); the stub hitmu's dice (M5b)
            let rolls: Vec<u32> = match (hero_defender, u32::from(attack.d)) {
                (false, d) => vec![self.d(attack.n.into(), d)],
                (true, 0) => Vec::new(),
                (true, d) => (0..attack.n).map(|_| self.rnd(d)).collect(),
            };
            let is_resisted = if hero_defender {
                self.hero_resists_ad(attack.ad)
            } else {
                let d = self.arena.actors.get(defender_id).unwrap_or(&defender);
                resisted(attack.ad, &d.intrinsics)
            };
            let hero = if hero_defender {
                let raw = if is_resisted {
                    0
                } else {
                    monster_attack_damage(attack, &rolls)
                };
                let absorb = if raw > 0 && def_ac < 0 {
                    self.rnd(def_ac.unsigned_abs())
                } else {
                    1
                };
                Some((def_ac, absorb))
            } else {
                None
            };
            let mut dmg = match hero {
                None if !is_resisted => rolls[0], // the sum of the dice
                _ => monster_hit_damage(attack, &rolls, is_resisted, hero),
            };
            let mut attacker_done = false;
            if hero_defender {
                let effect = self.hero_ad_effect(&attacker, attacker_id, attack, dmg, &mut events);
                dmg = effect.damage;
                attacker_done = effect.attacker_done;
            }
            if self.land_hit(
                attacker_id,
                &attacker,
                defender_id,
                &defender,
                dmg,
                false,
                &mut events,
            ) {
                break;
            }
            if attacker_done {
                return (events, true);
            }
        }
        (events, false)
    }

    pub(crate) fn push_miss(
        &mut self,
        attacker_id: ActorId,
        attacker: &ActorRecord,
        defender_id: ActorId,
        defender: &ActorRecord,
        events: &mut Vec<GameEvent>,
    ) {
        events.push(GameEvent::AttackMissed {
            attacker: attacker_id,
            target: defender_id,
        });
        let (a, d) = self.names_in_a_blow(attacker, defender);
        let text = nethacked_i18n::Messages::attack_miss(&a, &d, self.locale);
        say(events, &text);
        self.attacked_hero(defender_id, events);
    }

    /// Who strikes, at the start of the engine's own line of a blow, and who
    /// is struck. The hero has her own name there; C's "You hit" comes with
    /// its lines (M5b).
    fn names_in_a_blow(&self, attacker: &ActorRecord, defender: &ActorRecord) -> (String, String) {
        let name = |mon: &ActorRecord, of: fn(&MonsterView, Locale) -> String| match mon.is_player {
            true => mon.name.clone(),
            false => of(&self.view_of_record(mon), self.locale),
        };
        (name(attacker, monnam_cap), name(defender, mon_nam))
    }
}

#[cfg(test)]
mod tests;
