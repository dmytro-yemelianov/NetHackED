//! The game stands on C's levels: the ways between its dungeons, the four things a hero wins the
//! game with, and the prize of Sokoban.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld, WornMask};
use nethacked_types::{BranchId, Buc, Coord, Direction, DoorState, Tile, TrapRecord, TrapType};
use rand::SeedableRng;

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;

/// A hero alone on the level C calls `name`, in a dungeon of her own.
fn on(seed: u64, name: &str) -> SimulationWorld {
    let mut w = one_hero::new(seed);
    (w.current_branch, w.depth) = support_made::level_called(&w, name);
    w.unpack_or_generate_level(w.current_branch, w.depth);
    let hero = w.player_id;
    (w.arena.actors[hero].hp, w.arena.actors[hero].max_hp) = (5000, 5000);
    w
}

/// Who carries the things of `kind` on the level; `None` for one on the floor.
fn holders(w: &SimulationWorld, kind: K) -> Vec<Option<ActorId>> {
    let name = nethacked_data::get_item_archetype(kind).name; // static-ok: C's name of it
    let things = w.arena.items.values().filter(|i| i.name == name);
    let holder = things.map(|i| match i.location {
        ItemLocation::CarriedBy(who) => Some(who),
        _ => None,
    });
    holder.collect()
}

/// The monster that stands on the thing of `kind`.
fn sleeper_on(w: &SimulationWorld, kind: K) -> ActorId {
    let name = nethacked_data::get_item_archetype(kind).name; // static-ok: C's name of it
    let thing = w.arena.items.values().find(|i| i.name == name);
    let Some(ItemLocation::Floor(at)) = thing.map(|i| i.location.clone()) else {
        panic!("{name} is on the floor");
    };
    let who = w.actor_at(at).expect("one stands on it");
    assert!(w.arena.actors[who].mon.iswiz && w.arena.actors[who].mon.msleeping);
    who
}

// C: makemon.c m_initinv, m_initweap; sanctum.lua, x-goal.lua, tower1.lua, wizard1.lua
#[test]
fn each_of_the_four_is_with_the_one_who_guards_it() {
    for seed in 1..=5 {
        let w = on(seed, "sanctum");
        let amulet = holders(&w, K::AMULET_OF_YENDOR);
        assert_eq!(amulet.len(), 1, "seed {seed}");
        let priest = amulet[0].expect("the high priest has it");
        assert!(w.inhistemple(Some(priest)));
        for (level, kind) in [
            ("x-goal", K::BELL_OF_OPENING),
            ("tower1", K::CANDELABRUM_OF_INVOCATION),
            ("wizard1", K::SPE_BOOK_OF_THE_DEAD),
        ] {
            let w = on(seed, level);
            let who = holders(&w, kind);
            assert_eq!(who.len(), 1, "seed {seed}, {level}");
            // the Wizard sleeps on his book, the others carry what they guard
            let who = who[0].unwrap_or_else(|| sleeper_on(&w, kind));
            assert_ne!(who, w.player_id);
            assert!(holders(&w, K::AMULET_OF_YENDOR).is_empty());
        }
    }
}

/// Put the hero, alone, at `at`.
fn alone_at(w: &mut SimulationWorld, at: Coord) {
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    w.arena.actors[hero].coord = at;
}

// C: do.c dodown, doup; wizard1.lua, wizard2.lua
#[test]
fn a_ladder_of_the_wizards_tower_leads_to_the_other_end_of_it() {
    let mut w = on(3, "wizard2");
    let depth = w.depth;
    let ladder = |w: &SimulationWorld, up: bool| {
        let mut all = w.level.stairs.iter();
        let ladder = all.find(|s| s.isladder && s.up == up).expect("a ladder");
        Coord::new_unchecked(ladder.sx as usize, ladder.sy as usize)
    };
    let up = ladder(&w, true);
    alone_at(&mut w, up);
    w.step_player_action(ActionAst::Ascend);
    assert_eq!((w.current_branch, w.depth), (BranchId::Gehennom, depth - 1));
    let down = ladder(&w, false);
    assert_eq!(w.hero_coord(), down);
    alone_at(&mut w, down);
    w.step_player_action(ActionAst::Descend);
    assert_eq!((w.depth, w.hero_coord()), (depth, up));
}

/// Boulders on the floor, holes and pits, and prizes of a level of Sokoban.
fn puzzle(w: &SimulationWorld) -> (usize, usize, usize) {
    let floor = |i: &&nethacked_arena::ItemRecord| matches!(i.location, ItemLocation::Floor(_));
    let kinds = w.arena.items.values().filter(floor);
    let names: Vec<&str> = kinds.map(|i| i.name.as_str()).collect();
    let count = |name: &str| names.iter().filter(|&&n| n == name).count();
    let hole = |t: TrapType| matches!(t, TrapType::Pit | TrapType::Hole);
    let traps = w.level.traps.values().filter(|t| hole(t.trap_type));
    let prizes = count("bag of holding") + count("amulet of reflection");
    (count("boulder"), traps.count(), prizes)
}

// C: soko1-1.lua .. soko4-2.lua
#[test]
fn sokoban_has_its_puzzles_and_one_prize() {
    for seed in 1..=8 {
        for (name, prize) in [("soko4", 0), ("soko3", 0), ("soko2", 0), ("soko1", 1)] {
            let mut w = on(seed, name);
            let (boulders, holes, prizes) = puzzle(&w);
            assert!(holes > 0 && boulders >= holes, "seed {seed}, {name}");
            assert_eq!(prizes, prize, "seed {seed}, {name}");
            assert!(w.level.flags.sokoban_rules);
            if prize == 1 {
                // away and back: the level is the one she left
                let was = puzzle(&w);
                let down = w.level.stairs_down;
                alone_at(&mut w, down);
                w.step_player_action(ActionAst::Descend);
                w.step_player_action(ActionAst::Ascend);
                assert_eq!((w.current_branch, w.depth), (BranchId::Sokoban, 1));
                assert_eq!(puzzle(&w), was, "seed {seed}");
            }
        }
    }
}

// C: dbridge.c destroy_drawbridge; castle.lua
#[test]
fn the_bridge_of_the_castle_falls_to_a_wand_of_striking() {
    let mut chains = 0;
    for seed in 0..10 {
        let mut w = on(2, "castle");
        let bridge = (1..79).flat_map(|x| (0..21).map(move |y| Coord::new_unchecked(x, y)));
        let bridge = bridge
            .into_iter()
            .find(|&c| matches!(w.level.get_tile(c), Tile::Drawbridge { .. }));
        let bridge = bridge.expect("the drawbridge");
        // the level may be flipped: the portcullis is on either side
        let way = [Direction::East, Direction::West].into_iter();
        let way = way.map(|d| (d, bridge.step(d).unwrap()));
        let mut gate = way.filter(|&(_, c)| *w.level.get_tile(c) == Tile::DrawbridgeWall);
        let (dir, wall) = gate.next_back().expect("the portcullis");
        let shore = Coord::new_unchecked(2 * bridge.x - wall.x, bridge.y);
        w.level.set_tile(shore, Tile::Room);
        alone_at(&mut w, shore);
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let pack = ItemLocation::CarriedBy(w.player_id);
        let mut wand = create_item_record(K::WAN_STRIKING, pack, Buc::Uncursed);
        wand.enchantment = 5;
        let wand = w.arena.spawn_item(wand);
        let place = w.invent().iter().position(|&i| i == wand).unwrap();
        w.step_player_action(ActionAst::ZapSelectedWand {
            item_index: place as u32,
            expected_item: Some(wand),
            dir,
            energy: 6,
        });
        assert_eq!(*w.level.get_tile(bridge), Tile::Moat);
        let doorway = Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        };
        assert_eq!(*w.level.get_tile(wall), doorway);
        chains += holders(&w, K::IRON_CHAIN).len();
        let event = &w.plight.uevent;
        assert!(
            event.uopened_dbridge && event.uheard_tune == 3,
            "no use for the tune"
        );
    }
    assert!(chains > 0, "the debris");
}

// C: invent.c addinv_core1
#[test]
fn the_prize_is_a_common_thing_once_she_has_it() {
    let mut w = on(3, "soko1");
    let oid = w.achieveo.soko_prize_oid;
    let mut things = w.arena.items.iter();
    let prize = things.find(|(_, i)| i.obj.o_id == oid && oid != 0);
    let (prize, item) = prize.expect("the prize of Sokoban");
    assert!(item.obj.nomerge);
    let ItemLocation::Floor(at) = item.location else {
        panic!("it lies on the floor");
    };
    // but for the scroll of scare monster of the same square
    let here = |i: &nethacked_arena::ItemRecord| i.location == ItemLocation::Floor(at);
    w.arena.items.retain(|id, i| id == prize || !here(i));
    alone_at(&mut w, at);
    let events = w.step_player_action(ActionAst::PickUp);
    assert!(w.invent().contains(&prize), "{events:?}");
    assert_eq!(w.achieveo.soko_prize_oid, 0);
    assert!(!w.arena.items[prize].obj.nomerge);
}

// C: wizard.c amulet
#[test]
fn the_amulet_grows_warm_near_the_portal() {
    let mut w = on(4, "earth");
    let pack = ItemLocation::CarriedBy(w.player_id);
    let amulet = create_item_record(K::AMULET_OF_YENDOR, pack, Buc::Uncursed);
    let amulet = w.arena.spawn_item(amulet);
    w.setworn(Some(amulet), WornMask::W_AMUL);
    let is_portal = |t: &&TrapRecord| t.trap_type == TrapType::MagicPortal;
    let portal = { w.level.traps.values().find(is_portal).map(|t| t.coord) };
    let portal = portal.expect("the portal to the Plane of Air");
    let told = |w: &mut SimulationWorld, at: Coord| {
        w.arena.actors[w.player_id].coord = at;
        let mut events = Vec::new();
        (0..100).for_each(|_| w.amulet(&mut events));
        let lines = events.into_iter().map(|e| match e {
            GameEvent::LogMessage { text } => text,
            other => panic!("{other:?}"),
        });
        lines.collect::<std::collections::BTreeSet<_>>()
    };
    let feels = |how: &str| [format!("The Amulet of Yendor feels {how}")].into();
    assert_eq!(told(&mut w, portal), feels("hot!"));
    let step = if portal.x > 40 { -1 } else { 1 };
    let off = |n: isize| {
        let x = portal.x as isize + n * step;
        Coord::new_unchecked(x as usize, portal.y)
    };
    assert_eq!(told(&mut w, off(6)), feels("very warm."));
    assert_eq!(told(&mut w, off(11)), feels("warm."));
    assert!(told(&mut w, off(20)).is_empty());
}

// C: teleport.c tele_trap, in_tele_trap
#[test]
fn a_teleportation_trap_whose_end_is_another_sends_her_once() {
    let mut w = one_hero::new(7);
    let here = w.hero_coord();
    let floor = (1..79).flat_map(|x| (0..21).map(move |y| Coord::new_unchecked(x, y)));
    let far = |c: &Coord| c.chebyshev_distance(here) > 4;
    let mut floor = floor.filter(|c| far(c) && *w.level.get_tile(*c) == Tile::Room);
    let there = floor.next().expect("a far square");
    let beside = here.step(Direction::East).unwrap();
    w.level.set_tile(beside, Tile::Room);
    for (at, to) in [(beside, there), (there, beside)] {
        let mut trap = TrapRecord::new(TrapType::Teleport, at);
        trap.launch = Some(to);
        w.level.traps.insert(at, trap);
    }
    w.step_player_action(ActionAst::Move(Direction::East));
    assert_eq!(w.hero_coord(), there);
}
