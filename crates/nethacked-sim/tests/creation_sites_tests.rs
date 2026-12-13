//! M4 X3: the product sites that make an object in play go through `mksobj`
//! (mon.c `make_corpse`, pray.c's gift, bones.c and restore.c), so what the
//! hero knows of a new object is what C leaves her.
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, GameEvent, SimulationWorld, Tile};
use rand::{Rng, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

const HERO: Coord = Coord::new_unchecked(20, 10);
const NEXT: Coord = Coord::new_unchecked(21, 10);

/// A hero alone in an open room with an empty pack.
fn world(seed: u64) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(seed);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.arena.items.clear();
    w.unpaid_items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERO;
    w.scheduler.turn = 73;
    w
}

/// A dead monster of `species` at `NEXT`, not yet reported.
fn dead(w: &mut SimulationWorld, species: M) -> ActorId {
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let mut mon = w
        .ruleset
        .create_monster_record_by_id(species, NEXT, &mut rng)
        .unwrap();
    mon.is_dead = true;
    w.arena.spawn_actor(mon)
}

fn corpses(w: &SimulationWorld) -> Vec<ItemId> {
    let on = |(_, i): &(ItemId, &nethacked_arena::ItemRecord)| i.is_corpse();
    w.arena.items.iter().filter(on).map(|(id, _)| id).collect()
}

#[test]
fn a_wands_kill_leaves_the_same_corpse() {
    let mut w = world(15);
    w.ident = 700;
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut wand = w
        .ruleset
        .create_item_record_by_id(K::WAN_DEATH, at, Buc::Uncursed)
        .unwrap();
    wand.enchantment = 4;
    let wand = w.arena.spawn_item(wand);
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let mut ant = w
        .ruleset
        .create_monster_record_by_id(M::GIANT_ANT, NEXT, &mut rng)
        .unwrap();
    (ant.speed, ant.movement) = (0, 0);
    let ant_id = w.arena.spawn_actor(ant);
    let index = w.invent().iter().position(|i| *i == wand).unwrap();
    let events = w.step_player_action(ActionAst::ZapSelectedWand {
        item_index: index as u32,
        expected_item: Some(wand),
        dir: Direction::East,
        energy: 6,
    });
    let corpse = *corpses(&w).first().expect("the ant left a corpse");
    assert_eq!(w.arena.items[corpse].obj.o_id, 700);
    assert!(!w.arena.items[corpse].obj.bknown);
    assert!(!w.doname(corpse).contains("uncursed"));
}