//! What the legacy zap does once its wand is spent: what it does to the
//! engulfer around the hero, C bhitm's newcham of the monsters it changed,
//! and the wand that turns to dust.

use super::Disclosure;
use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ItemId;
use nethacked_types::Direction;

/// What the zap leaves to the world: the engulfer it strikes (C
/// `weffects` with `u.uswallow`) or the flight of an immediate wand, then
/// the monsters it changed.
pub(super) fn after_zap(
    world: &mut SimulationWorld,
    (shown, survivor, dir): (&[Disclosure], Option<ItemId>, Direction),
    events: &mut Vec<GameEvent>,
) {
    if let Some(wand) = survivor.filter(|_| shown.contains(&Disclosure::Engulfer)) {
        world.zap_engulfer(wand, dir, events);
    }
    if let Some(wand) = survivor.filter(|_| shown.contains(&Disclosure::Immediate)) {
        world.zap_immediate(wand, dir, events);
    }
    if let Some(wand) = survivor.filter(|_| dir == Direction::None) {
        world.zap_opens_or_locks_hero(wand, events);
    }
    cold_after_zap(world, shown, events);
    polymorph_after_zap(world, shown, events);
}

/// The water, the lava and the ice under the hero's ray of cold.
// C: zap.c zap_over_floor
fn cold_after_zap(world: &mut SimulationWorld, shown: &[Disclosure], events: &mut Vec<GameEvent>) {
    let kind = nethacked_data::attack_tables::ZT_COLD; // ZT_WAND(ZT_COLD)
    for d in shown {
        if let Disclosure::Froze(at) = *d {
            world.zap_over_floor(at, kind, &mut false, true, None, events);
        }
    }
}

/// C bhitm's newcham, with its lines, also after the zap. Not modelled:
/// resist and the system shock of rn2(25) (M7).
// C: part of zap.c bhitm
fn polymorph_after_zap(
    world: &mut SimulationWorld,
    shown: &[Disclosure],
    events: &mut Vec<GameEvent>,
) {
    let changed = shown.iter().filter_map(|d| match d {
        Disclosure::Polymorphed(at) => world.actor_at(*at),
        _ => None,
    });
    let flags = crate::mdeath::NC_SHOW_MSG | crate::mdeath::NC_VIA_WAND_OR_SPELL;
    for mon in changed.collect::<Vec<_>>() {
        world.newcham(mon, None, flags, false, events); // the hero's zap
    }
}

/// zap.c:2677-2679 `if (obj && obj->spe < 0)`: a surviving negative-charge
/// wand turns to dust and is used up.
pub(in crate::actions) fn turn_to_dust(
    world: &mut SimulationWorld,
    wand: ItemId,
    events: &mut Vec<GameEvent>,
) {
    world.finalize_wand_lifetime(Some(wand), events);
}
