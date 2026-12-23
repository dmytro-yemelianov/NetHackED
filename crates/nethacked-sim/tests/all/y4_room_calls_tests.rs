//! Card Y4: the calls into the ports of the shop's, the temple's and the
//! vault's keepers from the rest of the engine, against C's callers (review
//! GR15 and the sweep of X1's calls).

#[path = "support/made.rs"]
mod support_made;
use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE};
use nethacked_sim::mon_types::{DoorTools, MMove};
use nethacked_sim::{ActionAst, GameEvent, RunMode, SimulationWorld};
use nethacked_types::{Coord, Direction, DoorState, Tile};

use crate::m5c_query_tests::{at, item, keeper, lines, priest, scene, spawn};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

/// `scene`, floor under its rooms, the hero alone at `c`, her rooms asked again.
fn rooms(c: Coord) -> SimulationWorld {
    let mut w = scene();
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    for (x, y) in (11..=15)
        .chain(31..=35)
        .flat_map(|x| (3..=6).map(move |y| (x, y)))
    {
        if (x, y) != (33, 4) {
            w.level.set_tile(at(x, y), Tile::Room);
        }
    }
    let hero = &mut w.arena.actors[pid];
    (hero.coord, hero.hp, hero.max_hp) = (c, 500, 500);
    w.move_update(true);
    w.move_update(false);
    w
}

/// The hero in the lawful temple with its priest, pious and of his god.
fn sanctuary() -> SimulationWorld {
    let mut w = rooms(at(34, 5));
    let p = priest(&mut w);
    w.arena.actors[p].speed = 0;
    w.arena.actors[w.player_id].alignment = nethacked_types::Alignment::Lawful;
    w.alignment_record = 20;
    w
}

// GR15-23. C: monmove.c dist_fleeck, `!mtmp->mpeace && in_your_sanctuary(mtmp, 0)`
#[test]
fn a_hostile_one_beside_a_pious_hero_in_her_temple_is_scared() {
    for (record, peaceful, scared) in [(20, false, true), (20, true, false), (-20, false, false)] {
        let mut w = sanctuary();
        w.alignment_record = record;
        let orc = spawn(&mut w, M::HILL_ORC, at(35, 5));
        w.arena.actors[orc].is_peaceful = peaceful;
        let (x, y) = (34, 5);
        (w.arena.actors[orc].mon.mux, w.arena.actors[orc].mon.muy) = (x, y);
        // brave() 1 in 7 of the time takes heart again (monmove.c)
        let r = (0..40).any(|_| w.distfleeck(orc, &mut Vec::new()).scared);
        assert_eq!(r, scared, "{record} {peaceful}");
    }
}

// GR15-23. C: mon.c mfndpos, the ALLOW_SANCT squares; muse.c find_offensive
#[test]
fn a_hostile_one_does_not_enter_her_sanctuary_nor_attack_there() {
    let reaches = |record: i32| {
        let mut w = sanctuary();
        w.alignment_record = record;
        w.level.set_tile(at(29, 5), Tile::Room);
        w.level.set_tile(at(30, 5), Tile::Room);
        let orc = spawn(&mut w, M::HILL_ORC, at(29, 5));
        let flag = w.mon_allowflags(orc);
        w.mfndpos(orc, flag).iter().any(|s| s.at == at(30, 5))
    };
    assert!(!reaches(20) && reaches(-20));
    for (record, attacks) in [(20, false), (-20, true)] {
        let mut w = sanctuary();
        w.alignment_record = record;
        let orc = spawn(&mut w, M::HILL_ORC, at(32, 5));
        (w.arena.actors[orc].mon.mux, w.arena.actors[orc].mon.muy) = (34, 5);
        let wand = item(&mut w, K::WAN_STRIKING, ItemLocation::CarriedBy(orc));
        w.arena.items[wand].enchantment = 5;
        assert_eq!(w.find_offensive(orc), attacks, "{record}");
    }
}

// GR15-24. C: save.c savemonchn, priest.c forget_temple_entry
#[test]
fn a_priest_forgets_his_greetings_when_the_hero_leaves_the_level() {
    let mut w = sanctuary();
    let way = at(34, 5);
    support_made::stairs_at(&mut w, way, false);
    let p = w.level.rooms[1].resident.unwrap();
    let epri = w.arena.actors[p].mon.epri.as_mut().unwrap();
    (epri.intone_time, epri.enter_time) = (100_000, 100_000);
    act(&mut w, ActionAst::Descend);
    assert_eq!(w.depth, 2);
    act(&mut w, ActionAst::Ascend);
    let mut priests = w.arena.actors.values().filter(|a| a.mon.ispriest);
    let epri = priests.next().unwrap().mon.epri.as_ref().unwrap();
    // she comes back into the temple, and he greets her as if for the first time
    assert!(epri.intone_time < 100_000 && epri.enter_time < 100_000);
}

// GR15-13. C: do.c goto_level, check_special_room(TRUE)
#[test]
fn a_hero_who_leaves_the_level_from_the_shop_hears_of_the_theft() {
    for (debit, stole) in [(24, true), (0, false)] {
        let mut w = rooms(at(13, 5));
        let way = at(13, 5);
        support_made::stairs_at(&mut w, way, false);
        let shk = keeper(&mut w, "Asidonhopo");
        w.arena.actors[shk].mon.eshk.as_mut().unwrap().debit = debit;
        let said = act(&mut w, ActionAst::Descend);
        assert_eq!(w.depth, 2);
        let theft = "You stole 24 zorkmids worth of merchandise.".to_string();
        assert_eq!(said.contains(&theft), stole, "{said:?}");
    }
}

/// A level with an angry watchman and a Kop, where a keeper of another level arrives:
/// whether the Kop stays and whether the watchman is still angry.
fn arrival(dismiss: bool, second: bool) -> (bool, bool) {
    let mut w = rooms(at(40, 5));
    let watch = spawn(&mut w, M::WATCHMAN, at(45, 5));
    w.arena.actors[watch].is_peaceful = false;
    spawn(&mut w, M::KEYSTONE_KOP, at(46, 5));
    let shk = keeper(&mut w, "Asidonhopo");
    w.arena.actors[shk].mon.eshk.as_mut().unwrap().dismiss_kops = dismiss;
    w.m_into_limbo(shk, &mut Vec::new());
    let with = second.then(|| {
        let other = keeper(&mut w, "Izchak");
        w.arena.actors[other].is_peaceful = false;
        other
    });
    let mut ev = Vec::new();
    w.losedogs(with.into_iter().collect(), &mut ev);
    assert!(!lines(&ev).iter().any(|l| l.contains("Kop")), "{ev:?}");
    let is = |m: M| {
        let found = w
            .arena
            .actors
            .iter()
            .filter(|(_, a)| a.hp > 0)
            .find(|(_, a)| w.ruleset.monster_for_actor(a).and_then(|d| d.id) == Some(m));
        found.map(|(_, a)| a.is_peaceful)
    };
    (
        is(M::KEYSTONE_KOP).is_some(),
        is(M::WATCHMAN) == Some(false),
    )
}

// GR15-12. C: dog.c losedogs
#[test]
fn only_a_returning_paid_keeper_dismisses_the_kops() {
    assert_eq!(arrival(false, false), (true, true));
    assert_eq!(arrival(true, false), (false, false));
    // an unpacified one comes along
    assert_eq!(arrival(true, true), (true, true));
}

// GR15-25. C: hack.c domove_core, after domove_swap_with_pet
#[test]
fn a_run_stops_in_the_doorway_where_she_swaps_with_her_pet() {
    let mut w = walk::room();
    let door = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    w.level.set_tile(at(21, 10), door);
    let dog = walk::spawn(&mut w, M::LITTLE_DOG, at(21, 10));
    let m = &mut w.arena.actors[dog];
    (m.is_tame, m.tameness, m.is_peaceful, m.speed) = (true, 10, true, 0);
    w.attach_open_tape(vec![nethacked_sim::oracle::Draw {
        func: "rn2".into(),
        args: vec![7],
        result: 3,
        site: String::new(),
    }]);
    w.step_player_action(ActionAst::Run(Direction::East, RunMode::Shift));
    assert_eq!(w.hero_coord(), at(21, 10));
    assert_eq!(w.arena.actors[dog].coord, at(20, 10));
}

// GR15-33. C: priest.c intemple, gn.nomovemsg
#[test]
fn a_hero_frightened_by_the_ghost_regains_her_composure() {
    let mut w = rooms(at(34, 5));
    let room = w.hero_rooms.urooms[0];
    assert_eq!(w.level.rooms[1].rtype, TEMPLE);
    let mut ev: Vec<GameEvent> = Vec::new();
    for _ in 0..200 {
        w.hero_rooms.urooms0 = Default::default();
        w.intemple(i32::from(room), &mut ev);
        if lines(&ev).iter().any(|l| l.contains("unable to move")) {
            break;
        }
    }
    for g in w.fmon() {
        w.arena.destroy_actor(g);
    }
    let mut said = lines(&ev);
    assert!(said.last().unwrap().contains("unable to move"));
    (0..3).for_each(|_| said.extend(act(&mut w, ActionAst::Wait)));
    let back = "You regain your composure.".to_string();
    assert!(said.contains(&back), "{said:?}");
}

// GR15-35. C: hack.c crawl_destination, teleport.c goodpos for &gy.youmonst
#[test]
fn the_hero_crawls_onto_water_only_if_it_bears_her() {
    let mut w = walk::room();
    let (east, wall) = (at(21, 10), at(20, 4));
    assert!(w.crawl_destination(east, &mut Vec::new()));
    assert!(!w.crawl_destination(wall, &mut Vec::new()));
    w.level.set_tile(east, Tile::Pool);
    assert!(!w.crawl_destination(east, &mut Vec::new()));
    walk::grant(&mut w, Prop::Levitation);
    assert!(w.crawl_destination(east, &mut Vec::new()));
}

// The sweep. C: dog.c keep_mon_accessible, levl_follower (is_fshk)
#[test]
fn a_keeper_who_follows_the_hero_leaves_the_level_with_her() {
    let mut w = rooms(at(13, 5));
    let shk = keeper(&mut w, "Asidonhopo");
    assert!(!w.levl_follower(shk));
    w.arena.actors[shk].mon.eshk.as_mut().unwrap().following = true;
    assert!(w.levl_follower(shk));
}

// The sweep. C: monmove.c postmov, `if (*in_rooms(x, y, SHOPBASE)) add_damage(x, y, 0L)`
#[test]
fn a_smashed_door_is_damage_only_in_a_shop() {
    for (door, in_shop) in [(at(10, 4), true), (at(20, 4), false)] {
        let mut w = rooms(at(13, 5));
        assert_eq!(!w.in_rooms(door, SHOPBASE).is_empty(), in_shop);
        let locked = Tile::Door {
            state: DoorState::Locked,
            trapped: false,
        };
        w.level.set_tile(door, locked);
        let giant = spawn(&mut w, M::HILL_GIANT, door);
        // the shop's keeper, whose entrance the door is
        let shk = keeper(&mut w, "Asidonhopo");
        let shd = &mut w.arena.actors[shk].mon.eshk.as_mut().unwrap().shd;
        (shd.x, shd.y) = (door.x as i16, door.y as i16);
        let can = DoorTools {
            tunnel: false,
            unlock: false,
            open: false,
        };
        let from = at(door.x - 1, door.y);
        w.postmov(giant, from, MMove::Moved, 0, can, &mut Vec::new());
        let damaged = w.level.damagelist.iter().any(|d| d.place == door);
        assert_eq!(damaged, in_shop);
    }
}

// The sweep. C: do.c dodrop, `if (*u.ushops) sellobj_state(SELL_DELIBERATE)`
#[test]
fn a_drop_offers_the_object_for_sale_only_in_a_shop() {
    for (c, asked) in [(at(13, 5), true), (at(34, 5), false)] {
        let mut w = rooms(c);
        keeper(&mut w, "Asidonhopo");
        let hero = w.player_id;
        let axe = item(&mut w, K::AXE, ItemLocation::CarriedBy(hero));
        let carried = w.arena.items_carried_by(hero);
        let i = carried.iter().position(|o| *o == axe).unwrap();
        let lines = act(&mut w, ActionAst::Drop(i));
        // sellobj: this keeper does not trade in axes
        let looks = lines.contains(&"Asidonhopo seems uninterested.".to_string());
        assert_eq!(looks, asked, "{lines:?}");
    }
}

// The sweep. C: makemon.c clone_mon, christen_monst(m2, shkname(mon))
#[test]
fn a_cloned_keeper_has_the_keepers_name_and_no_shop() {
    let mut w = rooms(at(34, 5));
    let shk = keeper(&mut w, "Asidonhopo");
    (w.arena.actors[shk].hp, w.arena.actors[shk].max_hp) = (40, 40);
    let clone = w.clone_mon(shk, None, true, &mut Vec::new()).unwrap();
    let m = &w.arena.actors[clone].mon;
    assert!(!m.isshk && m.eshk.is_none());
    assert_eq!(m.mgivenname.as_deref(), Some("Asidonhopo"));
}
