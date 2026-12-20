//! The legacy caller's wand backfire tail over the World's disjoint fields.

use super::{backfire_working, stored_billing, wand, BackfireEnd, BackfireError};
use crate::item_lifetime::WornRefs;
use crate::{GameEvent, SimulationWorld};

/// [`backfire_working`] over the World's disjoint fields (the legacy
/// caller). The properties a destroyed worn item gave leave the monsters'
/// memory once the world is whole again, as C setnotworn's
/// `monstunseesu_prop` (F149).
// C: zap.c backfire; worn.c setnotworn
pub(super) fn backfire_world(
    world: &mut SimulationWorld,
    backfire: wand::Backfire,
    events: &mut Vec<GameEvent>,
) -> Result<BackfireEnd, BackfireError> {
    let explodes = world.suddenly_explodes(backfire.wand);
    let hero = (world.load(), world.half_physical_damage());
    let wizard = world.role_id == Some(nethacked_data::RoleId::Wizard);
    let mut worn = WornRefs::new(&mut world.worn, &mut world.hero_props, wizard);
    let end = backfire_working(
        backfire,
        Some(explodes),
        world.player_id,
        hero,
        &world.ruleset,
        world.locale,
        &mut world.arena.items,
        &mut worn,
        &mut world.object_timers,
        &mut world.billing,
        &mut world.unpaid_items,
        stored_billing(&world.stored_levels),
        &mut world.arena.actors,
        &mut world.hero,
        &mut world.progress,
        &mut world.scheduler,
        &mut world.rng,
        events,
    );
    for prop in worn.lost {
        world.monstunseesu_prop(prop);
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_lifetime::Unwear;
    use nethacked_data::{CharacterConfig, ItemKindId as K, Prop, WornMask};

    /// worn.c setnotworn: a ring that goes takes its property along, for
    /// the caller's `monstunseesu_prop` (F149). No action disposes of a
    /// worn ring this way yet (a backfire takes the wand alone).
    #[test]
    fn an_unworn_ring_gives_up_its_property() {
        let mut w = SimulationWorld::new_with_character(33, CharacterConfig::default());
        let ring = w.mksobj(K::RIN_POISON_RESISTANCE, false, false);
        w.setworn(Some(ring), WornMask::W_RINGL);
        let mut worn = WornRefs::new(&mut w.worn, &mut w.hero_props, false);
        worn.setnotworn(&w.arena.items, &w.ruleset, ring);
        assert_eq!(worn.lost, vec![Prop::PoisonRes]);
    }
}
