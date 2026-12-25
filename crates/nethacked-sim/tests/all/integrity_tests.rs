//! Simulation integrity regressions: damage, genocide, wands/wishes, melee variance, timers.

use nethacked_arena::ItemLocation;
use nethacked_core::Reply;
use nethacked_data::{create_item_record, create_monster_record, ItemKindId, MonsterSpeciesId};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld, Tile};
use nethacked_types::{TrapRecord, TrapType};

fn open_east(sim: &mut SimulationWorld) -> Coord {
    let hero = sim.player_id;
    sim.arena.actors.retain(|id, _| id == hero);
    let p = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let east = Coord::new(p.x + 1, p.y).unwrap();
    sim.level.set_tile(east, Tile::Room);
    if let Some(id) = sim.actor_at(east) {
        sim.arena.actors.remove(id);
    }
    east
}

/// The game after the step east by whose dice the trap's missile hit.
fn killed_going_east(sim: &SimulationWorld) -> SimulationWorld {
    let step = |seed| {
        let mut sim = sim.clone();
        sim.rng = rand::SeedableRng::seed_from_u64(seed);
        sim.step_player_action(ActionAst::Move(Direction::East));
        sim
    };
    let hit = |s: &SimulationWorld| s.arena.actors[s.player_id].is_dead;
    (0..40).map(step).find(hit).expect("a missile that hits")
}

#[test]
fn arrow_trap_at_one_hp_kills_without_wrapping() {
    let mut sim = SimulationWorld::new_with_seed(6);
    let east = open_east(&mut sim);
    sim.level
        .traps
        .insert(east, TrapRecord::new(TrapType::Arrow, east));
    sim.arena.actors.get_mut(sim.player_id).unwrap().hp = 1;
    let sim = killed_going_east(&sim);
    let p = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(p.hp, 0);
    assert!(p.is_dead);
}

/// C trap.c: the arrow and dart traps hit through thitu(.., "arrow") and
/// thitu(.., "little dart"), whose names are the killer (KILLED_BY_AN).
#[test]
fn arrow_and_dart_traps_kill_by_their_missile() {
    for (trap_type, en, uk) in [
        (TrapType::Arrow, "killed by an arrow", "убитий: стріла"),
        (
            TrapType::Dart,
            "killed by a little dart",
            "убитий: маленький дротик",
        ),
    ] {
        let mut sim = SimulationWorld::new_with_seed(6);
        let east = open_east(&mut sim);
        let trap = TrapRecord::new(trap_type, east);
        sim.level.traps.insert(east, trap);
        sim.arena.actors.get_mut(sim.player_id).unwrap().hp = 1;
        let mut sim = killed_going_east(&sim);
        assert_eq!(sim.killer_text().as_deref(), Some(en));
        sim.set_locale(nethacked_types::Locale::Uk);
        assert_eq!(sim.killer_text().as_deref(), Some(uk));
    }
}

#[test]
fn damage_player_saturates_and_marks_death() {
    let mut sim = SimulationWorld::new_with_seed(5);
    sim.arena.actors.get_mut(sim.player_id).unwrap().hp = 3;
    let ev = sim.damage_player(2, "test");
    assert_eq!(ev, [nethacked_sim::GameEvent::HeroHurt]);
    assert!(!sim.arena.actors.get(sim.player_id).unwrap().is_dead);
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().hp, 1);
    let ev = sim.damage_player(50, "an arrow trap");
    let p = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(p.hp, 0);
    assert!(p.is_dead);
    assert!(!ev.is_empty());
}

fn genocide_scroll(sim: &mut SimulationWorld, buc: Buc) -> usize {
    let scroll = create_item_record(
        ItemKindId::SCR_GENOCIDE,
        ItemLocation::CarriedBy(sim.player_id),
        buc,
    );
    let id = sim.arena.spawn_item(scroll);
    sim.arena
        .items_carried_by(sim.player_id)
        .iter()
        .position(|&i| i == id)
        .unwrap()
}

#[test]
fn blessed_genocide_spares_non_lich_actors_and_drops_items() {
    let mut sim = SimulationWorld::new_with_seed(77);
    let p = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let c1 = Coord::new(p.x + 2, p.y).unwrap();
    let c2 = Coord::new(p.x + 3, p.y).unwrap();
    let lich = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::MASTER_LICH,
        c1,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    let dog = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::LITTLE_DOG,
        c2,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    let loot = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(lich),
        Buc::Uncursed,
    ));
    let before = sim.arena.actors.len();

    let idx = genocide_scroll(&mut sim, Buc::Blessed);
    sim.step_player_action(ActionAst::Read(idx));
    sim.step_player_action(ActionAst::Answer(Reply::Text("L".into())));

    assert!(!sim.arena.actors.contains_key(lich));
    assert!(sim.arena.actors.contains_key(dog));
    assert_eq!(sim.arena.actors.len(), before - 1);
    assert_eq!(
        sim.arena.items.get(loot).unwrap().location,
        ItemLocation::Floor(c1)
    );
}

// C: mon.c kill_genocided_monsters -> mondead -> m_detach -> unstuck
#[test]
fn a_hero_held_by_a_genocided_monster_is_free() {
    let mut sim = SimulationWorld::new_with_seed(77);
    let p = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let lich = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::LICH,
        Coord::new(p.x + 1, p.y).unwrap(),
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    sim.set_ustuck(Some(lich));
    let idx = genocide_scroll(&mut sim, Buc::Blessed);
    sim.step_player_action(ActionAst::Read(idx));
    sim.step_player_action(ActionAst::Answer(Reply::Text("L".into())));
    assert!(!sim.arena.actors.contains_key(lich));
    assert_eq!(sim.plight.ustuck, None);
}

#[test]
fn uncursed_genocide_hits_bestiary_goblins() {
    let mut sim = SimulationWorld::new_with_seed(78);
    let p = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let gob = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::GOBLIN,
        Coord::new(p.x + 2, p.y).unwrap(),
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    let idx = genocide_scroll(&mut sim, Buc::Uncursed);
    sim.step_player_action(ActionAst::Read(idx));
    sim.step_player_action(ActionAst::Answer(Reply::Text("goblin".into())));
    assert!(!sim.arena.actors.contains_key(gob));
    assert!(
        sim.mvflags(nethacked_data::MonsterSpeciesId::GOBLIN) & nethacked_sim::mvitals::G_GENOD
            != 0
    );
}

#[test]
fn monster_class_lookup() {
    assert_eq!(nethacked_data::monster_class_of("master lich"), Some('L'));
    assert_eq!(nethacked_data::monster_class_of("GOBLIN"), Some('o'));
    assert_eq!(nethacked_data::monster_class_of("no such thing"), None);
    // Class letters follow C defsym.h: skeleton is S_ZOMBIE 'Z', gnome S_GNOME 'G', ghost S_GHOST ' '.
    assert_eq!(nethacked_data::monster_class_of("skeleton"), Some('Z'));
    assert_eq!(nethacked_data::monster_class_of("gnome"), Some('G'));
    assert_eq!(nethacked_data::monster_class_of("ghost"), Some(' '));
    assert_eq!(nethacked_data::monster_class_of("dwarf"), Some('h'));
}

fn has_item(sim: &SimulationWorld, name: &str) -> bool {
    sim.arena.items.values().any(|it| it.name == name)
}

#[test]
fn zap_without_wand_is_free_noop() {
    let mut sim = SimulationWorld::new_with_seed(90);
    for id in sim.arena.items_carried_by(sim.player_id) {
        if sim.arena.items.get(id).unwrap().class == nethacked_types::ItemClass::Wand {
            sim.arena.items.remove(id);
        }
    }
    let energy = sim.scheduler.hero_energy;
    let ev = sim.step_player_action(ActionAst::ZapWand {
        dir: Direction::East,
        energy: 6,
    });
    assert!(ev.iter().any(|e| format!("{e:?}").contains("no wand")));
    assert!(!ev
        .iter()
        .any(|e| matches!(e, nethacked_sim::GameEvent::BeamPropagated { .. })));
    assert_eq!(sim.scheduler.hero_energy, energy);
}

#[test]
fn wish_requires_charged_wand_of_wishing() {
    // no pet: the rolls of this seed are the ones without its draws
    let mut sim = SimulationWorld::new_with_character(
        0,
        nethacked_data::CharacterConfig {
            pettype: nethacked_data::PetType::None,
            ..Default::default()
        },
    );
    let swords_before = sim
        .arena
        .items
        .values()
        .filter(|it| it.name == "long sword")
        .count();
    sim.step_player_action(ActionAst::Wish("long sword".into()));
    assert_eq!(
        sim.arena
            .items
            .values()
            .filter(|it| it.name == "long sword")
            .count(),
        swords_before
    );

    sim.arena.spawn_item(create_item_record(
        ItemKindId::WAN_WISHING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let held = sim.invent().len();
    sim.step_player_action(ActionAst::Wish("a blessed +2 long sword".into()));
    let pack = sim.invent();
    assert_eq!(pack.len(), held + 1);
    let mut pack = pack.into_iter().map(|id| &sim.arena.items[id]);
    let sword = pack
        .find(|it| it.name == "long sword" && it.buc == Buc::Blessed && it.enchantment == 2)
        .expect("wish granted");
    assert_eq!(sword.buc, Buc::Blessed);
    assert_eq!(sword.enchantment, 2);
    // Wand had 1 charge: the next wish must not create anything.
    let dagger_count_before = sim
        .arena
        .items
        .values()
        .filter(|it| it.name == "dagger")
        .count();
    sim.step_player_action(ActionAst::Wish("dagger".into()));
    assert_eq!(
        sim.arena
            .items
            .values()
            .filter(|it| it.name == "dagger")
            .count(),
        dagger_count_before
    );
}

#[test]
fn wishing_for_the_amulet_gives_imitation() {
    let mut sim = SimulationWorld::new_with_seed(92);
    sim.arena.spawn_item(create_item_record(
        ItemKindId::WAN_WISHING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    sim.step_player_action(ActionAst::Wish("the Amulet of Yendor".into()));
    assert!(!has_item(&sim, "Amulet of Yendor"));
    assert!(has_item(
        &sim,
        "cheap plastic imitation of the Amulet of Yendor"
    ));
}

#[test]
fn wish_substring_does_not_match() {
    let mut sim = SimulationWorld::new_with_seed(93);
    sim.arena.spawn_item(create_item_record(
        ItemKindId::WAN_WISHING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let before = sim.arena.items.len();
    // "sword" itself is any sword, in C (objnam.c o_ranges)
    sim.step_player_action(ActionAst::Wish("swor".into()));
    assert_eq!(sim.arena.items.len(), before);
    assert!(sim.pending_question().is_some(), "asks again");
}

#[test]
fn catalog_wands_start_charged() {
    let w = create_item_record(ItemKindId::WAN_STRIKING, ItemLocation::Limbo, Buc::Uncursed);
    assert_eq!(w.enchantment, 6);
    let w = create_item_record(ItemKindId::WAN_WISHING, ItemLocation::Limbo, Buc::Uncursed);
    assert_eq!(w.enchantment, 1);
    let s = create_item_record(ItemKindId::LONG_SWORD, ItemLocation::Limbo, Buc::Uncursed);
    assert_eq!(s.enchantment, 0);
}

#[test]
fn normalize_wish_strips_articles() {
    assert_eq!(
        nethacked_sim::normalize_wish_name("  The Amulet of Yendor "),
        "amulet of yendor"
    );
    assert_eq!(
        nethacked_sim::normalize_wish_name("an elven mithril-coat"),
        "elven mithril-coat"
    );
}

#[test]
fn melee_outcomes_vary_with_seed() {
    use std::collections::BTreeSet;
    let mut outcomes = BTreeSet::new();
    for seed in 0..40u64 {
        let mut sim = SimulationWorld::new_with_seed(seed);
        let east = open_east(&mut sim);
        let mut mon = create_monster_record(
            MonsterSpeciesId::GOBLIN,
            east,
            &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
        );
        mon.hp = 1000;
        mon.max_hp = 1000;
        // C to-hit: tmp = 1 + AC 13 + lvl 1 + long sword unskilled -4 = 11, so a
        // d20 of 1..=10 hits (~50%): both misses and varied damage occur.
        mon.ac = 13;
        let mid = sim.arena.spawn_actor(mon);
        sim.step_player_action(ActionAst::MeleeAttack(east));
        let hp = sim.arena.actors.get(mid).map(|m| m.hp).unwrap_or(0);
        outcomes.insert(1000 - hp);
    }
    assert!(outcomes.len() >= 3, "melee is not random: {outcomes:?}");
}

#[test]
fn bumping_a_wall_does_not_tick_prayer_timeout() {
    let mut sim = SimulationWorld::new_with_seed(13);
    let p = sim.arena.actors.get(sim.player_id).unwrap().coord;
    assert!(p.x > 0, "seed 13 player position must have x > 0");
    let west = Coord::new(p.x - 1, p.y).unwrap();
    sim.level.set_tile(west, Tile::VWALL);
    sim.gods.ublesscnt = 100;
    let turn = sim.scheduler.turn;
    for _ in 0..10 {
        sim.step_player_action(ActionAst::Move(Direction::West));
    }
    assert_eq!(sim.scheduler.turn, turn, "wall bump should take no time");
    assert_eq!(sim.gods.ublesscnt, 100);
}

#[test]
fn fake_amulet_does_not_win_the_game() {
    let mut sim = SimulationWorld::new_with_seed(94);
    sim.arena.spawn_item(create_item_record(
        ItemKindId::WAN_WISHING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    sim.step_player_action(ActionAst::Wish("the Amulet of Yendor".into()));
    let fake = sim
        .arena
        .items
        .iter()
        .find(|(_, it)| it.name == "cheap plastic imitation of the Amulet of Yendor")
        .map(|(id, _)| id)
        .expect("fake amulet");
    sim.arena.items.get_mut(fake).unwrap().location = ItemLocation::CarriedBy(sim.player_id);
    let up = sim.level.stairs_up;
    sim.arena.actors.get_mut(sim.player_id).unwrap().coord = up;
    assert_eq!(sim.depth, 1);
    let ev = sim.step_player_action(ActionAst::Ascend);
    assert!(!ev
        .iter()
        .any(|e| matches!(e, nethacked_sim::GameEvent::Victory)));
}

#[test]
fn wished_wands_keep_initial_charges() {
    let mut sim = SimulationWorld::new_with_seed(95);
    for q in ["wand of striking", "+100 wand of death"] {
        let mut w = create_item_record(
            ItemKindId::WAN_WISHING,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        );
        w.enchantment = 3;
        sim.arena.spawn_item(w);
        sim.step_player_action(ActionAst::Wish(q.into()));
    }
    for name in ["wand of striking", "wand of death"] {
        let mut pack = sim.invent().into_iter().map(|id| &sim.arena.items[id]);
        let w = pack.find(|it| it.name == name);
        let w = w.unwrap_or_else(|| panic!("{name} not wished"));
        // C mksobj_init: rn1(5, 4), and no wish gives more than that
        assert!(
            (4..=8).contains(&w.enchantment),
            "{name}: {}",
            w.enchantment
        );
    }
}
