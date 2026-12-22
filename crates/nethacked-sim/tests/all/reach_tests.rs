//! M5a W1: where a monster may go, against C's traces and C's lines that no
//! trace reaches.

use nethacked_arena::{ActorId, ActorSpecies, CorpseSpecies};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_sim::monmove::aggress::zombie_form;
use nethacked_sim::monmove::carry::max_mon_load;
use nethacked_sim::monmove::flags::*;
use nethacked_sim::monmove::gait::gait;
use nethacked_sim::monmove::traps::{ttyp, ALL_TRAPS, NO_TRAP};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{BranchId, Buc, Coord, DoorState, Locale, MResist, Tile, TrapType};

#[path = "support/replay_traces.rs"]
mod replay;
#[path = "support/walk.rs"]
mod walk;

use replay::{replay_all, terrain};
use walk::{at, drop_at, give, grant, put_hero, room, set_trap, spawn};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

// C: hack.c:923 may_dig: rock nobody digs is stone or a wall marked
// W_NONDIGGABLE (rm.h:301); the wall of a room on its own can be dug
#[test]
fn only_rock_marked_undiggable_is_excused() {
    let t = nethacked_sim::oracle::load("pet-crowd");
    let rock = replay::rock(&t);
    assert!(rock.contains(&(4, 5)), "stone at the edge, flags 8");
    assert!(!rock.contains(&(5, 5)), "the wall of a room, flags 1");
}

#[test]
fn every_mfndpos_of_the_traces() {
    let r = replay_all("mfndpos", |_, t, d| terrain(t, d));
    assert!(r.calls > 0);
}

#[test]
fn every_onscary_of_the_traces() {
    let r = replay_all("onscary", |_, _, _| None);
    assert!(r.calls > 0);
    assert_eq!(r.agreed, r.calls);
}

/// The squares `mon` may step to with its own flags.
fn reach(w: &mut SimulationWorld, mon: ActorId) -> Vec<(usize, usize)> {
    let flag = w.mon_allowflags(mon);
    let squares = w.mfndpos(mon, flag);
    squares.iter().map(|s| (s.at.x, s.at.y)).collect()
}

/// The `info` bits of the square `c`, when `mon` may step there.
fn info_of(w: &mut SimulationWorld, mon: ActorId, flag: u32, c: Coord) -> Option<u32> {
    let squares = w.mfndpos(mon, flag);
    squares.iter().find(|s| s.at == c).map(|s| s.info)
}

fn door(state: DoorState) -> Tile {
    Tile::Door {
        state,
        trapped: false,
    }
}

fn def(w: &SimulationWorld, species: M) -> MonsterDef {
    w.ruleset.monster_by_id(species).expect("a species").clone()
}

// mon.c mfndpos

#[test]
fn no_diagonal_through_a_doorway() {
    // mon.c:2250-2257: neither into nor out of a door that is there
    let mut w = room();
    let doorway = at(10, 4);
    w.level.set_tile(doorway, door(DoorState::Open));
    let dog = spawn(&mut w, M::JACKAL, at(9, 5));
    assert!(!reach(&mut w, dog).contains(&(10, 4)));
    w.arena.actors[dog].coord = at(10, 5);
    assert!(reach(&mut w, dog).contains(&(10, 4)));
    w.arena.actors[dog].coord = doorway;
    assert_eq!(reach(&mut w, dog), [(10, 5)]);
    // a doorway without its door lets it through
    w.level.set_tile(doorway, door(DoorState::Broken));
    assert_eq!(reach(&mut w, dog), [(9, 5), (10, 5), (11, 5)]);
}

#[test]
fn a_giant_may_enter_a_closed_door() {
    let mut w = room();
    let doorway = at(10, 4);
    let giant = spawn(&mut w, M::HILL_GIANT, at(10, 5));
    let jackal = spawn(&mut w, M::JACKAL, at(10, 5));
    let human = spawn(&mut w, M::SOLDIER, at(10, 5));
    for (state, opens) in [(DoorState::Closed, true), (DoorState::Locked, false)] {
        w.level.set_tile(doorway, door(state));
        assert!(reach(&mut w, giant).contains(&(10, 4)), "{state:?}");
        assert!(!reach(&mut w, jackal).contains(&(10, 4)), "{state:?}");
        assert_eq!(reach(&mut w, human).contains(&(10, 4)), opens, "{state:?}");
    }
    // monmove.c:101: a credit card unlocks
    give(&mut w, human, K::CREDIT_CARD);
    assert!(reach(&mut w, human).contains(&(10, 4)));
    assert!(w.monhaskey(human, true) && !w.monhaskey(human, false));
}

#[test]
fn a_fog_cloud_may_too() {
    let mut w = room();
    w.level.set_tile(at(10, 4), door(DoorState::Locked));
    let cloud = spawn(&mut w, M::FOG_CLOUD, at(10, 5));
    assert!(reach(&mut w, cloud).contains(&(10, 4)));
}

#[test]
fn a_grid_bug_has_four_squares() {
    let mut w = room();
    let bug = spawn(&mut w, M::GRID_BUG, at(10, 10));
    assert_eq!(reach(&mut w, bug), [(9, 10), (10, 9), (10, 11), (11, 10)]);
    assert!(w.monnear(bug, at(11, 10)) && !w.monnear(bug, at(11, 11)));
}

#[test]
fn a_jackal_does_not_enter_water() {
    let mut w = room();
    w.level.set_tile(at(11, 10), Tile::Pool);
    w.level.set_tile(at(9, 10), Tile::Lava);
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    let squares = reach(&mut w, jackal);
    assert_eq!(squares.len(), 6);
    assert!(!squares.contains(&(11, 10)) && !squares.contains(&(9, 10)));
    // mon.c:2170: a floating eye could pass the lava, but would dry out
    let eye = spawn(&mut w, M::FLOATING_EYE, at(10, 10));
    let squares = reach(&mut w, eye);
    assert!(squares.contains(&(11, 10)) && !squares.contains(&(9, 10)));
    let bat = spawn(&mut w, M::BAT, at(10, 10));
    assert!(reach(&mut w, bat).contains(&(9, 10)));
}

#[test]
fn an_eel_crawls_over_land_only_without_water() {
    // mon.c:2377
    let mut w = room();
    let eel = spawn(&mut w, M::GIANT_EEL, at(10, 10));
    assert_eq!(reach(&mut w, eel).len(), 8);
    w.level.set_tile(at(11, 10), Tile::Moat);
    assert_eq!(reach(&mut w, eel), [(11, 10)]);
}

#[test]
fn it_avoids_a_trap_type_it_knows() {
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    set_trap(&mut w, at(11, 10), TrapType::Pit);
    let flag = w.mon_allowflags(jackal);
    assert_eq!(
        info_of(&mut w, jackal, flag, at(11, 10)),
        Some(ALLOW_TRAPS | NOTONL)
    );
    w.mon_learns_traps(jackal, TrapType::Dart);
    assert!(info_of(&mut w, jackal, flag, at(11, 10)).is_some());
    w.mon_learns_traps(jackal, TrapType::Pit);
    assert_eq!(info_of(&mut w, jackal, flag, at(11, 10)), None);
    // a pet gets the square all the same, marked
    let info = info_of(&mut w, jackal, flag | ALLOW_TRAPS, at(11, 10));
    assert_eq!(info, Some(ALLOW_TRAPS | NOTONL));
    // one that flies over it needs neither
    let bat = spawn(&mut w, M::BAT, at(10, 10));
    w.mon_learns_ttyp(bat, ALL_TRAPS);
    let flag = w.mon_allowflags(bat);
    assert_eq!(info_of(&mut w, bat, flag, at(11, 10)), Some(NOTONL));
}

#[test]
fn a_monster_next_to_the_hero_finds_her() {
    // mon.c:2292
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, at(19, 10));
    let m = &mut w.arena.actors[jackal].mon;
    (m.mux, m.muy) = (5, 5);
    let flag = w.mon_allowflags(jackal);
    let info = info_of(&mut w, jackal, flag, at(20, 10)).expect("the hero's square");
    assert_ne!(info & ALLOW_U, 0);
    let m = &w.arena.actors[jackal].mon;
    assert_eq!((m.mux, m.muy), (20, 10));
    // a peaceful one does not step there
    w.arena.actors[jackal].is_peaceful = true;
    assert!(!reach(&mut w, jackal).contains(&(20, 10)));
}

#[test]
fn the_scroll_under_the_hero_guards_her_image() {
    // mon.c:2281: Displacement also displaces the scare monster
    let mut w = room();
    drop_at(&mut w, at(20, 10), K::SCR_SCARE_MONSTER);
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    let m = &mut w.arena.actors[jackal].mon;
    (m.mux, m.muy) = (11, 10);
    assert!(reach(&mut w, jackal).contains(&(11, 10)));
    grant(&mut w, Prop::Displaced);
    assert!(w.displaced());
    assert!(!reach(&mut w, jackal).contains(&(11, 10)));
    // one that does not see her takes no notice of the image's scroll
    w.arena.actors[jackal].mon.mcansee = false;
    assert!(reach(&mut w, jackal).contains(&(11, 10)));
}

#[test]
fn a_cursed_pick_in_the_hand_digs_and_a_cursed_axe_does_not() {
    // mon.c:2184: welded, and it wants no weapon
    let mut w = room();
    let dwarf = spawn(&mut w, M::DWARF, at(10, 5));
    let rock_above = |w: &mut SimulationWorld| {
        let squares = w.mfndpos(dwarf, ALLOW_DIG | ALLOW_U | OPENDOOR);
        squares.iter().any(|s| (s.at.x, s.at.y) == (10, 4))
    };
    assert!(!rock_above(&mut w));
    let axe = give(&mut w, dwarf, K::AXE);
    let pick = give(&mut w, dwarf, K::PICK_AXE);
    assert!(rock_above(&mut w));
    w.arena.items[axe].buc = Buc::Cursed;
    w.arena.actors[dwarf].mon.mw = Some(axe);
    assert!(!rock_above(&mut w));
    // the axe still opens a locked door (thrudoor)
    w.level.set_tile(at(10, 4), door(DoorState::Locked));
    assert!(rock_above(&mut w));
    w.level.set_tile(at(10, 4), Tile::Stone);
    w.arena.items[pick].buc = Buc::Cursed;
    w.arena.actors[dwarf].mon.mw = Some(pick);
    assert!(rock_above(&mut w));
}

#[test]
fn a_confused_one_attacks_whoever_is_there_but_not_the_tame() {
    // mon.c:2204 (ALLOW_ALL) and 2308
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, at(10, 10));
    let dog = spawn(&mut w, M::JACKAL, at(11, 10));
    w.arena.actors[dog].tameness = 10;
    assert_eq!(info_of(&mut w, orc, ALLOW_U, at(11, 10)), None);
    assert_eq!(info_of(&mut w, orc, ALLOW_U | ALLOW_M, at(11, 10)), None);
    w.arena.actors[orc].mon.mconf = true;
    let info = info_of(&mut w, orc, ALLOW_U, at(11, 10)).expect("a fight");
    assert_eq!(info & (ALLOW_M | ALLOW_TM), ALLOW_M | ALLOW_TM);
}

#[test]
fn a_vampire_keeps_away_from_garlic() {
    // mon.c:2330
    let mut w = room();
    drop_at(&mut w, at(11, 10), K::CLOVE_OF_GARLIC);
    let vampire = spawn(&mut w, M::VAMPIRE, at(10, 10));
    assert!(!reach(&mut w, vampire).contains(&(11, 10)));
    let jackal = spawn(&mut w, M::JACKAL, at(12, 10));
    let flag = w.mon_allowflags(jackal);
    let info = info_of(&mut w, jackal, flag, at(11, 10)).expect("no vampire");
    assert_ne!(info & NOGARLIC, 0);
}

#[test]
fn the_first_one_it_does_not_attack_ends_displacing() {
    // mon.c:2311: ALLOW_MDISP leaves the running flag; mm_displacement gives
    // it back for each defender
    let mut w = room();
    let king = spawn(&mut w, M::DEATH, at(10, 10));
    let bug = spawn(&mut w, M::GRID_BUG, at(11, 11));
    let orc = spawn(&mut w, M::HILL_ORC, at(11, 10));
    let squares = reach(&mut w, king);
    assert!(squares.contains(&(11, 10)), "a Rider moves an orc");
    assert!(!squares.contains(&(11, 11)), "no grid bug on a diagonal");
    w.arena.actors[orc].mon.mtrapped = true;
    assert_eq!(w.mm_displacement(king, orc), 0);
    w.arena.actors[bug].coord = at(10, 11);
    assert_eq!(w.mm_displacement(king, bug), ALLOW_MDISP);
}

// mon.c mon_allowflags, mondata.c resist_conflict

#[test]
fn conflict_makes_a_pet_attack_the_hero() {
    // mon.c:2087, mondata.c:1608-1613
    let mut w = room();
    let dog = spawn(&mut w, M::JACKAL, at(10, 10));
    w.arena.actors[dog].tameness = 10;
    assert_eq!(w.mon_allowflags(dog) & ALLOW_U, 0);
    grant(&mut w, Prop::Conflict);
    let pid = w.player_id;
    w.arena.actors[pid].level = 30;
    // always a small chance at 19
    let resisted = (0..400).filter(|_| w.resist_conflict(dog)).count();
    assert!((5..40).contains(&resisted), "{resisted} of 400");
    let fights = (0..400).filter(|_| w.mon_allowflags(dog) & ALLOW_U != 0);
    assert!((360..396).contains(&fights.count()));
    w.arena.actors[dog].level = 60;
    assert!(w.resist_conflict(dog));
}

#[test]
fn what_each_one_may_do() {
    let mut w = room();
    let flags = |w: &mut SimulationWorld, species: M| {
        let m = spawn(w, species, at(10, 10));
        w.mon_allowflags(m)
    };
    assert_eq!(flags(&mut w, M::JACKAL), ALLOW_U);
    assert_eq!(
        flags(&mut w, M::XORN),
        ALLOW_U | ALLOW_ROCK | ALLOW_WALL | OPENDOOR | ALLOW_BARS
    );
    assert_eq!(flags(&mut w, M::MINOTAUR) & ALLOW_SSM, ALLOW_SSM);
    assert_eq!(flags(&mut w, M::WHITE_UNICORN) & NOTONL, NOTONL);
    assert_eq!(flags(&mut w, M::GHOST) & NOGARLIC, 0);
    assert_eq!(flags(&mut w, M::HUMAN_ZOMBIE) & NOGARLIC, NOGARLIC);
    assert_eq!(
        flags(&mut w, M::DEATH) & (ALLOW_ROCK | UNLOCKDOOR),
        ALLOW_ROCK | UNLOCKDOOR
    );
    w.level.no_teleport = true;
    assert_eq!(flags(&mut w, M::WHITE_UNICORN) & NOTONL, 0);
    // mon.c:2089, 2091: a shopkeeper and a priest
    let keeper = spawn(&mut w, M::SHOPKEEPER, at(10, 10));
    w.arena.actors[keeper].mon.isshk = true;
    let flag = w.mon_allowflags(keeper);
    assert_eq!(flag & (ALLOW_SSM | ALLOW_ROCK), ALLOW_SSM | ALLOW_ROCK);
    w.arena.actors[keeper].mspec_used = 3;
    assert_eq!(w.mon_allowflags(keeper) & ALLOW_ROCK, 0);
    w.arena.actors[keeper].mon.isshk = false;
    w.arena.actors[keeper].mon.ispriest = true;
    assert_eq!(w.mon_allowflags(keeper) & ALLOW_SANCT, ALLOW_SANCT);
}

#[test]
fn a_digger_near_the_hero_wants_a_weapon() {
    let mut w = room();
    let near = spawn(&mut w, M::DWARF, at(18, 10));
    let far = spawn(&mut w, M::DWARF, at(17, 10));
    assert_eq!(w.mon_allowflags(near) & ALLOW_DIG, 0);
    assert_eq!(w.mon_allowflags(far) & ALLOW_DIG, ALLOW_DIG);
    w.current_branch = BranchId::RogueLevel;
    assert_eq!(w.mon_allowflags(far) & ALLOW_DIG, 0);
}

#[test]
fn who_minds_poison_gas() {
    // mon.c:352, 354
    let mut w = room();
    let gas = |w: &mut SimulationWorld, species: M, c: Coord| {
        let m = spawn(w, species, c);
        w.m_poisongas_ok(m)
    };
    w.level.set_tile(at(11, 10), Tile::Moat);
    assert_eq!(gas(&mut w, M::GIANT_EEL, at(11, 10)), PoisonGas::Ok);
    assert_eq!(gas(&mut w, M::GIANT_EEL, at(10, 10)), PoisonGas::Bad);
    assert_eq!(gas(&mut w, M::GREEN_DRAGON, at(10, 10)), PoisonGas::Ok);
    assert_eq!(gas(&mut w, M::HEZROU, at(10, 10)), PoisonGas::Ok);
    assert_eq!(gas(&mut w, M::SOLDIER_ANT, at(10, 10)), PoisonGas::Minor);
    assert_eq!(gas(&mut w, M::JACKAL, at(10, 10)), PoisonGas::Bad);
}

// mon.c mm_aggression, zombie_maker, zombie_form

#[test]
fn zombies_attack_what_can_become_one() {
    // mon.c:367-403, 2414, 2442
    let mut w = room();
    for (from, to) in [
        (M::KOBOLD_ZOMBIE, None),
        (M::KOBOLD, Some(M::KOBOLD_ZOMBIE)),
        (M::HILL_ORC, Some(M::ORC_ZOMBIE)),
        (M::ETTIN, Some(M::ETTIN_ZOMBIE)),
        (M::HILL_GIANT, Some(M::GIANT_ZOMBIE)),
        (M::WOODLAND_ELF, Some(M::ELF_ZOMBIE)),
        (M::KEYSTONE_KOP, Some(M::HUMAN_ZOMBIE)),
        (M::SOLDIER, Some(M::HUMAN_ZOMBIE)),
        (M::DWARF, Some(M::DWARF_ZOMBIE)),
        (M::HOBBIT, None),
        (M::GNOME, Some(M::GNOME_ZOMBIE)),
        (M::JACKAL, None),
    ] {
        assert_eq!(zombie_form(&def(&w, from)), to, "{from:?}");
    }
    let zombie = spawn(&mut w, M::HUMAN_ZOMBIE, at(10, 10));
    let gnome = spawn(&mut w, M::GNOME, at(11, 10));
    let fight = ALLOW_M | ALLOW_TM;
    assert_eq!(w.mm_aggression(zombie, gnome), fight);
    assert_eq!(w.mm_aggression(gnome, zombie), fight, "both ways");
    for m in [zombie, gnome] {
        w.arena.actors[m].mon.mgenmklev = true;
    }
    assert_eq!(
        w.mm_aggression(zombie, gnome),
        0,
        "both came with the level"
    );
    w.arena.actors[gnome].mon.mgenmklev = false;
    w.arena.actors[zombie].is_cancelled = true;
    assert!(!w.zombie_maker(zombie));
    assert_eq!(w.mm_aggression(zombie, gnome), 0);
    let lich = spawn(&mut w, M::LICH, at(12, 10));
    let ghoul = spawn(&mut w, M::GHOUL, at(12, 11));
    assert!(w.zombie_maker(lich) && !w.zombie_maker(ghoul));
    let wizard = spawn(&mut w, M::WIZARD_OF_YENDOR, at(13, 10));
    assert_eq!(w.mm_aggression(lich, wizard), 0, "a unique one");
    let worm = spawn(&mut w, M::PURPLE_WORM, at(14, 10));
    let shrieker = spawn(&mut w, M::SHRIEKER, at(15, 10));
    assert_eq!(w.mm_aggression(worm, shrieker), fight);
    assert_eq!(w.mm_aggression(shrieker, worm), 0);
    for m in [worm, shrieker] {
        w.arena.actors[m].tameness = 5;
    }
    assert_eq!(w.mm_aggression(worm, shrieker), 0, "pets do not fight");
}

// mon.c can_carry, can_touch_safely, max_mon_load

#[test]
fn how_much_each_one_carries() {
    // mon.c:1940, 1951
    let w = room();
    let load = |species: M| max_mon_load(&def(&w, species));
    assert_eq!(load(M::SOLDIER), 1000, "strong, as heavy as a human");
    assert_eq!(load(M::JACKAL), 1000 * 300 / 1450 / 2);
    assert_eq!(load(M::HILL_GIANT), 1000 * 2200 / 1450);
    assert_eq!(load(M::GHOST), 500, "a human's weight, not strong");
    assert_eq!(
        load(M::AIR_ELEMENTAL),
        1000 * 4 / 2,
        "no weight: by its size"
    );
    assert_eq!(
        load(M::YELLOW_LIGHT),
        500 / 2,
        "no weight, small, not strong"
    );
    assert_eq!(load(M::KILLER_BEE), 1, "at least one");
}

#[test]
fn what_each_one_can_carry() {
    let mut w = room();
    let here = at(10, 10);
    let mut take =
        |species: M, kind: K, quantity: u32, change: fn(&mut SimulationWorld, ActorId)| {
            let m = spawn(&mut w, species, here);
            change(&mut w, m);
            let o = drop_at(&mut w, here, kind);
            w.arena.items[o].quantity = quantity;
            w.can_carry(m, o)
        };
    let asis = |_: &mut SimulationWorld, _: ActorId| {};
    assert_eq!(take(M::LICHEN, K::DAGGER, 1, asis), 0, "1997 notake");
    assert_eq!(
        take(M::GRAY_DRAGON, K::GOLD_PIECE, 500, asis),
        500,
        "2018 gold"
    );
    assert_eq!(take(M::GRAY_DRAGON, K::ARROW, 5, asis), 1, "2027 no hands");
    assert_eq!(take(M::AIR_ELEMENTAL, K::ARROW, 5, asis), 5, "2023 engulfs");
    assert_eq!(take(M::SOLDIER, K::ARROW, 5, asis), 5);
    assert_eq!(take(M::HILL_GIANT, K::BOULDER, 1, asis), 1);
    assert_eq!(take(M::SOLDIER, K::BOULDER, 1, asis), 0, "too heavy");
    assert_eq!(take(M::WOOD_NYMPH, K::STATUE, 1, asis), 0, "2047");
    assert_eq!(take(M::WOOD_NYMPH, K::PLATE_MAIL, 1, asis), 1);
    let keeper = |w: &mut SimulationWorld, m: ActorId| {
        w.arena.actors[m].is_peaceful = true;
        w.arena.actors[m].mon.isshk = true;
    };
    assert_eq!(
        take(M::SHOPKEEPER, K::BOULDER, 1, keeper),
        1,
        "2034 no limit"
    );
    let peaceful = |w: &mut SimulationWorld, m: ActorId| w.arena.actors[m].is_peaceful = true;
    assert_eq!(take(M::SOLDIER, K::ARROW, 5, peaceful), 0);
    let part = take(M::WOOD_NYMPH, K::GOLD_PIECE, 40000, asis);
    assert!((20000..=32767).contains(&part), "2006 a part of {part}");
}

#[test]
fn what_it_must_not_touch() {
    // mon.c:1967-1972
    let mut w = room();
    let corpse_of = |w: &mut SimulationWorld, species: &str| {
        let o = drop_at(w, at(10, 10), K::CORPSE);
        w.arena.items[o].corpse_species = Some(CorpseSpecies::Vanilla(species.into()));
        o
    };
    let cockatrice = corpse_of(&mut w, "COCKATRICE");
    let rider = corpse_of(&mut w, "DEATH");
    let soldier = spawn(&mut w, M::SOLDIER, at(10, 10));
    assert!(!w.can_touch_safely(soldier, cockatrice));
    assert!(!w.can_touch_safely(soldier, rider));
    w.arena.actors[soldier].mon.misc_worn_check = WornMask::W_ARMG.bits();
    assert!(w.can_touch_safely(soldier, cockatrice));
    assert!(!w.can_touch_safely(soldier, rider), "gloves do not help");
    let golem = spawn(&mut w, M::STONE_GOLEM, at(10, 10));
    assert!(w.can_touch_safely(golem, cockatrice), "resists stoning");
    let silver = drop_at(&mut w, at(10, 10), K::SILVER_SABER);
    let bell = drop_at(&mut w, at(10, 10), K::BELL_OF_OPENING);
    for (species, sabre, rings) in [
        (M::SOLDIER, true, true),
        (M::VAMPIRE, false, false),
        (M::HOMUNCULUS, false, false),
        (M::TENGU, true, true),
        (M::WEREWOLF, false, false),
        (M::SHADE, false, false),
        (M::VLAD_THE_IMPALER, false, true),
    ] {
        let m = spawn(&mut w, species, at(10, 10));
        assert_eq!(w.can_touch_safely(m, silver), sabre, "{species:?}");
        assert_eq!(w.can_touch_safely(m, bell), rings, "{species:?} the Bell");
    }
}

#[test]
fn what_lies_out_of_reach() {
    // dogmove.c could_reach_item, cursed_object_at
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    let giant = spawn(&mut w, M::HILL_GIANT, at(10, 10));
    assert!(w.could_reach_item(jackal, at(11, 10)));
    drop_at(&mut w, at(11, 10), K::BOULDER);
    assert!(!w.could_reach_item(jackal, at(11, 10)) && w.could_reach_item(giant, at(11, 10)));
    w.level.set_tile(at(12, 10), Tile::Moat);
    w.level.set_tile(at(13, 10), Tile::Lava);
    let eel = spawn(&mut w, M::GIANT_EEL, at(12, 10));
    assert!(!w.could_reach_item(jackal, at(12, 10)) && w.could_reach_item(eel, at(12, 10)));
    assert!(!w.could_reach_item(jackal, at(13, 10)));
    let bar = drop_at(&mut w, at(14, 10), K::CANDY_BAR);
    assert!(!w.cursed_object_at(at(14, 10)));
    w.arena.items[bar].buc = Buc::Cursed;
    assert!(w.cursed_object_at(at(14, 10)));
}

// monmove.c stuff_prevents_passage, can_ooze, can_fog; hack.c cant_squeeze_thru

#[test]
fn what_does_not_go_under_a_door() {
    // monmove.c:2324-2361
    let mut w = room();
    let ooze = spawn(&mut w, M::GRAY_OOZE, at(10, 10));
    assert!(w.can_ooze(ooze), "with nothing");
    for (kind, passes) in [
        (K::ARROW, true),
        (K::DAGGER, true),
        (K::ELVEN_CLOAK, true),
        (K::LEATHER_GLOVES, true),
        (K::T_SHIRT, true),
        (K::FEDORA, true),
        (K::RUBY, true),
        (K::RIN_CONFLICT, true),
        (K::AMULET_OF_YENDOR, true),
        (K::WAX_CANDLE, true),
        (K::LOCK_PICK, true),
        (K::SACK, true),
        (K::GOLD_PIECE, false),
        (K::LONG_SWORD, false),
        (K::HELMET, false),
        (K::SCR_LIGHT, false),
        (K::ICE_BOX, false),
    ] {
        let o = give(&mut w, ooze, kind);
        assert_eq!(w.can_ooze(ooze), passes, "{kind:?}");
        w.arena.destroy_item(o);
    }
    // a bag with something in it
    let bag = give(&mut w, ooze, K::SACK);
    let ring = give(&mut w, ooze, K::RIN_CONFLICT);
    w.arena
        .set_location(ring, nethacked_arena::ItemLocation::InContainer(bag));
    assert!(w.stuff_prevents_passage(ooze));
    w.arena.destroy_item(ring);
    w.arena.destroy_item(bag);
    // a corpse: only of a tiny one
    let corpse = give(&mut w, ooze, K::CORPSE);
    for (species, stops) in [("NEWT", false), ("JACKAL", true)] {
        w.arena.items[corpse].corpse_species = Some(CorpseSpecies::Vanilla(species.into()));
        assert_eq!(w.stuff_prevents_passage(ooze), stops, "{species}");
    }
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    assert!(!w.can_ooze(jackal), "not amorphous");
}

#[test]
fn a_vampire_can_become_a_fog() {
    // monmove.c:2366
    let mut w = room();
    let vampire = spawn(&mut w, M::VAMPIRE, at(10, 10));
    assert!(!w.can_fog(vampire), "a vampire that does not change shape");
    w.arena.actors[vampire].mon.cham = Some(ActorSpecies::Vanilla("VAMPIRE".into()));
    assert!(w.can_fog(vampire));
    w.level.set_tile(at(10, 4), door(DoorState::Locked));
    w.arena.actors[vampire].coord = at(10, 5);
    assert!(reach(&mut w, vampire).contains(&(10, 4)), "under the door");
    give(&mut w, vampire, K::LONG_SWORD);
    assert!(!w.can_fog(vampire));
    let other = spawn(&mut w, M::VAMPIRE, at(10, 10));
    w.arena.actors[other].mon.cham = Some(ActorSpecies::Vanilla("VAMPIRE".into()));
    grant(&mut w, Prop::ProtFromShapeChangers);
    assert!(!w.can_fog(other));
}

#[test]
fn who_squeezes_through_a_tight_diagonal() {
    // hack.c:959-968
    let mut w = room();
    let squeezes = |w: &mut SimulationWorld, species: M| {
        // from the corner of the room to a square behind it
        w.level.set_tile(at(4, 4), Tile::Corr);
        let m = spawn(w, species, at(5, 5));
        (reach(w, m).contains(&(4, 4)), w.cant_squeeze_thru(m))
    };
    assert_eq!(squeezes(&mut w, M::JACKAL), (true, false));
    assert_eq!(squeezes(&mut w, M::HORSE), (false, true), "too big");
    assert_eq!(squeezes(&mut w, M::PYTHON), (true, false), "slithers");
    assert_eq!(squeezes(&mut w, M::XORN), (true, false), "passes walls");
    let soldier = spawn(&mut w, M::SOLDIER, at(5, 5));
    assert!(reach(&mut w, soldier).contains(&(4, 4)));
    give(&mut w, soldier, K::PLATE_MAIL);
    give(&mut w, soldier, K::HEAVY_IRON_BALL);
    assert!(w.curr_mon_load(soldier) > 600);
    assert!(
        !reach(&mut w, soldier).contains(&(4, 4)),
        "carries too much"
    );
}

// mondata.c, trap.c: traps

#[test]
fn what_a_monster_knows_of_traps() {
    // mondata.c:1620, 1622, 1634
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    assert!(w.mon_knows_traps(jackal, NO_TRAP) && !w.mon_knows_traps(jackal, ALL_TRAPS));
    w.mon_learns_traps(jackal, TrapType::Web);
    assert_eq!(w.arena.actors[jackal].mon.mtrapseen, 1 << 17);
    assert!(w.mon_knows_traps(jackal, ttyp(TrapType::Web)));
    assert!(!w.mon_knows_traps(jackal, NO_TRAP) && w.mon_knows_traps(jackal, ALL_TRAPS));
    w.mon_learns_ttyp(jackal, ALL_TRAPS);
    assert!((1..26).all(|t| w.mon_knows_traps(jackal, t)));
    w.mon_learns_ttyp(jackal, NO_TRAP);
    assert_eq!(w.arena.actors[jackal].mon.mtrapseen, 0);
}

#[test]
fn those_who_see_a_trap_go_off_remember_it() {
    // mondata.c:1640-1656
    let mut w = room();
    let trap = at(10, 10);
    let species = [
        (M::SOLDIER, at(17, 10), true),
        (M::SOLDIER, at(18, 10), false),
        (M::JACKAL, at(11, 10), false),
        (M::HUMAN_ZOMBIE, at(11, 10), false),
        (M::SOLDIER, at(11, 11), true),
    ];
    let mons: Vec<_> = species
        .iter()
        .map(|(s, c, _)| spawn(&mut w, *s, *c))
        .collect();
    w.arena.actors[mons[4]].mon.mcansee = false;
    w.mons_see_trap(trap, TrapType::Dart);
    let knows = |w: &SimulationWorld, m: ActorId| w.mon_knows_traps(m, ttyp(TrapType::Dart));
    for (m, (s, c, sees)) in mons.iter().zip(species).take(4) {
        assert_eq!(knows(&w, *m), sees, "{s:?} at {c:?}");
    }
    assert!(!knows(&w, mons[4]), "a blind one");
    w.level.lit = Some(vec![vec![false; 21]; 80]);
    w.arena.actors[mons[4]].mon.mcansee = true;
    w.mons_see_trap(trap, TrapType::Pit);
    assert!(
        w.mon_knows_traps(mons[4], ttyp(TrapType::Pit)),
        "next to it"
    );
    assert!(
        !w.mon_knows_traps(mons[0], ttyp(TrapType::Pit)),
        "in the dark"
    );
}

#[test]
fn which_traps_are_harmless() {
    // trap.c:1112-1183
    let mut w = room();
    let mut harmless = |species: M, trap: TrapType| {
        let m = spawn(&mut w, species, at(10, 10));
        w.m_harmless_trap(m, trap)
    };
    use TrapType::*;
    for (species, trap, safe) in [
        (M::JACKAL, Arrow, false),
        (M::BAT, Arrow, true),
        (M::FLOATING_EYE, Pit, true),
        (M::BAT, Teleport, false),
        (M::JACKAL, Dart, false),
        (M::JACKAL, RockFall, false),
        (M::JACKAL, SleepingGas, false),
        (M::HUMAN_ZOMBIE, SleepingGas, true),
        (M::JACKAL, Rust, true),
        (M::IRON_GOLEM, Rust, false),
        (M::JACKAL, Fire, false),
        (M::HELL_HOUND, Fire, true),
        (M::GIANT_SPIDER, Pit, false),
        (M::LURKER_ABOVE, SpikedPit, true),
        (M::ROCK_PIERCER, SpikedPit, true),
        (M::JACKAL, LevelTeleport, false),
        (M::JACKAL, Web, false),
        (M::GIANT_SPIDER, Web, true),
        (M::GRAY_OOZE, Web, true),
        (M::FOG_CLOUD, Web, true),
        (M::FIRE_ELEMENTAL, Web, true),
        (M::JACKAL, AntiMagic, false),
        (M::GRAY_DRAGON, AntiMagic, true),
        (M::ORACLE, AntiMagic, true),
        (M::BABY_GRAY_DRAGON, AntiMagic, true),
        (M::JACKAL, Polymorph, false),
    ] {
        assert_eq!(harmless(species, trap), safe, "{species:?} {trap:?}");
    }
    w.current_branch = BranchId::Sokoban;
    // the pit that is left keeps Sokoban's rules (trap.c maybe_finish_sokoban)
    assert!(w.maketrap(at(5, 5), TrapType::Pit, &mut Vec::new()));
    let bat = spawn(&mut w, M::BAT, at(10, 10));
    let piercer = spawn(&mut w, M::ROCK_PIERCER, at(10, 10));
    assert!(!w.m_harmless_trap(bat, Pit) && !w.m_harmless_trap(piercer, Pit));
}

#[test]
fn what_a_monster_wears_protects_it() {
    // mondata.c Resists_Elem, resists_magm, defended
    let mut w = room();
    let soldier = spawn(&mut w, M::SOLDIER, at(10, 10));
    assert!(!w.resists_elem(soldier, Prop::FireRes));
    w.arena.actors[soldier].mon.mintrinsics = MResist::FIRE;
    assert!(w.resists_elem(soldier, Prop::FireRes) && !w.resists_elem(soldier, Prop::ColdRes));
    let wear = |w: &mut SimulationWorld, kind: K, mask: WornMask| {
        let o = give(w, soldier, kind);
        w.arena.items[o].obj.owornmask = mask.bits();
        o
    };
    let carried = give(&mut w, soldier, K::CLOAK_OF_MAGIC_RESISTANCE);
    assert!(!w.resists_magm(soldier), "not worn");
    w.arena.items[carried].obj.owornmask = WornMask::W_ARMC.bits();
    assert!(w.resists_magm(soldier));
    w.arena.destroy_item(carried);
    wear(&mut w, K::ALCHEMY_SMOCK, WornMask::W_ARMC);
    assert!(w.resists_elem(soldier, Prop::PoisonRes) && w.resists_elem(soldier, Prop::AcidRes));
    use nethacked_types::DamageType as D;
    let dragon = spawn(&mut w, M::ORANGE_DRAGON, at(10, 10));
    assert!(w.defended(dragon, D::Sleep) && w.defended(dragon, D::Paralyze));
    assert!(!w.defended(dragon, D::Fire) && !w.defended(dragon, D::Phys));
    let silver = spawn(&mut w, M::SILVER_DRAGON, at(10, 10));
    assert!(![D::MagicMissile, D::Cold, D::Elec]
        .iter()
        .any(|d| w.defended(silver, *d)));
}

// monmove.c onscary

#[test]
fn what_scares_whom() {
    // monmove.c:253-276
    let mut w = room();
    let scroll = at(10, 10);
    drop_at(&mut w, scroll, K::SCR_SCARE_MONSTER);
    let sound = at(0, 0);
    let scared = |w: &mut SimulationWorld, species: M, c: Coord| {
        let m = spawn(w, species, at(12, 10));
        w.onscary(c, m)
    };
    for (species, by_scroll, by_sound) in [
        (M::JACKAL, true, true),
        (M::MINOTAUR, true, true),
        (M::SOLDIER, false, true),
        (M::WIZARD_OF_YENDOR, false, true),
        (M::ANGEL, false, false),
        (M::ALEAX, false, false),
        (M::DEATH, false, false),
    ] {
        assert_eq!(scared(&mut w, species, scroll), by_scroll, "{species:?}");
        assert_eq!(scared(&mut w, species, sound), by_sound, "{species:?}");
    }
    let rodney = spawn(&mut w, M::WIZARD_OF_YENDOR, at(12, 10));
    w.arena.actors[rodney].mon.iswiz = true;
    assert!(!w.onscary(sound, rodney));
    let altar = Tile::Altar {
        align: nethacked_types::Alignment::Chaotic,
    };
    w.level.set_tile(at(14, 10), altar);
    assert!(scared(&mut w, M::VAMPIRE, at(14, 10)));
    assert!(!scared(&mut w, M::JACKAL, at(14, 10)));
    let shifted = spawn(&mut w, M::FOG_CLOUD, at(12, 10));
    w.arena.actors[shifted].mon.cham = Some(ActorSpecies::Vanilla("VAMPIRE".into()));
    assert!(w.onscary(at(14, 10), shifted));
}

#[test]
fn a_shopkeeper_at_home_fears_nothing() {
    // monmove.c:262-264, a poly'd one: humans are safe anyway
    use nethacked_dungeon::{Rect, Room, RoomType};
    let mut w = room();
    let shop = Room::new(Rect::new(8, 8, 6, 5), RoomType::Shop);
    w.level.sq.clear();
    w.level.set_rooms(vec![shop]); // C topologize
    drop_at(&mut w, at(10, 10), K::SCR_SCARE_MONSTER);
    let keeper = spawn(&mut w, M::JACKAL, at(11, 10));
    assert!(w.onscary(at(10, 10), keeper));
    w.arena.actors[keeper].mon.isshk = true;
    let shoplevel = nethacked_arena::DLevel {
        dnum: w.current_branch as i16,
        dlevel: w.depth as i16,
    };
    w.arena.actors[keeper].mon.eshk = Some(Box::new(nethacked_arena::Eshk {
        shoproom: 3, // C ROOMOFFSET: the first room
        shoplevel,
        ..Default::default()
    }));
    assert!(!w.onscary(at(10, 10), keeper));
    w.arena.actors[keeper].coord = at(20, 14);
    assert!(w.onscary(at(10, 10), keeper), "out of his shop");
}

#[test]
fn elbereth_guards_the_hero_and_her_image() {
    // monmove.c:292-303
    use nethacked_core::engraving::{Engraving, EngravingMedium};
    let mut w = room();
    let (here, image) = (at(20, 10), at(10, 10));
    for c in [here, image] {
        let e = Engraving::new("elbereth", EngravingMedium::Burned);
        w.level.set_engraving(c, e);
    }
    let jackal = spawn(&mut w, M::JACKAL, at(11, 10));
    (
        w.arena.actors[jackal].mon.mux,
        w.arena.actors[jackal].mon.muy,
    ) = (10, 10);
    assert!(w.onscary(here, jackal));
    assert!(!w.onscary(image, jackal));
    grant(&mut w, Prop::Displaced);
    assert!(w.onscary(image, jackal));
    for branch in [BranchId::Gehennom, BranchId::AstralPlane] {
        w.current_branch = branch;
        assert!(!w.onscary(here, jackal), "{branch:?}");
    }
    w.current_branch = BranchId::VladsTower;
    assert!(w.onscary(here, jackal));
    let minotaur = spawn(&mut w, M::MINOTAUR, at(11, 10));
    assert!(!w.onscary(here, minotaur));
    w.arena.actors[jackal].mon.mcansee = false;
    assert!(!w.onscary(here, jackal), "a blind one");
    w.arena.actors[jackal].mon.mcansee = true;
    w.arena.actors[jackal].is_peaceful = true;
    assert!(!w.onscary(here, jackal), "a peaceful one");
    let longer = Engraving::new("Elbereth!", EngravingMedium::Burned);
    w.level.set_engraving(here, longer);
    w.arena.actors[jackal].is_peaceful = false;
    assert!(!w.onscary(here, jackal), "the whole text counts");
    let worn = Engraving::new("mlbereth", EngravingMedium::Burned);
    w.level.set_engraving(here, worn);
    assert!(!w.onscary(here, jackal), "a worn one");
    let whole = Engraving::new("ElbeReth", EngravingMedium::Burned);
    w.level.set_engraving(here, whole);
    assert!(w.onscary(here, jackal));
    // a shopkeeper out of his shop and a guard, even in another form
    w.arena.actors[jackal].mon.isshk = true;
    assert!(!w.onscary(here, jackal));
    w.arena.actors[jackal].mon.isshk = false;
    w.arena.actors[jackal].mon.isgd = true;
    assert!(!w.onscary(here, jackal));
}

// track.c

#[test]
fn tracks_are_kept_for_100_steps() {
    // track.c:27-72
    let mut w = room();
    w.initrack();
    assert!(!w.hastrack(at(5, 5)) && w.gettrack(at(5, 5)).is_none());
    let step = |i: usize| at(5 + i % 26, 5 + i / 26);
    for i in 0..100 {
        put_hero(&mut w, step(i));
        w.settrack();
    }
    assert!((0..100).all(|i| w.hastrack(step(i))));
    assert_eq!(
        w.gettrack(at(27, 9)),
        Some(step(99)),
        "the newest next to it"
    );
    assert_eq!(w.gettrack(step(99)), None, "it stands on the newest");
    put_hero(&mut w, at(20, 14));
    w.settrack();
    assert!(!w.hastrack(step(0)) && w.hastrack(step(1)) && w.hastrack(at(20, 14)));
    assert_eq!(w.gettrack(at(21, 15)), Some(at(20, 14)));
    // older ones are found behind the place where the ring starts again
    assert_eq!(w.gettrack(at(27, 9)), Some(step(99)));
    assert_eq!(w.level.utrack.ring.len(), 100);
}

#[test]
fn tracks_stay_on_their_level() {
    let mut w = SimulationWorld::new_with_seed(11);
    w.level.utrack.clear();
    let down = w.level.stairs_down;
    put_hero(&mut w, down);
    w.settrack();
    assert!(w.hastrack(down));
    w.step_player_action(ActionAst::Descend);
    assert_eq!(w.depth, 2);
    let there = w.level.utrack.ring.clone();
    assert!(
        there.len() <= 1,
        "a new level has only this turn's: {there:?}"
    );
    w.step_player_action(ActionAst::Ascend);
    assert!(w.hastrack(down), "found again on the old one");
}

#[test]
fn a_stealth_ring_leaves_no_track() {
    // track.c:24
    let mut w = room();
    w.initrack();
    let pid = w.player_id;
    let ring = give(&mut w, pid, K::RIN_STEALTH);
    w.setworn(Some(ring), WornMask::W_RINGR);
    w.settrack();
    assert!(!w.hastrack(w.hero_coord()));
    w.setnotworn(ring);
    w.settrack();
    assert!(w.hastrack(w.hero_coord()));
}

#[test]
fn a_monster_remembers_four_squares() {
    // monmove.c:78-95
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, at(10, 10));
    for x in 10..15 {
        w.mon_track_add(jackal, at(x, 10));
    }
    let xs = w.arena.actors[jackal].mon.mtrack.map(|c| c.x);
    assert_eq!(xs, [14, 13, 12, 11]);
    w.mon_track_clear(jackal);
    assert_eq!(
        w.arena.actors[jackal].mon.mtrack.map(|c| (c.x, c.y)),
        [(0, 0); 4]
    );
}

#[test]
fn who_follows_a_track() {
    // mondata.c:626
    let mut w = room();
    let (dog, worm) = (def(&w, M::JACKAL), def(&w, M::GRAY_OOZE));
    assert!(w.can_track(&dog) && !w.can_track(&worm));
    let pid = w.player_id;
    let sword = give(&mut w, pid, K::LONG_SWORD);
    w.set_uwep(Some(sword));
    assert!(!w.can_track(&worm));
    w.arena.items[sword].artifact_id = Some("ART_EXCALIBUR".into());
    assert!(w.can_track(&worm));
}

// mondata.c locomotion, stagger, passes_bars

#[test]
fn how_each_one_moves_and_reels() {
    // mondata.c:1380-1407
    let w = room();
    for (species, moves, reels) in [
        (M::FLOATING_EYE, "float", "wobble"),
        (M::BAT, "fly", "flutter"),
        (M::RED_DRAGON, "fly", "stagger"),
        (M::PYTHON, "slither", "falter"),
        (M::GRAY_OOZE, "ooze", "tremble"),
        (M::LICHEN, "crawl", "falter"),
        (M::BROWN_MOLD, "wiggle", "pulsate"),
        (M::GELATINOUS_CUBE, "crawl", "falter"),
        (M::JACKAL, "walk", "reel"),
    ] {
        let g = gait(&def(&w, species));
        assert_eq!(
            Messages::locomotion(g, "walk", Locale::En),
            moves,
            "{species:?}"
        );
        assert_eq!(
            Messages::stagger(g, "reel", Locale::En),
            reels,
            "{species:?}"
        );
    }
    let bat = gait(&def(&w, M::BAT));
    assert_eq!(Messages::locomotion(bat, "Move", Locale::En), "Fly");
    assert_eq!(Messages::stagger(bat, "Stagger", Locale::En), "Flutter");
    assert_eq!(Messages::locomotion(bat, "йде", Locale::Uk), "летить");
    assert_eq!(Messages::stagger(bat, "Хитається", Locale::Uk), "Тріпоче");
}

#[test]
fn one_that_holds_the_hero() {
    // mon.c:2107 iron bars, :2234 under a door
    let mut w = room();
    w.level.set_tile(at(10, 4), door(DoorState::Locked));
    let cloud = spawn(&mut w, M::FOG_CLOUD, at(10, 5));
    w.plight.ustuck = Some(cloud);
    assert_eq!(w.mon_allowflags(cloud) & ALLOW_BARS, 0);
    assert!(
        reach(&mut w, cloud).contains(&(10, 4)),
        "not with her inside"
    );
    w.plight.uswallow = true;
    assert!(!reach(&mut w, cloud).contains(&(10, 4)));
    let other = spawn(&mut w, M::FOG_CLOUD, at(11, 5));
    assert_eq!(w.mon_allowflags(other) & ALLOW_BARS, ALLOW_BARS);
}

#[test]
fn a_peaceful_digger_spares_the_walls_of_a_temple() {
    // mon.c:2217-2221; in_rooms counts the walls, hack.c:3462-3536
    use nethacked_dungeon::{Rect, Room, RoomType};
    let mut w = room();
    let alignment = nethacked_types::Alignment::Neutral;
    let temple = Room::new(Rect::new(10, 0, 4, 4), RoomType::Temple { alignment });
    // an ordinary room has the wall at x = 10 too
    w.level.sq.clear();
    w.level.set_rooms(vec![
        Room::new(Rect::new(6, 0, 4, 4), RoomType::Normal),
        temple,
    ]);
    let dwarf = spawn(&mut w, M::DWARF, at(9, 5));
    let pick = give(&mut w, dwarf, K::PICK_AXE);
    w.arena.actors[dwarf].mon.mw = Some(pick);
    let digs = |w: &mut SimulationWorld| {
        let r = reach(w, dwarf);
        [8, 9, 10].map(|x| r.contains(&(x, 4)))
    };
    assert_eq!(digs(&mut w), [true; 3], "a hostile one digs anywhere");
    w.arena.actors[dwarf].is_peaceful = true;
    assert_eq!(digs(&mut w), [true, true, false], "the shared wall");
}

#[test]
fn who_passes_iron_bars() {
    // mondata.c:554-563
    let w = room();
    for (species, passes) in [
        (M::GHOST, true),
        (M::GRAY_OOZE, true),
        (M::FOG_CLOUD, true),
        (M::NEWT, true),
        (M::RUST_MONSTER, true),
        (M::BLACK_PUDDING, true),
        (M::ROCK_MOLE, true),
        (M::SNAKE, true),
        (M::PYTHON, false),
        (M::JACKAL, false),
    ] {
        assert_eq!(passes_bars(&def(&w, species)), passes, "{species:?}");
    }
}
