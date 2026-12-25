//! M4 X3: the product sites that make an object in play go through `mksobj`
//! (mon.c `make_corpse`, pray.c's gift, bones.c and restore.c), so what the
//! hero knows of a new object is what C leaves her.
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, GameEvent, SimulationWorld, Tile};
use rand::{Rng, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERO: Coord = Coord::new_unchecked(20, 10);
const NEXT: Coord = Coord::new_unchecked(21, 10);

/// A hero alone in an open room with an empty pack. She has no pet: the
/// seeds below give C's draws without makedog's (P1).
fn world(seed: u64) -> SimulationWorld {
    let config = nethacked_data::CharacterConfig {
        pettype: nethacked_data::PetType::None, // she is alone
        ..Default::default()
    };
    let mut w = one_hero::with(seed, config);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.arena.items.clear();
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

/// Kills a jackal and returns its corpse.
fn kill(w: &mut SimulationWorld) -> ItemId {
    let id = dead(w, M::JACKAL);
    w.make_corpse(id, &mut Vec::new()); // D1: a death now draws corpse_chance first
    *corpses(w).first().expect("a jackal leaves a corpse")
}

#[test]
fn a_kills_corpse_is_not_fully_known() {
    let mut w = world(11);
    let corpse = kill(&mut w);
    let obj = &w.arena.items[corpse].obj;
    // a staged record has every bit set; mksobj's `unknow_object` clears them
    assert!(!obj.bknown && !obj.rknown && !obj.lknown && !obj.cknown);
    assert!(
        !w.doname(corpse).contains("uncursed"),
        "{}",
        w.doname(corpse)
    );
    assert_eq!(w.arena.items[corpse].location, ItemLocation::Floor(NEXT));
}

#[test]
fn a_kills_corpse_takes_the_id_draw() {
    let mut w = world(12);
    w.ident = 500;
    let mut expected = w.rng.clone();
    let step: u32 = expected.random_range(1..=2); // next_ident's rnd(2), before init
    let corpse = kill(&mut w);
    assert_eq!(w.arena.items[corpse].obj.o_id, 500);
    assert_eq!(w.ident, 500 + step);
}

#[test]
fn a_species_without_a_corpse_draws_nothing() {
    let mut w = world(13);
    let id = dead(&mut w, M::FOG_CLOUD);
    let (rng, ident) = (w.rng.clone(), w.ident);
    w.on_actor_killed(id, id, &mut Vec::new());
    assert!(corpses(&w).is_empty());
    assert_eq!(w.ident, ident);
    assert_eq!(w.rng.clone().next_u64(), rng.clone().next_u64());
}

/// Gold that lies where a gold golem dies, seen before: its count, and
/// whether the hero still knows how it looks. `blind` and `senses` are hers.
fn gold_under_a_golem(blind: bool, senses: bool) -> (u32, bool) {
    let mut w = world(14);
    let pile = w.mkgold(30, NEXT);
    w.observe_object(pile);
    if blind {
        w.hero.afflictions.transient.blinded = 10;
    }
    if senses {
        w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    }
    let id = dead(&mut w, M::GOLD_GOLEM);
    w.on_actor_killed(id, id, &mut Vec::new());
    assert!(corpses(&w).is_empty(), "a golem leaves no corpse");
    let here = w.arena.items_at_floor(NEXT);
    assert_eq!(here, [pile], "its gold joins the pile");
    let item = &w.arena.items[pile];
    assert_eq!(item.weight, (item.quantity + 50) / 100);
    (item.quantity, item.obj.dknown)
}

// C: mon.c make_corpse (`if (Blind && !sensemon(mtmp)) clear_dknown(obj)`),
// its PM_GOLD_GOLEM; mkobj.c mkgold, clear_dknown
#[test]
fn a_blind_kill_leaves_an_unseen_corpse() {
    // what mksobj made is unseen whoever looks on: unknow_object cleared it,
    // and the rule changes nothing
    for blinded in [0, 10] {
        let mut w = world(14);
        w.hero.afflictions.transient.blinded = blinded;
        let corpse = kill(&mut w);
        assert!(!w.arena.items[corpse].obj.dknown);
    }
    // the one drop that can be an object the hero knows is a gold golem's:
    // mkgold adds to the gold that lies there
    let (seen, dknown) = gold_under_a_golem(false, false);
    assert!(dknown);
    // 200 - rnl(101)
    assert!((130..=230).contains(&seen), "{seen}");
    assert_eq!(gold_under_a_golem(true, false), (seen, false));
    assert_eq!(
        gold_under_a_golem(true, true),
        (seen, true),
        "she sensed it"
    );
}

// C: mon.c make_corpse, PM_GOLD_GOLEM; rnd.c rnl
#[test]
fn good_luck_gives_more_of_a_gold_golems_gold() {
    let gold = |luck: i32| -> Vec<u32> {
        let golem = |seed: u64| {
            let mut w = world(seed);
            w.player_luck = luck;
            let id = dead(&mut w, M::GOLD_GOLEM);
            w.on_actor_killed(id, id, &mut Vec::new());
            let here = w.arena.items_at_floor(NEXT);
            assert_eq!(here.len(), 1);
            w.arena.items[here[0]].quantity
        };
        (0..40).map(golem).collect()
    };
    let (some, more) = (gold(0), gold(10));
    let range = 100..=200;
    assert!(some.iter().chain(&more).all(|quan| range.contains(quan)));
    let sum = |gold: &[u32]| gold.iter().sum::<u32>();
    assert!(sum(&more) > sum(&some));
}

/// [`world`] after a wand of death at an ant beside her, with the draws of `seed`.
fn zapped(seed: u64) -> SimulationWorld {
    let mut w = world(12);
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
    w.arena.spawn_actor(ant);
    let index = w.invent().iter().position(|i| *i == wand).unwrap();
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    w.step_player_action(ActionAst::ZapSelectedWand {
        item_index: index as u32,
        expected_item: Some(wand),
        dir: Direction::East,
        energy: 6,
    });
    w
}

#[test]
fn a_wands_kill_leaves_the_same_corpse() {
    // no death drop lies beside the corpse
    let alone = |w: &SimulationWorld| w.arena.items_at_floor(NEXT).len() == 1;
    let mut worlds = (0..200).map(zapped);
    let w = worlds.find(|w| corpses(w).len() == 1 && alone(w));
    let w = w.expect("the ant left a corpse");
    let corpse = corpses(&w)[0];
    // 700 is a death drop too big for the ant: made and gone (mon.c xkilled)
    assert_eq!(w.arena.items[corpse].obj.o_id, 701);
    assert!(!w.arena.items[corpse].obj.bknown);
    assert!(!w.doname(corpse).contains("uncursed"));
}

// C: quest.c nemdead; dat/Val-goal.lua places the Orb: her death makes no other
#[test]
fn a_dead_nemesis_makes_no_artifact_of_the_quest() {
    let mut w = world(16);
    w.quest_state.progress = nethacked_core::QuestProgress::Assigned;
    let id = dead(&mut w, M::LORD_SURTUR); // a Valkyrie's
    w.on_actor_killed(w.player_id, id, &mut Vec::new());
    let progress = w.quest_state.progress;
    assert_eq!(progress, nethacked_core::QuestProgress::NemesisDefeated);
    assert!(w.arena.items.values().all(|i| i.artifact_id.is_none()));
}

/// The hero stands on a coaligned altar with a corpse to give and favor
/// enough for a gift.
fn at_the_altar(w: &mut SimulationWorld) {
    let pid = w.player_id;
    w.set_oc_name_known(K::LONG_SWORD, false);
    let hero = &mut w.arena.actors[pid];
    hero.level = 5; // C bestow_artifact: u.ulevel > 2
    let align = hero.alignment;
    w.level.set_tile(HERO, Tile::altar(align));
    (w.alignment_record, w.gods.ublesscnt) = (14, 0);
    let rules = w.ruleset.clone();
    let name = &rules.monster_by_id(M::SOLDIER_ANT).unwrap().name;
    let corpse = rules.create_corpse_record(name, ItemLocation::CarriedBy(pid));
    w.arena.spawn_item(corpse.unwrap());
}

/// The gift of the first seed whose god gives one, and what is said.
fn given(change: impl Fn(&mut SimulationWorld)) -> (SimulationWorld, ItemId, Vec<String>) {
    for seed in 0..100 {
        let mut w = world(seed);
        at_the_altar(&mut w);
        change(&mut w);
        let lines = said(w.step_player_action(ActionAst::Sacrifice(0)));
        if let Some(gift) = find_gift(&w) {
            return (w, gift, lines);
        }
    }
    panic!("no god gives");
}

/// The gift of the altar, if the sacrifice made one.
fn said(events: Vec<GameEvent>) -> Vec<String> {
    let text = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    events.into_iter().filter_map(text).collect()
}

fn find_gift(w: &SimulationWorld) -> Option<ItemId> {
    let ours = |(_, i): &(ItemId, &nethacked_arena::ItemRecord)| i.artifact_id.is_some();
    w.arena.items.iter().find(ours).map(|(id, _)| id)
}

#[test]
fn a_gift_is_known_to_a_hero_who_sees() {
    let (w, gift, lines) = given(|_| {});
    let item = &w.arena.items[gift];
    let otyp = w.obj_idx(gift).and_then(|o| o.kind()).unwrap();
    // C bestow_artifact: at_your_feet, dropy, godvoice
    assert_eq!(item.location, ItemLocation::Floor(w.hero_coord()));
    let comes = lines
        .iter()
        .position(|l| l.ends_with(" appears at your feet!"));
    let comes = comes.unwrap_or_else(|| panic!("{lines:?}"));
    assert!(lines[comes].contains(&item.name), "{lines:?}");
    let voice = &lines[comes + 1];
    assert!(voice.starts_with("The voice of "), "{lines:?}");
    assert!(voice.ends_with(": \"Use my gift wisely!\""), "{lines:?}");
    assert!(item.enchantment >= 0 && item.proofed && item.buc != Buc::Cursed);
    assert_eq!(item.obj.age, 0);
    assert!(item.obj.dknown);
    assert!(w.oc_name_known(otyp));
    assert!(w.doname(gift).contains(&item.name), "{}", w.doname(gift));

    // a blind hero learns nothing of it
    let (w, gift, lines) = given(|w| w.hero.afflictions.transient.blinded = 10);
    let lands = |l: &String| l == "Something lands at your feet!";
    assert!(lines.iter().any(lands), "{lines:?}");
    assert!(!w.arena.items[gift].obj.dknown);
    let otyp = w.obj_idx(gift).and_then(|o| o.kind()).unwrap();
    let mut before = world(0);
    at_the_altar(&mut before);
    assert_eq!(w.oc_name_known(otyp), before.oc_name_known(otyp));
}

#[test]
fn bones_objects_are_unknown_and_renumbered() {
    use nethacked_types::{BonesData, BonesItem, ItemClass};
    let mut w = world(18);
    w.ident = 900;
    let item = |name: &str, class| BonesItem {
        definition: None,
        artifact_id: None,
        name: name.to_owned(),
        class,
        weight: 40,
        buc: Buc::Cursed,
        enchantment: 2,
    };
    w.bones_storage.push(BonesData {
        depth: w.depth as u32,
        hero_name: "Old".into(),
        hero_level: 5,
        max_hp: 30,
        ac: 6,
        death_coord: HERO,
        items: vec![
            item("long sword", ItemClass::Weapon),
            item("dagger", ItemClass::Weapon),
        ],
        killer: "a jackal".into(),
    });
    w.check_and_load_bones();
    let made: Vec<_> = w
        .arena
        .items
        .iter()
        .filter(|(_, i)| matches!(i.location, ItemLocation::Floor(_)))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(made.len(), 2);
    // the ghost takes a number of its own from the same count
    let mut ids: Vec<u32> = made.iter().map(|i| w.arena.items[*i].obj.o_id).collect();
    let ghost = |a: &&nethacked_arena::ActorRecord| a.name.starts_with("ghost of");
    ids.extend(w.arena.actors.values().find(ghost).map(|a| a.mon.m_id));
    ids.sort_unstable();
    assert_eq!((ids.len(), ids[0]), (3, 900));
    assert!(ids.windows(2).all(|p| (1..=2).contains(&(p[1] - p[0]))));
    assert!(w.ident > ids[2]);
    for id in made {
        let obj = &w.arena.items[id].obj;
        assert!(!obj.dknown && !obj.bknown && !obj.rknown && !obj.lknown && !obj.cknown);
        assert!(!obj.known, "a weapon's enchantment is unknown again");
        assert_eq!(obj.invlet, '\0');
    }
}
