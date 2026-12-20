//! What the legacy zap does once its wand is spent: what it does to the
//! engulfer around the hero, C bhitm's newcham of the monsters it changed,
//! and the wand that turns to dust.

use super::Disclosure;
use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ItemId;
use nethacked_types::Direction;

/// What the zap leaves to the world: the engulfer it strikes (C
/// `weffects` with `u.uswallow`), then the monsters it changed.
pub(super) fn after_zap(
    world: &mut SimulationWorld,
    (shown, survivor, dir): (&[Disclosure], Option<ItemId>, Direction),
    events: &mut Vec<GameEvent>,
) {
    if let Some(wand) = survivor.filter(|_| shown.contains(&Disclosure::Engulfer)) {
        world.zap_engulfer(wand, dir, events);
    }
    polymorph_after_zap(world, shown, events);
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

/// zap.c:2677-2679 `if (obj && obj->spe < 0)`: only a surviving negative-charge
/// wand reaches the accepted LIFE finalizer, which emits the dust line itself.
/// The test keeps the others (including definition-less ones the finalizer
/// would refuse before its sign check, world.rs:1001-1003) away from it.
pub(in crate::actions) fn turn_to_dust(
    world: &mut SimulationWorld,
    wand: ItemId,
    events: &mut Vec<GameEvent>,
) {
    let object = world.arena.items.get(wand);
    let spent = object.is_some_and(|object| object.enchantment < 0);
    if spent && world.finalize_wand_lifetime(Some(wand), events).is_err() {
        events.push(GameEvent::LogMessage {
            text: "The wand cannot be retired: its accounting is inconsistent.".into(),
        });
    }
}
