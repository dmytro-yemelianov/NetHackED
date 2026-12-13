//! A small level for the tests of monsters that walk: one lit room with the
//! hero in it and nobody else.
#![allow(dead_code)]

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{create_item_record, create_monster_record, ItemKindId, MonsterSpeciesId};
use nethacked_dungeon::DungeonLevel;
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::{Coord, Tile, TrapRecord, TrapState, TrapType, COLNO, ROWNO};

/// The hero's square in [`room`].
pub const HERO: (usize, usize) = (20, 10);

pub fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// Columns 5 to 30 and rows 5 to 15 are floor, all else is stone; the hero
/// stands at [`HERO`] and carries nothing.
pub fn room() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(11);
    let pid = w.player_id;
    for worn in w.arena.items_carried_by(pid) {
        w.setnotworn(worn);
    }
    w.arena.actors.retain(|id, _| id == pid);
    w.arena.items.clear();
    w.level = DungeonLevel::new_solid(Tile::Stone);
    for x in 5..=30 {
        for y in 5..=15 {
            w.level.set_tile(at(x, y), Tile::Room);
        }
    }
    w.level.lit = Some(vec![vec![true; ROWNO]; COLNO]);
    put_hero(&mut w, at(HERO.0, HERO.1));
    w
}

pub fn put_hero(w: &mut SimulationWorld, c: Coord) {
    let pid = w.player_id;
    w.arena.actors[pid].coord = c;
}

/// A hostile monster that knows where the hero is.
pub fn spawn(w: &mut SimulationWorld, species: MonsterSpeciesId, c: Coord) -> ActorId {
    let mut rec = create_monster_record(species, c, &mut w.rng.clone());
    let here = w.hero_coord();
    rec.is_peaceful = false;
    (rec.mon.mux, rec.mon.muy) = (here.x as i16, here.y as i16);
    w.arena.spawn_actor(rec)
}

/// An object in the pack of `mon`.
pub fn give(w: &mut SimulationWorld, mon: ActorId, kind: ItemKindId) -> ItemId {
    let rec = create_item_record(kind, ItemLocation::CarriedBy(mon), Buc::Uncursed);
    w.arena.spawn_item(rec)
}

/// An object on the floor.
pub fn drop_at(w: &mut SimulationWorld, c: Coord, kind: ItemKindId) -> ItemId {
    let rec = create_item_record(kind, ItemLocation::Floor(c), Buc::Uncursed);
    w.arena.spawn_item(rec)
}

pub fn set_trap(w: &mut SimulationWorld, c: Coord, trap_type: TrapType) {
    let trap = TrapRecord {
        id: 0,
        trap_type,
        state: TrapState::Hidden,
        coord: c,
    };
    w.level.traps.insert(c, trap);
}

/// Gives the hero a property (C `E<name>`, as from a ring).
pub fn grant(w: &mut SimulationWorld, p: nethacked_data::Prop) {
    w.hero_props.get_mut(p).extrinsic = nethacked_data::WornMask::W_RINGL.bits();
}
