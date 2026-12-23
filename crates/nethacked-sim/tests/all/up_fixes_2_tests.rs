//! The upstream fixes of v0.11.2 (`upstream/patches/0010` to `0030`) that no trace
//! of C reaches, each against the lines of C with the fix. The others are in the
//! traces they moved, and in the tests of their files.

use nethacked_arena::{ActorId, ActorSpecies, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::room::{rtype::SHOPBASE, Room};
use nethacked_dungeon::{Rect, RoomType};
use nethacked_sim::mdeath::XKILL_GIVEMSG;
use nethacked_sim::mon_types::DogFood;
use nethacked_sim::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::{GameEvent, Killer, SimulationWorld};
use nethacked_types::{Direction, Locale, Tile, TrapType};

use crate::shk_keeper_tests::said;
#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, grant, room, spawn, HERO};

fn lit_room() -> SimulationWorld {
    let mut w = room();
    w.vision_recalc();
    w
}

fn tame(w: &mut SimulationWorld, species: M, x: usize) -> ActorId {
    let mon = spawn(w, species, at(x, HERO.1));
    let m = &mut w.arena.actors[mon];
    (m.is_tame, m.tameness) = (false, 0);
    w.newedog(mon);
    w.initedog(mon, true);
    mon
}

fn has(lines: &[String], part: &str) -> bool {
    lines.iter().any(|l| l.contains(part))
}

// C: trap.c m_harmless_trap (0012)
#[test]
fn a_rolling_boulder_trap_is_harmless_in_sokoban() {
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    assert!(!w.m_harmless_trap(jackal, TrapType::RollingBoulder));
    w.level.flags.sokoban_rules = true;
    assert!(w.m_harmless_trap(jackal, TrapType::RollingBoulder));
}

// C: mthrowu.c u_catch_thrown_obj, Unaware
#[test]
fn a_sleeping_hero_catches_nothing() {
    let caught = |asleep: bool| {
        (0..150).any(|seed| {
            let mut w = lit_room();
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            let pid = w.player_id;
            (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
            if asleep {
                w.hero.afflictions.transient.helpless = 5;
                w.moveloop.usleep = 1;
            }
            let orc = spawn(&mut w, M::HILL_ORC, at(HERO.0 + 3, HERO.1));
            let dart = give(&mut w, orc, K::DART);
            let mut ev = Vec::new();
            w.m_throw(orc, at(HERO.0 + 3, HERO.1), -1, 0, 8, dart, &mut ev);
            has(&said(&ev), "You catch")
        })
    };
    assert!(caught(false) && !caught(true));
}

// C: dog.c dogfood, a corpse that will rise as a zombie
#[test]
fn a_pet_leaves_a_corpse_that_will_be_a_zombie() {
    let mut w = room();
    let dog = tame(&mut w, M::LITTLE_DOG, 22);
    let human = (w.ruleset).create_corpse_record("human", ItemLocation::Floor(at(23, 10)));
    let body = w.arena.spawn_item(human.unwrap());
    assert_ne!(w.dogfood(dog, body), DogFood::Poison);
    let target = ObjectTimerTarget::Active(body);
    let started = w.start_object_timer(target, ObjectTimerKind::ZombifyMon, 90);
    assert!(started.is_ok());
    assert_eq!(w.dogfood(dog, body), DogFood::Poison);
}

// C: mon.c m_consume_obj, a pyrolisk's egg
#[test]
fn a_pyrolisks_egg_explodes_in_the_eater() {
    for (species, boom) in [(M::PYROLISK, true), (M::CROCODILE, false)] {
        let mut w = lit_room();
        let dog = tame(&mut w, M::LITTLE_DOG, 10);
        (w.arena.actors[dog].hp, w.arena.actors[dog].max_hp) = (200, 200);
        let here = w.arena.actors[dog].coord;
        let egg = drop_at(&mut w, here, K::EGG);
        w.arena.items[egg].corpse_species = Some(nethacked_arena::CorpseSpecies::Vanilla(
            species.c_name().into(),
        ));
        w.dog_eat(dog, egg, here, false, false, &mut Vec::new());
        assert_eq!(w.arena.actors[dog].hp < 200, boom, "{species:?}");
        assert!(!w.arena.items.contains_key(egg));
    }
}

// C: shk.c u_entered_shop, remove_ushop: only the untended shop is forgotten
#[test]
fn an_untended_shop_leaves_the_other_on_the_list() {
    use crate::m5c_query_tests::{keeper, scene};
    let mut w = scene();
    // a second shop, with no keeper, behind the east wall of the first
    let second = Room {
        rtype: SHOPBASE,
        ..Room::new(Rect::new(16, 2, 6, 5), RoomType::Normal)
    };
    let mut rooms = w.level.rooms.clone();
    rooms[1] = second;
    w.level.sq.clear();
    w.level.set_rooms(rooms);
    keeper(&mut w, "Asidonhopo");
    for x in 13..=17 {
        w.level.set_tile(at(x, 5), Tile::Room);
    }
    walk::put_hero(&mut w, at(15, 5));
    w.move_update(true);
    w.move_update(false);
    let first = w.in_rooms(at(15, 5), SHOPBASE)[0];
    let shops = w.in_rooms(at(16, 5), SHOPBASE);
    assert_eq!(shops.len(), 2, "the wall is in both: {shops:?}");
    assert_eq!(w.hero_rooms.ushops[..2], [first, 0]);
    let ev = w.step_player_action(ActionAst::Move(Direction::East));
    assert_eq!(w.hero_coord(), at(16, 5), "{ev:?}");
    assert_eq!(w.hero_rooms.ushops, [first, 0, 0, 0, 0]);
}

// C: hack.c domove_core: a run or a count ends where the pet stays in the way
#[test]
fn a_count_ends_at_a_pet_that_does_not_give_way() {
    let mut w = room();
    w.level.set_tile(at(21, 10), Tile::Stone);
    w.level.set_tile(at(20, 11), Tile::Stone);
    let horse = spawn(&mut w, M::HORSE, at(21, 11));
    let m = &mut w.arena.actors[horse];
    (m.is_tame, m.tameness, m.is_peaceful, m.speed) = (true, 10, true, 0);
    w.attach_open_tape(vec![oracle::Draw {
        func: "rn2".into(),
        args: vec![7],
        result: 3,
        site: String::new(),
    }]);
    w.moveloop.multi = 6; // "6n"
    let ev = w.step_player_action(ActionAst::Move(Direction::SouthEast));
    let lines = said(&ev);
    let stops = lines.iter().filter(|l| l.contains("won't fit through"));
    assert_eq!((stops.count(), w.moveloop.multi), (1, 0), "{lines:?}");
}

// C: trap.c untrap_box, disarm_box: the box is known to be free of traps
#[test]
fn the_trace_of_a_box_known_to_be_safe_replays_whole() {
    let r = replay_turns(&oracle::load("unt-box-known"));
    assert!(r.difference.is_none() && r.stopped.is_none(), "{r:?}");
    assert_eq!(r.agreed, r.played);
}

// C: trap.c disarm_box, "That large box was not trapped.": she knows it now
#[test]
fn a_box_found_free_of_traps_is_not_asked_of_again() {
    let mut w = lit_room();
    let here = at(HERO.0, HERO.1);
    let b = drop_at(&mut w, here, K::LARGE_BOX);
    w.arena.items[b].trap_known = true;
    let ev = w.step_player_action(ActionAst::Untrap(here));
    assert!(w.pending_question().is_none());
    assert_eq!(said(&ev)[0], "You know of no traps there.");
}

/// The hero's killer when a chest named `name` explodes under her.
fn chest_killer(name: Option<&str>) -> Killer {
    for seed in 0..4000 {
        let mut w = lit_room();
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        let here = at(HERO.0, HERO.1);
        let b = drop_at(&mut w, here, K::CHEST);
        let item = &mut w.arena.items[b];
        (item.trapped, item.trap_known, item.obj.dknown) = (true, true, true);
        item.obj.oname = name.map(Into::into);
        (w.arena.actors[w.player_id].hp, w.hero.base_hp) = (1, 1);
        w.hero.afflictions.transient.confused = 1000; // she sets it off
        w.step_player_action(ActionAst::Untrap(here));
        for _ in 0..2 {
            if w.pending_question().is_some() {
                w.step_player_action(ActionAst::Answer(Reply::Yes));
            }
        }
        if let Some(end) = w.ending.game.as_ref() {
            if end.killer.name.contains("exploding") {
                return end.killer.clone();
            }
        }
    }
    panic!("no chest exploded");
}

// C: trap.c chest_trap: killer_xname, which leaves out the player's name
#[test]
fn a_named_chest_kills_as_an_exploding_chest() {
    for name in [None, Some("a joke")] {
        assert_eq!(chest_killer(name), Killer::by("an exploding chest"));
    }
}

/// A chameleon explodes as a flaming sphere next to the hero.
fn morphed_sphere(w: &mut SimulationWorld, events: &mut Vec<GameEvent>) {
    let sphere = spawn(w, M::FLAMING_SPHERE, at(HERO.0 + 1, HERO.1));
    let cham = ActorSpecies::Vanilla(M::CHAMELEON.c_name().into());
    w.arena.actors[sphere].mon.cham = Some(cham);
    let def = w.ruleset.monster_for_actor(&w.arena.actors[sphere]);
    let blast = def.unwrap().attacks[0];
    w.mon_explodes(sphere, &blast, events);
}

// C: explode.c mon_explodes, explode: the shape in the lines, both in the killer
#[test]
fn a_chameleon_explodes_in_the_shape_it_had() {
    let mut w = lit_room();
    let newt = spawn(&mut w, M::NEWT, at(HERO.0 + 2, HERO.1));
    w.arena.actors[newt].hp = 1;
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.hero.base_hp) = (1, 1);
    let mut ev = Vec::new();
    morphed_sphere(&mut w, &mut ev);
    let lines = said(&ev);
    for line in [
        "The newt is caught in the flaming sphere's explosion!",
        "You are caught in the flaming sphere's explosion!",
    ] {
        assert!(has(&lines, line), "{lines:?}");
    }
    let killer = &w.ending.game.as_ref().expect("she died").killer;
    let want = "explosion of a chameleon morphed into a flaming sphere";
    assert_eq!(*killer, Killer::an(want));
}

// C: explode.c explode: an unseen blast is "an explosion"
#[test]
fn a_blind_hero_dies_of_an_explosion() {
    let mut w = lit_room();
    grant(&mut w, Prop::Blinded);
    w.vision_recalc();
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.hero.base_hp) = (1, 1);
    let spore = spawn(&mut w, M::GAS_SPORE, at(HERO.0 + 1, HERO.1));
    w.xkilled(spore, XKILL_GIVEMSG, &mut Vec::new());
    let killer = &w.ending.game.as_ref().expect("she died").killer;
    assert_eq!(*killer, Killer::an("explosion"));
}

/// What the hero hears as she wields the shop's sword.
fn wields_the_shops(deaf: bool, locale: Locale) -> Vec<String> {
    use crate::shk_keeper_tests::{empty_spot, world_where};
    let mut w = world_where("shop-pay-leave", |w| {
        w.hero_coord() == nethacked_types::Coord::new_unchecked(21, 5)
    });
    w.set_locale(locale);
    if deaf {
        grant(&mut w, Prop::Deaf);
    }
    let shk = crate::shk_keeper_tests::keeper(&w);
    let spot = empty_spot(&w);
    walk::put_hero(&mut w, spot);
    let pid = w.player_id;
    let sword = give(&mut w, pid, K::LONG_SWORD);
    w.arena.items[sword].obj.o_id = w.next_ident();
    bill::on_bill(&mut w, shk, sword, 10);
    let pack = w.invent();
    let item = pack.iter().position(|&i| i == sword).unwrap();
    said(&w.step_player_action(ActionAst::Wield(item)))
}

// C: wield.c ready_weapon: a deaf hero sees what the keeper thinks
#[test]
fn a_deaf_hero_sees_the_keepers_look() {
    let look = "looks apprehensive about your wielding her long sword.";
    let heard = wields_the_shops(false, Locale::En);
    assert!(
        has(&heard, "be careful with my") && !has(&heard, look),
        "{heard:?}"
    );
    let deaf = wields_the_shops(true, Locale::En);
    assert!(has(&deaf, look) && !has(&deaf, "careful"), "{deaf:?}");
    assert!(has(&wields_the_shops(true, Locale::Uk), "занепокоєно"));
}

// C: do_name.c noit_or_your_mon_nam; mthrowu.c, zap.c miss
#[test]
fn a_missile_misses_your_pet() {
    let mut w = lit_room();
    let orc = spawn(&mut w, M::HILL_ORC, at(HERO.0 + 5, HERO.1));
    let dog = tame(&mut w, M::LITTLE_DOG, HERO.0 + 3);
    w.arena.actors[dog].ac = -40;
    let dart = give(&mut w, orc, K::DART);
    let mut ev = Vec::new();
    w.m_throw(orc, at(HERO.0 + 5, HERO.1), -1, 0, 3, dart, &mut ev);
    assert!(
        has(&said(&ev), "misses your little dog."),
        "{:?}",
        said(&ev)
    );
}

// C: restore.c restmon moves the time it gets hungry at on by the turns away, and getlev
// takes them off again: she comes back that many turns nearer to it
#[test]
fn a_pet_left_behind_comes_back_nearer_its_hunger() {
    let mut w = one_hero::new(39);
    let stairs = |w: &SimulationWorld, up: bool| {
        let mut all = (1..80).flat_map(|x| (1..20).map(move |y| at(x, y)));
        all.find(|&c| matches!(w.level.get_tile(c), Tile::Stairs { up: u } if *u == up))
            .expect("stairs")
    };
    let down = stairs(&w, false);
    let pet = tame(&mut w, M::LITTLE_DOG, 1);
    let far = stairs(&w, true);
    w.arena.actors[pet].coord = far;
    w.arena.actors[pet].mon.msleeping = true;
    walk::put_hero(&mut w, down);
    let m_id = w.arena.actors[pet].mon.m_id;
    let hunger = |w: &SimulationWorld| {
        let mut all = w.arena.actors.iter().map(|(_, a)| a);
        let m = all.find(|a| a.mon.m_id == m_id && a.mon.edog.is_some());
        m.map(|a| a.mon.edog.as_ref().unwrap().hungrytime)
    };
    let before = hunger(&w).expect("the pet");
    w.step_player_action(ActionAst::Descend);
    assert_eq!(hunger(&w), None, "it stayed");
    let left = w.scheduler.turn as i64;
    for _ in 0..20 {
        w.step_player_action(ActionAst::Wait);
    }
    let up = stairs(&w, true);
    walk::put_hero(&mut w, up);
    let away = w.scheduler.turn as i64 - left;
    w.step_player_action(ActionAst::Ascend);
    let after = hunger(&w).expect("it is there");
    assert!(away >= 20, "{away}");
    assert_eq!(after, before);
}

// C: vault.c gd_move: "Well, begone." only within ten squares of the guard
#[test]
fn a_guard_far_from_the_hero_says_nothing_as_he_goes() {
    for (x, y, near) in [(9, 0, true), (11, 0, false)] {
        let (l, _) = crate::temple_tests::before_cmd("vault-stay", 31, 1);
        let mut w = l.world;
        let mut all = w.arena.actors.iter();
        let (grd, at_door) = all
            .find_map(|(id, a)| a.mon.isgd.then_some((id, a.coord)))
            .expect("the guard");
        for id in w.arena.items_carried_by(w.player_id) {
            w.arena.items.remove(id);
        }
        w.player_gold = 0;
        let to = at(at_door.x + x, at_door.y + y);
        w.level.set_tile(to, Tile::Room);
        walk::put_hero(&mut w, to);
        w.move_update(false);
        let mut ev = Vec::new();
        w.gd_move(grd, &mut ev);
        assert_eq!(has(&said(&ev), "Well, begone."), near, "{:?}", said(&ev));
        assert!(!w.arena.actors[grd].mon.isgd, "he goes either way");
    }
}

// C: hack.c notice_mon: whose the monster is
#[test]
fn a_noticed_monster_is_yours_or_peaceful() {
    use nethacked_i18n::monnam::noticed_nam;
    let mut w = lit_room();
    let dog = tame(&mut w, M::LITTLE_DOG, 22);
    let gnome = spawn(&mut w, M::GNOME, at(23, 10));
    let name = |w: &SimulationWorld, id: ActorId, peaceful, locale| {
        noticed_nam(&w.monster_view(id), peaceful, locale)
    };
    assert_eq!(name(&w, dog, true, Locale::En), "your little dog");
    assert_eq!(name(&w, gnome, true, Locale::En), "a peaceful gnome");
    assert_eq!(name(&w, gnome, false, Locale::En), "a gnome");
    let uk = name(&w, gnome, true, Locale::Uk);
    assert!(!uk.contains(|c: char| c.is_ascii_alphabetic()), "{uk}");
}
