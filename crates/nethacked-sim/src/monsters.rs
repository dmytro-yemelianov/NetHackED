//! Tactical monster abilities (Dragon Breath, Gaze, Spellcasting) and pet
//! feeding. A monster's attacks on the hero are in `mhitu/`.

use nethacked_arena::ActorId;
#[cfg(test)]
use nethacked_i18n::{monnam, Messages};
use nethacked_types::{Buc, MonsterSpell};
#[cfg(test)]
use nethacked_types::{GazeEffect, GazeType};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    #[cfg(test)] // the game reaches it through mattacku now (H1)
    /// Medusa's gaze at the hero (C `m_respond_medusa` -> `gazemu`; the sim
    /// keeps its 30/8-damage approximation, see Known divergences). Damage
    /// goes through [`SimulationWorld::damage_hero`] (C `losehp`).
    pub(crate) fn monster_gazes(
        &mut self,
        mon_id: ActorId,
        gaze: GazeType,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors.get(self.player_id).is_none() {
            return;
        }
        let who = monnam::mon_nam(&self.monster_view(mon_id), self.locale);
        let gaze_effect = nethacked_core::resolve_gaze(gaze, self.reflecting(), false);
        match gaze_effect {
            GazeEffect::ReflectedToAttacker => {
                events.push(GameEvent::LogMessage {
                    text: Messages::gaze_reflected(&who, self.locale),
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
                    text: Messages::gaze_afflicted(&who, &format!("{g:?}"), self.locale),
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
                let carried = self.invent();
                for item_id in carried {
                    if let Some(item) = self.arena.items.get_mut(item_id) {
                        if item.buc != Buc::Cursed {
                            item.buc = Buc::Cursed;
                            self.pack_is_cursed(events);
                            return true;
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// Feeds a companion pet: it grows tamer (C dog_eat, dogmove.c). Food
    /// gives it no level and no new species: a pet grows by `grow_up`, from
    /// its kills and from a wraith corpse (makemon.c grow_up, mon.c
    /// m_consume_obj).
    pub fn feed_companion_pet(&mut self, pet_id: ActorId, nutrition: u32) -> Vec<GameEvent> {
        let Some(pet) = self.arena.actors.get_mut(pet_id) else {
            return Vec::new();
        };
        if !pet.is_tame {
            return Vec::new();
        }
        // C dog_eat (dogmove.c): a meal makes it tamer, up to 20
        if pet.tameness < 20 {
            pet.tameness += 1;
        }
        pet.hp = (pet.hp + nutrition / 20).min(pet.max_hp);
        Vec::new()
    }
}
