//! The M3 review's weapons findings, each as C does it, through
//! `step_player_action`: a welded weapon kept by `d` and the container,
//! a refused counted `Q` that leaves one stack, `f`'s "You ready:", a
//! volley ended by death or life saving, a skipping rock, the second
//! punch's to-hit with the alternate weapon, and the names in the weld,
//! two-weapon and cockatrice texts.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, ItemKindId as K, MonsterSpeciesId,
    RoleId,
};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Locale, Tile};

const HERE: Coord = Coord::new_unchecked(10, 5);
const EAST: Coord = Coord::new_unchecked(11, 5);

/// A new hero of `role` at (10,5), alone, with nothing carried, St and Dx
/// 10 and 5000 HP, in a lit room from (5,1) to (20,9) walled by stone.
fn hero(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    // Freed last-first, so new items take the slots (and letters) in order.
    let mut gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    gone.reverse();
    for id in gone {
        w.arena.destroy_item(id);
    }
    for x in 4..=21 {
        for y in 0..=10 {
            let room = (5..=20).contains(&x) && (1..=9).contains(&y);
            let tile = if room { Tile::Room } else { Tile::Stone };
            w.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }
    w.arena.actors[pid].coord = HERE;
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (10, 10);
    (w.progress.attr_base[3], w.progress.attr_max[3]) = (10, 10);
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (5000, 5000);
    w.hero.base_hp = 5000;
    w.hero.base_max_hp = 5000;
    w.player_luck = 0;
    w
}

/// Carries a new `kind` with `buc`, `spe` and `quan`.
fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8, quan: u32) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = create_item_record(kind, at, buc);
    item.enchantment = spe;
    item.weight = item.weight / item.quantity.max(1) * quan;
    item.quantity = quan;
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Runs `action`: its lines, and whether it took time.
fn act(w: &mut SimulationWorld, action: ActionAst) -> (Vec<String>, bool) {
    let turn = (w.scheduler.turn, w.scheduler.hero_energy);
    let events = w.step_player_action(action);
    let took = (w.scheduler.turn, w.scheduler.hero_energy) != turn;
    (lines(&events), took)
}

/// A `species` east of the hero that never moves, with `ac` and `hp`.
#[allow(dead_code)]
fn target(w: &mut SimulationWorld, species: MonsterSpeciesId, ac: i32, hp: u32) -> ActorId {
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut mon = create_monster_record(species, EAST, &mut rng);
    (mon.ac, mon.speed, mon.hp, mon.max_hp) = (ac, 0, hp, hp);
    w.arena.spawn_actor(mon)
}

/// A cursed two-handed sword, wielded: it welds.
fn welded_sword(w: &mut SimulationWorld) -> ItemId {
    let sword = carry(w, K::TWO_HANDED_SWORD, Buc::Cursed, 0, 1);
    let idx = index(w, sword);
    let (said, _) = act(w, ActionAst::Wield(idx));
    assert_eq!(said, ["The two-handed sword welds itself to your hands!"]);
    sword
}

// C: do.c drop -> canletgo
#[test]
fn welded_weapon_cannot_be_dropped() {
    let mut w = hero(RoleId::Valkyrie);
    let sword = welded_sword(&mut w);
    let idx = index(&w, sword);
    let (said, took) = act(&mut w, ActionAst::Drop(idx));
    assert_eq!(said, ["You cannot drop something welded to your hands."]);
    assert!(!took, "ECMD_FAIL");
    assert_eq!(w.uwep(), Some(sword));
    let held = ItemLocation::CarriedBy(w.player_id);
    assert_eq!(w.arena.items[sword].location, held);
}

// C: pickup.c in_container -> weldmsg; menu_loot's one pick takes time
#[test]
fn welded_weapon_cannot_be_stashed() {
    let mut w = hero(RoleId::Valkyrie);
    let sword = welded_sword(&mut w);
    let sack = carry(&mut w, K::SACK, Buc::Uncursed, 0, 1);
    assert!(w.arena.items[sack].is_container);
    let action = ActionAst::PutInContainer {
        item_index: index(&w, sword),
        container_index: index(&w, sack),
    };
    let (said, took) = act(&mut w, action);
    assert_eq!(said, ["Your two-handed sword is welded to your hands!"]);
    assert!(took);
    assert_eq!(w.uwep(), Some(sword));
    let held = ItemLocation::CarriedBy(w.player_id);
    assert_eq!(w.arena.items[sword].location, held);
}

// C: wield.c doquiver_core -> unsplitobj
#[test]
fn refused_counted_quiver_keeps_one_stack() {
    let mut w = hero(RoleId::Valkyrie);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    let weight = w.arena.items[daggers].weight;
    w.set_uquiver(Some(daggers));
    let action = ActionAst::QuiverCount {
        item: daggers,
        count: 3,
    };
    let (said, took) = act(&mut w, action);
    assert_eq!(said, ["That ammunition is already readied!"]);
    assert!(!took);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers]);
    let stack = &w.arena.items[daggers];
    assert_eq!((stack.quantity, stack.weight), (5, weight));
    assert_eq!(w.uquiver(), Some(daggers));
    // Part of the gold is refused, and the gold stays one stack.
    let gold = carry(&mut w, K::GOLD_PIECE, Buc::Uncursed, 0, 50);
    let action = ActionAst::QuiverCount {
        item: gold,
        count: 3,
    };
    let (said, took) = act(&mut w, action);
    assert_eq!(said, ["You can't ready only part of your gold."]);
    assert!(!took);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers, gold]);
    assert_eq!(w.arena.items[gold].quantity, 50);
}

// C: dothrow.c dofire -> doquiver_core("fire")
#[test]
fn readying_to_fire_says_you_ready() {
    let mut w = hero(RoleId::Valkyrie);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    // prinv before setuqwep: no "(at the ready)"
    let said = lines(&w.ready_to_fire(daggers, 0));
    assert_eq!(said, ["You ready: a - 5 +0 daggers."]);
    assert_eq!(w.uquiver(), Some(daggers));
    // With a count, the part is readied in its own slot.
    w.set_uquiver(None);
    let said = lines(&w.ready_to_fire(daggers, 2));
    assert_eq!(said, ["You ready: b - 2 +0 daggers."]);
    let part = w.uquiver().expect("the part is readied");
    assert_eq!(w.arena.items[part].quantity, 2);
    assert_eq!(w.arena.items[daggers].quantity, 3);
}
