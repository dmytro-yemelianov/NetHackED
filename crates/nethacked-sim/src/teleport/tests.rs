//! Teleports no command of the hero reaches yet: the traps under her and
//! under monsters are T2's, the portals M6b's. The lines are C's.

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_dungeon::{DestArea, Rect};
use nethacked_types::{BranchId, Buc, Coord, Tile, TrapType};

use crate::carry_over::utotype;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::mtrap::mintrapflags;
use crate::oracle::Draw;
use crate::world::SimulationWorld;

/// The hero alone in a lit room without a trap.
fn world() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(1);
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.level.traps.clear();
    let here = w.level.rooms[0].center();
    w.arena.actors[w.player_id].coord = here;
    w.level.rooms[0].is_dark = false;
    w.level.set_tile(here, Tile::Room);
    w
}

fn beside(w: &SimulationWorld) -> Coord {
    let here = w.hero_coord();
    Coord::new_unchecked(here.x + 1, here.y)
}

/// These `rn2` draws, in order.
fn tape(w: &mut SimulationWorld, draws: &[(i64, i64)]) {
    let draw = |&(arg, result): &(i64, i64)| Draw {
        func: "rn2".into(),
        args: vec![arg],
        result,
        site: "test teleport.c:0".into(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

/// An orc on a trap beside the hero.
fn orc_on(w: &mut SimulationWorld, typ: TrapType) -> (ActorId, Coord) {
    let at = beside(w);
    w.level.set_tile(at, Tile::Room);
    let (ptr, flags) = (w.species_index(M::HILL_ORC), MmFlags::NO_MINVENT);
    let orc = w.makemon(ptr, Some(at), flags, &mut Vec::new()).unwrap();
    w.maketrap(at, typ, &mut Vec::new());
    (orc, at)
}

fn said(events: &[GameEvent]) -> Vec<&str> {
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    });
    lines.collect()
}

// C: teleport.c mtele_trap, a trap with a place and one for the vault
#[test]
fn a_monsters_trap_sends_it_to_its_place_unless_someone_is_there() {
    let mut w = world();
    let (orc, at) = orc_on(&mut w, TrapType::Teleport);
    let here = w.hero_coord();
    w.level.traps.get_mut(&at).unwrap().launch = Some(here);
    w.mtele_trap(orc, at, 0, &mut Vec::new());
    assert_eq!(w.arena.actors[orc].coord, at, "the hero is there");
    let to = Coord::new_unchecked(here.x - 1, here.y);
    w.level.set_tile(to, Tile::Room);
    w.level.traps.get_mut(&at).unwrap().launch = Some(to);
    let mut events = Vec::new();
    w.mtele_trap(orc, at, 1, &mut events);
    assert_eq!(w.arena.actors[orc].coord, to);
    let lines = said(&events);
    assert_eq!(lines.last(), Some(&"The hill orc seems disoriented."));
    assert!(w.level.traps[&at].tseen);
    w.level.no_teleport = true;
    w.mtele_trap(orc, at, 1, &mut events);
    assert_eq!(w.arena.actors[orc].coord, to, "noteleport_level");
}

// C: teleport.c mlevel_tele_trap
#[test]
fn a_monster_falls_through_a_hole_or_is_teleported_off_the_level() {
    for (typ, line) in [
        (TrapType::Hole, "Suddenly, the hill orc falls into a hole."),
        (
            TrapType::TrapDoor,
            "Suddenly, the hill orc falls through a trap door.",
        ),
    ] {
        let mut w = world();
        let (orc, at) = orc_on(&mut w, typ);
        let mut events = Vec::new();
        assert_eq!(w.mlevel_tele_trap(orc, Some(at), false, 1, &mut events), 3);
        assert_eq!(said(&events), [line]);
        assert!(!w.fmon().contains(&orc), "it is on its way");
    }
}

// C: teleport.c mlevel_tele_trap: the Amulet's bearer stays
#[test]
fn a_monster_with_the_amulet_seems_disoriented() {
    let mut w = world();
    let (orc, at) = orc_on(&mut w, TrapType::LevelTeleport);
    let amulet = w.mksobj(K::AMULET_OF_YENDOR, false, false);
    w.arena
        .set_location(amulet, nethacked_arena::ItemLocation::CarriedBy(orc));
    let mut events = Vec::new();
    assert_eq!(w.mlevel_tele_trap(orc, Some(at), false, 1, &mut events), 0);
    assert_eq!(
        said(&events),
        ["The hill orc seems very disoriented for a moment."]
    );
}

// C: teleport.c tele_trap
#[test]
fn the_heros_trap_moves_who_stands_on_its_place() {
    let mut w = world();
    let (orc, at) = orc_on(&mut w, TrapType::Pit);
    w.deltrap(at, &mut Vec::new());
    let here = w.hero_coord();
    w.maketrap(here, TrapType::Teleport, &mut Vec::new());
    w.level.traps.get_mut(&here).unwrap().launch = Some(at);
    let mut events = Vec::new();
    w.tele_trap(here, &mut events);
    assert_eq!(w.hero_coord(), at);
    assert_ne!(w.arena.actors[orc].coord, at);
    assert!(said(&events).contains(&"You materialize in a different location!"));
    // Antimagic and a level that forbids teleports: a wrench
    w.level.no_teleport = true;
    events.clear();
    w.tele_trap(here, &mut events);
    assert_eq!(said(&events), ["You feel a wrenching sensation."]);
}

// C: teleport.c level_tele_trap, level_tele, random_teleport_level
#[test]
fn a_level_teleporter_goes_by_antimagic_and_control() {
    let mut w = world();
    let here = w.hero_coord();
    w.maketrap(here, TrapType::LevelTeleport, &mut Vec::new());
    w.hero_props.get_mut(Prop::Antimagic).intrinsic = 1;
    let mut events = Vec::new();
    w.level_tele_trap(here, 0, &mut events);
    let onto = "You step onto a level teleport trap!";
    assert_eq!(said(&events), [onto, "You feel a wrenching sensation."]);
    assert!(w.level.traps.contains_key(&here));
    // rn2(5) lets her go, and rn2(3) = 0 from depth 1 is depth 2
    events.clear();
    tape(&mut w, &[(5, 1), (3, 0)]);
    w.level_tele_trap(here, mintrapflags::VIASITTING, &mut events);
    assert_eq!(said(&events)[0], "You trigger a level teleport trap!");
    assert!(w.level.traps.is_empty());
    assert_eq!(w.tape_left(), 0);
    let to = (BranchId::DungeonsOfDoom as i16, 2);
    assert_ne!(w.carry.goto.utotype, 0);
    assert_eq!(w.carry.goto.utolev, to);
}

// C: teleport.c random_teleport_level's rn2(5) = 0, level_tele's shudder
#[test]
fn a_level_teleporter_may_only_shake_her() {
    let mut w = world();
    let here = w.hero_coord();
    w.maketrap(here, TrapType::LevelTeleport, &mut Vec::new());
    let mut events = Vec::new();
    tape(&mut w, &[(5, 0)]);
    w.level_tele_trap(here, mintrapflags::VIASITTING, &mut events);
    assert_eq!(said(&events)[1], "You shudder for a moment.");
    assert!(w.level.traps.is_empty());
    assert_eq!(w.carry.goto.utotype, 0);
}

// C: teleport.c domagicportal, do.c deferred_goto, goto_level (portal)
#[test]
fn a_portal_stuns_her_and_brings_her_to_the_one_beyond() {
    let mut w = world();
    let here = w.hero_coord();
    w.maketrap(here, TrapType::MagicPortal, &mut Vec::new());
    let (mines, main) = (
        BranchId::GnomishMines as i16,
        BranchId::DungeonsOfDoom as i16,
    );
    w.level.traps.get_mut(&here).unwrap().dst = Some((mines, 2));
    let mut events = Vec::new();
    w.domagicportal(here, &mut events);
    assert_eq!(said(&events), ["You activated a magic portal!"]);
    assert_eq!(w.carry.goto.utotype, utotype::PORTAL | utotype::DEFERRED);
    assert_eq!(w.depth, 1, "deferred");
    assert!(w.goto_if_scheduled(&mut events));
    assert_eq!((w.current_branch, w.depth), (BranchId::GnomishMines, 2));
    assert!(said(&events).contains(&"You feel slightly dizzy."));
    assert!(w.hero.afflictions.transient.stunned > 0);
    // back by the portal of this level, wherever it is
    let far = w.hero_coord();
    w.maketrap(far, TrapType::MagicPortal, &mut Vec::new());
    w.schedule_goto((main, 1), 0, None, None);
    w.goto_if_scheduled(&mut events);
    w.schedule_goto((mines, 2), utotype::PORTAL, None, None);
    w.goto_if_scheduled(&mut events);
    assert_eq!(w.hero_coord(), far);
    assert!(w.level.traps[&far].tseen);
}

// C: do.c goto_level: d(max(dist, 1), 6) for a fall
#[test]
fn a_fall_through_two_levels_hurts_twice() {
    let mut w = world();
    w.arena.actors[w.player_id].hp = 100;
    w.arena.actors[w.player_id].max_hp = 100;
    let main = BranchId::DungeonsOfDoom as i16;
    w.schedule_goto((main, 3), utotype::FALLING, None, None);
    w.goto_if_scheduled(&mut Vec::new());
    let lost = 100 - w.arena.actors[w.player_id].hp;
    assert!(w.depth == 3 && (2..=12).contains(&lost), "{lost}");
}

// C: do.c temperature_change_msg
#[test]
fn a_hot_level_is_told_and_so_is_leaving_it() {
    let mut w = world();
    w.level.flags.temperature = 1;
    let mut events = Vec::new();
    let uz0 = w.u_uz();
    w.temperature_change_msg(0, uz0, &mut events);
    assert_eq!(said(&events), ["It is hot here."]);
    events.clear();
    w.level.flags.temperature = 0;
    w.temperature_change_msg(1, uz0, &mut events);
    w.temperature_change_msg(-1, uz0, &mut events);
    w.temperature_change_msg(0, uz0, &mut events);
    assert_eq!(
        said(&events),
        ["The heat is gone.", "You are out of the cold."]
    );
}

// C: teleport.c tele_to_rnd_pet
#[test]
fn she_goes_beside_a_far_pet() {
    let mut w = world();
    let far = w.level.rooms.last().unwrap().center();
    let (ptr, flags) = (w.species_index(M::KITTEN), MmFlags::NO_MINVENT);
    let cat = w.makemon(ptr, Some(far), flags, &mut Vec::new()).unwrap();
    w.arena.actors[cat].is_tame = true;
    w.arena.actors[cat].mon.mcanmove = true;
    let far = w.arena.actors[cat].coord;
    for _ in 0..40 {
        w.tele_to_rnd_pet(&mut Vec::new());
    }
    assert_eq!(w.hero_coord().chebyshev_distance(far), 1);
}

// C: teleport.c rloco, shk.c stolen_value: goods that fly out are not bought
#[test]
fn a_random_place_is_a_good_one() {
    let mut w = world();
    let ball = w.mksobj(K::BOULDER, false, false);
    assert!(w.rloco(ball, &mut Vec::new()));
    let nethacked_arena::ItemLocation::Floor(at) = w.arena.items[ball].location else {
        panic!("it is on the floor");
    };
    assert_ne!(at, w.hero_coord());
    let ring = w.mksobj(K::RIN_TELEPORT_CONTROL, false, false);
    w.arena.items[ring].buc = Buc::Uncursed;
    w.setworn(Some(ring), WornMask::W_RINGL);
    assert!(w.teleport_control());
}

// C: teleport.c:385 tele_jump_ok, 1586 rloc_pos_ok, 2116 rloco; mkmaze.c:369 place_lregion
#[test]
fn the_regions_of_a_level_say_who_lands_where() {
    let mut w = world();
    let rect = |x1, x2| Rect {
        x1,
        y1: 3,
        x2,
        y2: 5,
    };
    for x in 1..=30 {
        for y in 3..=5 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    w.level.dndest = Some(DestArea {
        area: rect(5, 20),
        exclude: Some(rect(5, 18)),
    });
    let at = |x| Coord::new_unchecked(x, 4);
    // neither out of the closed part nor into it
    assert!(w.tele_jump_ok(at(6), at(7)) && w.tele_jump_ok(at(25), at(19)));
    assert!(!w.tele_jump_ok(at(6), at(25)) && !w.tele_jump_ok(at(25), at(6)));
    for _ in 0..20 {
        w.u_on_rndspot(false, false, &mut Vec::new());
        assert!((19..=20).contains(&w.hero_coord().x), "from above");
        assert_eq!(w.plight.u0(), w.hero_coord(), "dungeon.c:1589");
    }
    // a migrating monster: C's flags are in its row, bit 0 for one that moves up
    w.arena.actors[w.player_id].coord = at(24);
    let (mon, _) = orc_on(&mut w, TrapType::Magic);
    w.arena.actors[w.player_id].coord = at(28);
    for (flags, x, ok) in [(0, 19, true), (0, 26, false), (0, 6, false), (1, 26, true)] {
        w.arena.actors[mon].coord = Coord::new_unchecked(0, flags);
        assert_eq!(w.rloc_pos_ok(at(x), mon), ok, "{flags} {x}");
    }
}
