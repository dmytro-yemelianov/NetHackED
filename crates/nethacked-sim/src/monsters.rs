//! Tactical monster abilities (Dragon Breath, Gaze, Spellcasting) and pet
//! feeding. The monster action phase is in `monster_turn.rs`.

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId;
use nethacked_i18n::Messages;
use nethacked_types::{
    Attack, BreathType, Buc, Coord, DamageType, GazeEffect, GazeType, MonsterSpell, Tile, COLNO,
    ROWNO,
};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// C `BOLT_LIM` (hack.h): maximum `distmin` for a lined-up ranged attack.
const BOLT_LIM: usize = 8;

impl SimulationWorld {
    pub(crate) fn is_line_clear(&self, from: Coord, to: Coord) -> bool {
        let dx = to.x as isize - from.x as isize;
        let dy = to.y as isize - from.y as isize;
        let steps = dx.abs().max(dy.abs());
        if steps <= 1 {
            return true;
        }
        if dx != 0 && dy != 0 && dx.abs() != dy.abs() {
            return false;
        }
        let step_x = dx.signum();
        let step_y = dy.signum();
        let mut cx = from.x as isize + step_x;
        let mut cy = from.y as isize + step_y;
        while cx != to.x as isize || cy != to.y as isize {
            if cx < 0 || cy < 0 || cx >= COLNO as isize || cy >= ROWNO as isize {
                return false;
            }
            let c = Coord::new_unchecked(cx as usize, cy as usize);
            if !self.level.is_passable(c) {
                return false;
            }
            cx += step_x;
            cy += step_y;
        }
        true
    }

    /// The ranged part of C `mattacku` for a monster with an AT_BREA attack.
    ///
    /// C `dochug` calls `mattacku` when the hero is `inrange`
    /// (`dist2 <= BOLT_LIM * BOLT_LIM`, monmove.c:540), and `mattacku`
    /// computes `tmp = AC_VALUE(u.uac) + 10 + m_lev` before its attack loop
    /// (mhitu.c:709), drawing `rnd(-u.uac)` when `u.uac < 0` even though no
    /// ranged slot uses `tmp`. Then AT_BREA (mhitu.c:873) breathes only at
    /// range (`range2`), lined up (`m_lined_up`, mthrowu.c:1314: straight or
    /// diagonal, `distmin < BOLT_LIM`, no blocking terrain), via `breamm`
    /// (mthrowu.c:1117): `!mspec_used && rn2(3)`, with `rn2(3)` drawn only
    /// when the cooldown is over; after breathing at the hero,
    /// `if (!rn2(3)) mspec_used = 8 + rn2(18)` (mthrowu.c:1131-1132).
    ///
    /// Returns `true` when the monster breathed (its action for the turn).
    pub(crate) fn monster_ranged_breath(
        &mut self,
        mon_id: ActorId,
        mon: &nethacked_arena::ActorRecord,
        breath: &Attack,
        pc: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let dist = mon.coord.chebyshev_distance(pc);
        if dist <= 1 {
            return false;
        }
        let dx = mon.coord.x.abs_diff(pc.x);
        let dy = mon.coord.y.abs_diff(pc.y);
        if dx * dx + dy * dy > BOLT_LIM * BOLT_LIM {
            return false;
        }
        // mhitu.c:709 AC_VALUE(u.uac): rnd(-u.uac) when u.uac < 0.
        let hero_ac = self
            .arena
            .actors
            .get(self.player_id)
            .cloned()
            .map(|p| self.defender_ac(self.player_id, &p))
            .unwrap_or(10);
        if hero_ac < 0 {
            let _ac_value = self.rnd(hero_ac.unsigned_abs());
        }
        if !(dist < BOLT_LIM && self.is_line_clear(mon.coord, pc)) {
            return false;
        }
        if mon.mspec_used != 0 || self.rn2(3) == 0 {
            return false;
        }
        events.extend(self.monster_breathes(&mon.name, breath, pc));
        // C dobuzz: a beam that reaches the hero stops her (stop_occupation).
        if matches!(breath.ad, DamageType::Fire | DamageType::Cold) && self.ending.game.is_none() {
            self.stop_occupation(events);
        }
        if self.rn2(3) == 0 {
            let cooldown = 8 + self.rn2(18) as u8;
            if let Some(m) = self.arena.actors.get_mut(mon_id) {
                m.mspec_used = cooldown;
            }
        }
        true
    }

    /// Medusa's gaze at the hero (C `m_respond_medusa` -> `gazemu`; the sim
    /// keeps its 30/8-damage approximation, see Known divergences). Damage
    /// goes through [`SimulationWorld::damage_hero`] (C `losehp`).
    pub(crate) fn monster_gazes(
        &mut self,
        mon_id: ActorId,
        mon_name: &str,
        gaze: GazeType,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return;
        };
        let gaze_effect = nethacked_core::resolve_gaze(gaze, player.intrinsics.reflection, false);
        match gaze_effect {
            GazeEffect::ReflectedToAttacker => {
                events.push(GameEvent::LogMessage {
                    text: Messages::gaze_reflected(mon_name, self.locale),
                });
                if gaze == GazeType::Petrification {
                    if let Some(m) = self.arena.actors.get_mut(mon_id) {
                        m.hp = 0;
                        m.is_dead = true;
                    }
                } else if gaze == GazeType::Paralysis {
                    if let Some(m) = self.arena.actors.get_mut(mon_id) {
                        m.hp = m.hp.saturating_sub(10);
                        if m.hp == 0 {
                            m.is_dead = true;
                        }
                    }
                }
            }
            GazeEffect::BlindImmune => {}
            GazeEffect::Afflicted(g) => {
                events.push(GameEvent::LogMessage {
                    text: Messages::gaze_afflicted(mon_name, &format!("{g:?}"), self.locale),
                });
                if g != GazeType::Paralysis {
                    self.stop_occupation(events); // C gazemu AD_STON, AD_CONF
                }
                let dmg = if g == GazeType::Petrification { 30 } else { 8 };
                let died = self.damage_hero(dmg, events);
                if let Some(gazer) = self.arena.actors.get(mon_id).cloned().filter(|_| died) {
                    let how = if g == GazeType::Petrification {
                        crate::end::EndHow::Stoning
                    } else {
                        crate::end::EndHow::Died
                    };
                    self.done_in_by(&gazer, how, events);
                }
            }
        }
    }

    /// The sim's spellcaster approximation of AT_MAGC (summon skeletons or
    /// curse one carried item). Returns `true` when the spell did something.
    pub(crate) fn cast_monster_spell(
        &mut self,
        mon: &nethacked_arena::ActorRecord,
        spell: MonsterSpell,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.nomul(); // C castmu: nomul(0) before the spell
        match spell {
            MonsterSpell::SummonMonsters => self.summon_skeletons(mon, events),
            MonsterSpell::CurseItems => {
                let carried = self.arena.items_carried_by(self.player_id);
                for item_id in carried {
                    if let Some(item) = self.arena.items.get_mut(item_id) {
                        if item.buc != Buc::Cursed {
                            item.buc = Buc::Cursed;
                            events.push(GameEvent::LogMessage {
                                text: Messages::monster_curse_item(&item.name, self.locale),
                            });
                            return true;
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// The summoning half of [`Self::cast_monster_spell`]: skeletons on the
    /// free squares around the caster.
    fn summon_skeletons(
        &mut self,
        mon: &nethacked_arena::ActorRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let cur_count = self
            .arena
            .actors
            .iter()
            .filter(|(_, a)| !a.is_player && !a.is_dead)
            .count();
        let spawn_count = nethacked_core::calculate_summon_count(cur_count, 30, 2);
        let mut spawned = 0;
        for neighbor in mon.coord.neighbors() {
            if spawned >= spawn_count {
                break;
            }
            if self.level.is_passable(neighbor) && self.actor_at(neighbor).is_none() {
                let rs = std::sync::Arc::clone(&self.ruleset);
                if let Some(arch) = rs.monster_by_id(MonsterSpeciesId::SKELETON) {
                    if !nethacked_core::genocide::is_genocided(
                        &self.genocide_registry,
                        &arch.name,
                        arch.glyph,
                    ) {
                        if let Some(mut skeleton) = rs.create_monster_record_with_context(
                            &arch.name,
                            neighbor,
                            self.monster_spawn_context(),
                            &mut self.rng,
                        ) {
                            self.set_monster_malign(&mut skeleton, arch);
                            self.arena.spawn_actor(skeleton);
                            spawned += 1;
                        }
                    }
                }
            }
        }
        if spawned > 0 {
            events.push(GameEvent::LogMessage {
                text: Messages::monster_summon_incantation(&mon.name, spawned, self.locale),
            });
            return true;
        }
        false
    }

    /// A monster breathes its AT_BREA attack at the hero (C `breamm`
    /// `mthrowu.c:1093` -> `buzz` `zap.c:4957` -> `zhitu` `zap.c:4406`).
    ///
    /// RNG draws after the caller's `rn2(3)` gate, in C order:
    /// 1. `zap_hit(u.uac, 0)` (`zap.c:4962`): `rn2(20)`, then `rnd(10)` if it
    ///    was 0, else `rnd(-u.uac)` for `AC_VALUE` when `u.uac < 0`.
    /// 2. Not reflected: `d(nd, 6)` with `nd = damn` (`zap.c:4422`/`:4441`;
    ///    `n` draws `rnd(6)`), drawn even when the hero resists.
    ///
    /// The `mspec_used` cooldown is applied by the caller (`step_monsters`).
    /// Not modelled (documented): the `rn1(7, 7)` beam range, bounces,
    /// item destruction, and the reflected beam's path
    /// back (it deals no damage here; every breather resists its own element).
    pub(crate) fn monster_breathes(
        &mut self,
        mon_name: &str,
        attack: &Attack,
        pc: Coord,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let breath = match attack.ad {
            DamageType::Fire => BreathType::Fire,
            DamageType::Cold => BreathType::Cold,
            _ => return events,
        };
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };
        let hero_ac = self.defender_ac(self.player_id, &player);
        let chance = self.rn2(20);
        let (rnd10, ac_roll) = if chance == 0 {
            (self.rnd(10), 1)
        } else if hero_ac < 0 {
            (1, self.rnd(hero_ac.unsigned_abs()))
        } else {
            (1, 1)
        };
        if !nethacked_core::combat::zap_hit(hero_ac, chance, rnd10, ac_roll) {
            events.push(GameEvent::LogMessage {
                text: Messages::breath_misses(&format!("{breath:?}"), self.locale),
            });
            return events;
        }
        if player.intrinsics.reflection {
            events.push(GameEvent::LogMessage {
                text: Messages::breath_reflected(mon_name, self.locale),
            });
            return events;
        }
        let rolls: Vec<u32> = (0..attack.n).map(|_| self.rnd(6)).collect();
        let raw_damage =
            nethacked_core::combat::monster_attack_damage(&Attack { d: 6, ..*attack }, &rolls);
        let (dmg, _) = nethacked_core::resolve_breath_damage(
            raw_damage,
            breath,
            &self.effective_hero_intrinsics(),
        );
        if dmg == 0 {
            events.push(GameEvent::LogMessage {
                text: Messages::breath_absorbed(&format!("{breath:?}"), self.locale),
            });
        } else {
            events.push(GameEvent::LogMessage {
                text: Messages::dragon_breath(mon_name, &format!("{breath:?}"), dmg, self.locale),
            });
            // C zhitu -> losehp (hack.c:4256): a polymorphed hero rehumanizes.
            let killer = crate::end::Killer::an(Messages::breath_killer(breath));
            self.losehp(i32::try_from(dmg).unwrap_or(i32::MAX), killer, &mut events);
            if breath == BreathType::Cold
                && matches!(
                    self.level.get_tile(pc),
                    Tile::Pool { frozen: false } | Tile::Moat
                )
            {
                self.level.set_tile(pc, Tile::Pool { frozen: true });
                events.push(GameEvent::LogMessage {
                    text: Messages::pool_frozen(self.locale).into(),
                });
            }
        }
        // C zhitu ZT_FIRE (zap.c:4432): burn_away_slime() runs after the
        // Fire_resistance check, whether or not the hero resisted.
        if breath == BreathType::Fire && self.hero.afflictions.sliming.is_some() {
            nethacked_core::afflictions::cure_sliming(&mut self.hero);
            events.push(GameEvent::LogMessage {
                text: Messages::slime_burned(self.locale).to_string(),
            });
        }
        events
    }

    /// Feeds a companion pet, increasing loyalty and potentially promoting its species.
    pub fn feed_companion_pet(&mut self, pet_id: ActorId, nutrition: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(pet) = self.arena.actors.get_mut(pet_id) else {
            return events;
        };
        if !pet.is_tame {
            return events;
        }

        let (new_tameness, is_tame) =
            nethacked_core::pet::feed_pet(pet.tameness, pet.is_tame, nutrition);
        pet.tameness = new_tameness;
        pet.is_tame = is_tame;
        pet.hp = (pet.hp + nutrition / 20).min(pet.max_hp);

        // Check for level advancement and promotion
        let exp_gain = nutrition / 50 + 1;
        let new_level = pet.level + exp_gain;
        pet.level = new_level;

        let tier_by_name = |name: &str| match name.to_lowercase().as_str() {
            "little dog" => Some(nethacked_core::PetSpeciesTier::LittleDog),
            "dog" => Some(nethacked_core::PetSpeciesTier::Dog),
            "large dog" => Some(nethacked_core::PetSpeciesTier::LargeDog),
            "kitten" => Some(nethacked_core::PetSpeciesTier::Kitten),
            "housecat" => Some(nethacked_core::PetSpeciesTier::Housecat),
            "large cat" => Some(nethacked_core::PetSpeciesTier::LargeCat),
            _ => None,
        };
        let cur_tier = self
            .ruleset
            .monster_for_actor(pet)
            .and_then(|def| match def.id {
                Some(nethacked_data::MonsterSpeciesId::LITTLE_DOG) => {
                    Some(nethacked_core::PetSpeciesTier::LittleDog)
                }
                Some(nethacked_data::MonsterSpeciesId::DOG) => {
                    Some(nethacked_core::PetSpeciesTier::Dog)
                }
                Some(nethacked_data::MonsterSpeciesId::LARGE_DOG) => {
                    Some(nethacked_core::PetSpeciesTier::LargeDog)
                }
                Some(nethacked_data::MonsterSpeciesId::KITTEN) => {
                    Some(nethacked_core::PetSpeciesTier::Kitten)
                }
                Some(nethacked_data::MonsterSpeciesId::HOUSECAT) => {
                    Some(nethacked_core::PetSpeciesTier::Housecat)
                }
                Some(nethacked_data::MonsterSpeciesId::LARGE_CAT) => {
                    Some(nethacked_core::PetSpeciesTier::LargeCat)
                }
                None => tier_by_name(&def.name),
                _ => None,
            })
            .or_else(|| {
                pet.species
                    .is_none()
                    .then(|| tier_by_name(&pet.name))
                    .flatten()
            });

        if let Some(tier) = cur_tier {
            let promoted = nethacked_core::promote_pet(tier, pet.level);
            if promoted != tier {
                let old_name = pet.name.clone();
                let (new_name, new_max_hp, new_id) = match promoted {
                    nethacked_core::PetSpeciesTier::Dog => {
                        ("dog", 24, nethacked_data::MonsterSpeciesId::DOG)
                    }
                    nethacked_core::PetSpeciesTier::LargeDog => {
                        ("large dog", 45, nethacked_data::MonsterSpeciesId::LARGE_DOG)
                    }
                    nethacked_core::PetSpeciesTier::Housecat => {
                        ("housecat", 20, nethacked_data::MonsterSpeciesId::HOUSECAT)
                    }
                    nethacked_core::PetSpeciesTier::LargeCat => {
                        ("large cat", 40, nethacked_data::MonsterSpeciesId::LARGE_CAT)
                    }
                    _ => unreachable!("promotion only advances to an adult tier"),
                };
                pet.species = Some(nethacked_arena::ActorSpecies::Vanilla(
                    new_id.c_name().into(),
                ));
                pet.name = new_name.into();
                pet.max_hp = new_max_hp;
                pet.hp = new_max_hp;
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::pet_grows(&old_name, new_name, self.locale),
                });
            }
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_data::MonsterSpeciesId;
    use nethacked_types::AttackType;
    use rand::Rng;

    /// C mattacku computes `AC_VALUE(u.uac)` (mhitu.c:709) before its loop,
    /// so a breather in range draws `rnd(-u.uac)` when `u.uac < 0` even on
    /// a turn its breath is on cooldown (`mspec_used`, mthrowu.c:1117), and
    /// draws nothing when `u.uac >= 0`.
    #[test]
    fn ranged_breather_draws_ac_value_before_breath_gate() {
        let mut sim = SimulationWorld::new_with_seed(5);
        let pid = sim.player_id;
        sim.arena.actors.retain(|id, _| id == pid);
        let hero = Coord::new_unchecked(10, 10);
        for x in 5..=20 {
            for y in 5..=15 {
                sim.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
            }
        }
        sim.arena.actors.get_mut(pid).unwrap().coord = hero;
        let mut rec = sim
            .ruleset
            .create_monster_record_by_id(
                MonsterSpeciesId::RED_DRAGON,
                Coord::new_unchecked(13, 10),
                &mut sim.rng,
            )
            .unwrap();
        rec.mspec_used = 5;
        let id = sim.arena.spawn_actor(rec);
        let mon = sim.arena.actors.get(id).unwrap().clone();
        let breath = *sim
            .ruleset
            .monster("red dragon")
            .unwrap()
            .attacks
            .iter()
            .find(|a| a.at == AttackType::Breath)
            .unwrap();

        for (ac, draws) in [(-5, true), (0, false), (4, false)] {
            sim.arena.actors.get_mut(pid).unwrap().ac = ac;
            let mut expected = sim.rng.clone();
            if draws {
                let _: u32 = expected.random_range(1..=5u32);
            }
            let mut events = Vec::new();
            let acted = sim.monster_ranged_breath(id, &mon, &breath, hero, &mut events);
            assert!(!acted, "cooldown blocks the breath");
            assert_eq!(
                sim.rng, expected,
                "AC {ac}: AC_VALUE draw only when u.uac < 0"
            );
        }
    }
}
