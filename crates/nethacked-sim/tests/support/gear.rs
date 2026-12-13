//! Monsters with things, next to a hero who sees them, for the gear tests.
#![allow(dead_code)] // each test file uses its part

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::{Buc, Coord, GameEvent, SimulationWorld};

/// The hero stands on (10, 5) of a lit floor, five squares by five.
pub const HERO: Coord = Coord::new_unchecked(10, 5);

/// A hostile monster with an empty pack on `x`, 5.
pub fn monster(w: &mut SimulationWorld, name: &str, x: usize) -> ActorId {
    let at = Coord::new_unchecked(x, 5);
    let mon = w.spawn_monster_by_name(name, at).expect(name);
    for id in w.minvent(mon) {
        w.arena.destroy_item(id);
    }
    let m = &mut w.arena.actors[mon];
    assert_eq!(m.coord, at, "{name} stands where the test wants it");
    (m.is_peaceful, m.is_tame, m.tameness) = (false, false, 0);
    mon
}

/// A new object in the monster's pack, looked at, at its head.
pub fn give(w: &mut SimulationWorld, mon: ActorId, kind: K, buc: Buc, spe: i8) -> ItemId {
    super::pack_hero::new_object(w, kind, ItemLocation::CarriedBy(mon), buc, spe)
}

/// [`give`] of an object the monster wears in the slot `mask`.
pub fn give_worn(
    w: &mut SimulationWorld,
    mon: ActorId,
    kind: K,
    buc: Buc,
    spe: i8,
    mask: WornMask,
) -> ItemId {
    let id = give(w, mon, kind, buc, spe);
    w.arena.items[id].obj.owornmask = mask.bits();
    w.arena.actors[mon].mon.misc_worn_check |= mask.bits();
    if mask == WornMask::W_WEP {
        w.arena.actors[mon].mon.misc_worn_check &= !mask.bits();
        w.arena.actors[mon].mon.mw = Some(id);
    }
    id
}

/// The monster sits on its square; nobody sees what it does.
pub fn blind_hero(w: &mut SimulationWorld) {
    w.hero.afflictions.transient.blinded = 100;
}

/// The lines `f` says.
pub fn said(
    w: &mut SimulationWorld,
    f: impl FnOnce(&mut SimulationWorld, &mut Vec<GameEvent>),
) -> Vec<String> {
    let mut events = Vec::new();
    f(w, &mut events);
    super::pack_hero::lines(&events)
}

/// The `WornMask` bits of an object.
pub fn worn(w: &SimulationWorld, id: ItemId) -> u32 {
    w.arena.items[id].obj.owornmask
}

/// The draws of a call in C's order: function, argument, result. The test then
/// asks `tape_left() == 0`.
pub fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |(func, arg, result): &(&str, i64, i64)| nethacked_sim::oracle::Draw {
        func: (*func).into(),
        args: vec![*arg],
        result: *result,
        site: String::new(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

/// Writes C `obj->corpsenm`, by the C name of the species.
pub fn of_species(w: &mut SimulationWorld, obj: ItemId, species: &str) {
    let species = nethacked_arena::CorpseSpecies::Vanilla(species.into());
    let item = &mut w.arena.items[obj];
    if item.corpse_species.is_some() {
        item.corpse_species = Some(species.clone());
    }
    item.obj.corpsenm = Some(species);
}
