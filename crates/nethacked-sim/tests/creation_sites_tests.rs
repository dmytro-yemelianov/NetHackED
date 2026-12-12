//! M4 X3: the product sites that make an object in play go through `mksobj`
//! (mon.c `make_corpse`, pray.c's gift, bones.c and restore.c), so what the
//! hero knows of a new object is what C leaves her.
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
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

/// Kills a jackal and returns its corpse.
fn kill(w: &mut SimulationWorld) -> ItemId {
    let id = dead(w, M::JACKAL);
    w.on_actor_killed(id, id, &mut Vec::new());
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

#[test]
fn a_blind_kill_leaves_an_unseen_corpse() {
    let mut w = world(14);
    w.hero.afflictions.transient.blinded = 10;
    let corpse = kill(&mut w);
    assert!(!w.arena.items[corpse].obj.dknown);
    // the trait of a seen one is C's `clear_dknown` alone: for a corpse the
    // class and `oc_merge` decide, and the look is not hidden by blindness
    let mut w = world(14);
    let corpse = kill(&mut w);
    let mut again = world(14);
    let twin = {
        let id = dead(&mut again, M::JACKAL);
        again.on_actor_killed(id, id, &mut Vec::new());
        corpses(&again)[0]
    };
    assert_eq!(
        w.arena.items[corpse].obj.dknown,
        again.arena.items[twin].obj.dknown
    );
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
    w.arena.spawn_actor(ant);
    let index = w.invent().iter().position(|i| *i == wand).unwrap();
    w.step_player_action(ActionAst::ZapSelectedWand {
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

#[test]
fn a_dead_nemesis_drops_its_artifact_unknown_and_without_a_draw() {
    let mut w = world(16);
    let id = dead(&mut w, M::JACKAL);
    let nemesis = nethacked_core::get_role_quest_config_or_default(&w.role_name).nemesis_name;
    w.arena.actors[id].name = nemesis.to_owned();
    w.on_actor_killed(w.player_id, id, &mut Vec::new());
    let art = w
        .arena
        .items
        .iter()
        .find(|(_, i)| i.artifact_id.is_some())
        .map(|(id, _)| id)
        .expect("the nemesis dropped its artifact");
    let obj = &w.arena.items[art].obj;
    assert_eq!(obj.o_id, 0);
    assert!(!obj.bknown && !obj.dknown);
}

/// The hero stands on a coaligned altar with a corpse to give and favor
/// enough for a gift.
fn at_the_altar(w: &mut SimulationWorld) {
    let pid = w.player_id;
    w.set_oc_name_known(K::LONG_SWORD, false);
    let align = w.arena.actors[pid].alignment;
    w.level.set_tile(HERO, Tile::Altar { align });
    w.divine_state.favor = 14;
    w.divine_state.gift_count = 0;
    let at = ItemLocation::CarriedBy(pid);
    let corpse = w
        .ruleset
        .create_item_record_by_id(K::CORPSE, at, Buc::Uncursed)
        .unwrap();
    w.arena.spawn_item(corpse);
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
    let mut w = world(17);
    at_the_altar(&mut w);
    let lines = said(w.step_player_action(ActionAst::Sacrifice(0)));
    let gift = find_gift(&w).expect("a god's gift");
    let item = &w.arena.items[gift];
    // C bestow_artifact: at_your_feet, dropy, godvoice
    assert_eq!(item.location, ItemLocation::Floor(w.hero_coord()));
    assert_eq!(
        lines[0],
        "A long sword named Excalibur appears at your feet!"
    );
    assert!(lines[1].starts_with("The voice of "), "{lines:?}");
    assert!(lines[1].ends_with(": \"Use my gift wisely!\""), "{lines:?}");
    assert!(item.enchantment >= 0 && item.proofed && item.buc != Buc::Cursed);
    assert_eq!(item.obj.age, 0);
    assert!(item.obj.dknown);
    assert!(w.oc_name_known(K::LONG_SWORD));
    assert!(w.doname(gift).contains("Excalibur"), "{}", w.doname(gift));

    // a blind hero learns nothing of it
    let mut w = world(17);
    at_the_altar(&mut w);
    w.hero.afflictions.transient.blinded = 10;
    let lines = said(w.step_player_action(ActionAst::Sacrifice(0)));
    assert_eq!(lines[0], "Something lands at your feet!");
    let gift = find_gift(&w).expect("a god's gift");
    assert!(!w.arena.items[gift].obj.dknown);
    assert!(!w.oc_name_known(K::LONG_SWORD));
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
    let mut ids: Vec<u32> = made.iter().map(|i| w.arena.items[*i].obj.o_id).collect();
    ids.sort_unstable();
    assert_eq!(ids[0], 900);
    assert!((901..=902).contains(&ids[1]), "{ids:?}");
    assert!(w.ident > ids[1]);
    for id in made {
        let obj = &w.arena.items[id].obj;
        assert!(!obj.dknown && !obj.bknown && !obj.rknown && !obj.lknown && !obj.cknown);
        assert!(!obj.known, "a weapon's enchantment is unknown again");
        assert_eq!(obj.invlet, '\0');
    }
}
