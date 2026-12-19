//! Tactical monster abilities (Dragon Breath, Gaze, Spellcasting) and pet
//! feeding. A monster's attacks on the hero are in `mhitu/`.

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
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
