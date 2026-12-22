//! M6a gate 1: the traces that wave 1's cards compared only up to another
//! card's stub, replayed whole, and tests of two cards on one world.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::region::NhRect;
use nethacked_sim::oracle::{self, replay_turns, world_from_trace};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{Buc, GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{BranchId, Coord, Direction, Tile, TrapType, TrapVl};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, grant, room, set_trap, spawn, HERO};

/// The traces that agree with C to the end.
const WHOLE: [&str; 24] = [
    "trap-pit-hero",
    "trap-pit-mon",
    "trap-spiked-pit-hero",
    "trap-web-hero",
    "trap-web-mon",
    "trap-vibrating-square-hero",
    "trap-vibrating-square-mon",
    "trap-landmine-hero",
    "trap-landmine-mon",
    "trap-mon-killed",
    "trap-pet",
    "trap-flyer",
    "trap-rolling-boulder-hero",
    "trap-rolling-boulder-mon",
    "trap-statue-hero",
    "trap-hole-mon",
    "trap-trapdoor-mon",
    "trap-magic-portal-hero",
    "trap-magic-portal-mon",
    "rb-boulder",
    "rb-door",
    "rb-empty",
    "dig-flood",
    "trap-teleport-hero",
];

/// C's makemon returns at once on a level whose `rndmongen` is off
/// (makemon.c:1168), and the engine's levels have no such flag: the draw of
/// makemon/place.rs where C drew `u_wipe_engr`'s (allmain.c:360).
const NO_RNDMONGEN: &str = "a level without random monsters, rndmongen (M6c)";
const UNTRAP: &str = "#untrap has no action in the replay: card T4";
const SIT: &str = "#sit has no action in the replay: card F2";
const DNDEST: &str = "svd.dndest, where she falls to: card Y2";
const D2: &str = "card D2's scatter, ship_object and hits_bars";

/// The other traces: exactly the commands that agree, a word of what ends the
/// replay there, and who owns it.
const STOPS: [(&str, usize, &str, &str); 14] = [
    ("trap-spiked-pit-mon", 9, "makemon", NO_RNDMONGEN),
    ("trap-statue-mon", 0, "makemon", NO_RNDMONGEN),
    ("walk-displace", 14, "makemon", NO_RNDMONGEN),
    ("walk-trapped", 13, "makemon", NO_RNDMONGEN),
    ("untrap-pit-mon", 3, "untrap", UNTRAP),
    ("untrap-web", 3, "untrap", UNTRAP),
    ("dig-flow", 9, "untrap", UNTRAP),
    ("sit-trap", 1, "no direction", SIT),
    ("sit-bear", 1, "no direction", SIT),
    ("trap-hole-hero", 0, "place_lregion", DNDEST),
    ("trap-trapdoor-hero", 0, "place_lregion", DNDEST),
    ("rb-bars", 0, "obj_resists", D2),
    ("rb-hole", 0, "ship_object", D2),
    ("rb-landmine", 0, "scatter", D2),
];

// C: trap.c dotrap, mintrap, launch_obj; dig.c liquid_flow
#[test]
fn the_traces_of_wave_one_replay_whole() {
    let mut bad = Vec::new();
    let whole = WHOLE.iter().map(|n| (*n, None));
    let stops = STOPS.iter().map(|s| (s.0, Some(s)));
    for (name, stop) in whole.chain(stops) {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        let good = match (stop, &end) {
            (None, None) => r.agreed == r.played,
            (Some(s), Some(text)) => r.agreed == s.1 && text.contains(s.2),
            _ => false,
        };
        if !good {
            let owner = stop.map_or("whole", |s| s.3);
            bad.push(format!("{name} ({owner}): {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn said(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

/// [`room`] with the draws of `seed`.
fn seeded(seed: u64) -> SimulationWorld {
    let mut w = room();
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    w
}

fn moat_around(w: &mut SimulationWorld, c: Coord) {
    for x in c.x - 1..=c.x + 1 {
        for y in c.y - 1..=c.y + 1 {
            if (x, y) != (c.x, c.y) {
                w.level.set_tile(at(x, y), Tile::Moat);
            }
        }
    }
}

// C: dig.c:1414-1497 mdig_tunnel: no liquid_flow, the water stays out
#[test]
fn a_monster_that_tunnels_beside_water_lets_none_in() {
    for seed in 0..20 {
        let mut w = seeded(seed);
        let c = at(12, 8);
        moat_around(&mut w, c);
        w.level.set_tile(c, Tile::Stone);
        let dwarf = spawn(&mut w, M::DWARF, c);
        assert!(!w.mdig_tunnel(dwarf, &mut Vec::new()));
        assert_eq!(*w.level.get_tile(c), Tile::Corr);
    }
}

// C: trap.c:3180 blow_up_landmine -> dig.c:606 fillholetyp, :838 liquid_flow
#[test]
fn a_monsters_mine_crater_beside_water_floods() {
    let flooded = (0..40).any(|seed| {
        let mut w = seeded(seed);
        let c = at(12, 8);
        moat_around(&mut w, c);
        set_trap(&mut w, c, TrapType::Landmine);
        let giant = spawn(&mut w, M::HILL_GIANT, c);
        w.mintrap(giant, 0, &mut Vec::new());
        *w.level.get_tile(c) == Tile::Moat && w.level.traps.is_empty()
    });
    assert!(flooded);
}

/// A boulder at (10,8), its trap at (12,8) under an orc, which rolls it
/// toward (18,8).
fn rolling_boulder(seed: u64) -> (SimulationWorld, ActorId, ItemId) {
    let mut w = seeded(seed);
    let boulder = drop_at(&mut w, at(10, 8), K::BOULDER);
    set_trap(&mut w, at(12, 8), TrapType::RollingBoulder);
    let trap = w.level.traps.get_mut(&at(12, 8)).unwrap();
    trap.launch = Some(at(10, 8));
    trap.vl = TrapVl::Launch2(at(18, 8));
    let orc = spawn(&mut w, M::HILL_ORC, at(12, 8));
    w.arena.actors[orc].hp = 500;
    w.vision_recalc();
    (w, orc, boulder)
}

fn roll(w: &mut SimulationWorld, orc: ActorId) -> Vec<String> {
    let mut events = Vec::new();
    w.mintrap(orc, 0, &mut events);
    said(&events)
}

// C: trap.c:3489-3501 launch_obj, do.c flooreffects
#[test]
fn a_rolling_boulder_fills_a_pit() {
    let (mut w, orc, boulder) = rolling_boulder(1);
    set_trap(&mut w, at(15, 8), TrapType::Pit);
    let lines = roll(&mut w, orc);
    assert!(
        lines.iter().any(|l| l == "The boulder fills a pit."),
        "{lines:?}"
    );
    assert!(!w.level.traps.contains_key(&at(15, 8)));
    assert!(w.arena.items.get(boulder).is_none(), "it is used up");
}

// C: trap.c:3509 launch_obj, do.c boulder_hits_pool
#[test]
fn a_rolling_boulder_goes_into_water() {
    for seed in 0..10 {
        let (mut w, orc, boulder) = rolling_boulder(seed);
        w.level.set_tile(at(15, 8), Tile::Pool);
        let lines = roll(&mut w, orc);
        let splash = "There is a large splash as the boulder ";
        let line = lines.iter().find(|l| l.starts_with(splash));
        let fills = line.expect("a splash").contains(" fills the ");
        let now = if fills { Tile::Room } else { Tile::Pool };
        assert_eq!(*w.level.get_tile(at(15, 8)), now, "{lines:?}");
        assert!(w.arena.items.get(boulder).is_none(), "{lines:?}");
    }
}

// C: trap.c:3437-3459 launch_obj: 7 times in 10 the mine goes off; `scatter`
// after it is card D2's and nothing of it is asserted
#[test]
fn a_rolling_boulder_sets_off_a_mine() {
    let line = "KAABLAMM!!!  The rolling boulder triggers a land mine.";
    let went_off = (0..20).any(|seed| {
        let (mut w, orc, _) = rolling_boulder(seed);
        set_trap(&mut w, at(15, 8), TrapType::Landmine);
        let lines = roll(&mut w, orc);
        lines.iter().any(|l| l == line) && !w.level.traps.contains_key(&at(15, 8))
    });
    assert!(went_off);
}

// C: zap.c:5054-5078 melt_ice, trap.c trap_ice_effects, mon.c minliquid. A bear
// trap or a mine there is made an object by `cnv_trap_obj`, card T4's stub
#[test]
fn ice_melting_takes_the_trap_and_drowns_who_it_held() {
    for typ in [TrapType::Pit, TrapType::SpikedPit, TrapType::Hole] {
        let mut w = room();
        let c = at(HERO.0 + 1, HERO.1);
        w.level.set_tile(c, Tile::Ice { was_moat: false });
        set_trap(&mut w, c, typ);
        let gnome = spawn(&mut w, M::GNOME, c);
        let mon = &mut w.arena.actors[gnome].mon;
        (mon.mtrapped, mon.mcanmove) = (true, false);
        let spot = ObjectTimerTarget::Spot(c);
        w.start_object_timer(spot, ObjectTimerKind::MeltIceAway, 1)
            .unwrap();
        let lines = said(&w.step_player_action(ActionAst::Wait));
        assert!(w.level.traps.is_empty(), "{typ:?}: {lines:?}");
        assert!(
            w.arena.actors.get(gnome).is_none_or(|a| a.hp == 0),
            "{typ:?}"
        );
        assert!(lines.iter().any(|l| l == "The gnome drowns."), "{lines:?}");
    }
}

/// The lit room with a cloud of poison gas east of the hero and a pick-axe in
/// her hand.
fn digger_beside_a_cloud() -> SimulationWorld {
    let mut w = room();
    let by = ItemLocation::CarriedBy(w.player_id);
    let tool = w
        .arena
        .spawn_item(create_item_record(K::PICK_AXE, by, Buc::Uncursed));
    w.set_uwep(Some(tool));
    let mut cloud = world_from_trace(&oracle::load("gas-poison")).level.regions[0].clone();
    let (x, y) = (HERO.0 as i16 + 1, HERO.1 as i16);
    let square = NhRect {
        lx: x,
        ly: y,
        hx: x,
        hy: y,
    };
    cloud.bounding_box = square;
    (cloud.rects, cloud.ttl, cloud.player_flags) = (vec![square], 1000, 0);
    w.level.regions.push(cloud);
    w.depth = 2;
    w
}

// C: dig.c digactualhole :800-827, region.c save_regions: she falls, the cloud
// stays with the level she left
#[test]
fn she_falls_through_her_hole_beside_a_cloud() {
    let mut w = digger_beside_a_cloud();
    let hero = w.player_id;
    for _ in 0..20 {
        w.arena.actors.retain(|id, _| id == hero);
        let pick = (w.invent().iter())
            .position(|i| Some(*i) == w.uwep())
            .unwrap();
        w.step_player_action(ActionAst::Apply(pick));
        w.step_player_action(ActionAst::Answer(Reply::Text(">".into())));
        if w.depth == 3 {
            break;
        }
    }
    assert_eq!((w.current_branch, w.depth), (BranchId::DungeonsOfDoom, 3));
    assert!(w.level.regions.is_empty());
    let left = w.stored_levels.iter().find(|(k, _)| k.1 == 2).unwrap();
    assert_eq!(left.1.level.regions.len(), 1);
}

/// The hero walks east into a trap of `typ` and struggles once.
fn caught(typ: TrapType) -> SimulationWorld {
    let mut w = room();
    set_trap(&mut w, at(HERO.0 + 1, HERO.1), typ);
    w.step_player_action(ActionAst::Move(Direction::East));
    assert!(w.plight.utrap > 0, "{typ:?}");
    w.step_player_action(ActionAst::Move(Direction::East));
    w
}

// C: trap.c trapeffect_bear_trap, hack.c trapmove: a saved game between two
// turns of a trap goes on as the game that was not saved
#[test]
fn a_game_saved_in_a_trap_goes_on_the_same() {
    for typ in [TrapType::BearTrap, TrapType::Pit, TrapType::Web] {
        let mut w = caught(typ);
        let saved = serde_json::to_string(&w).unwrap();
        let mut again: SimulationWorld = serde_json::from_str(&saved).unwrap();
        for _ in 0..12 {
            let a = said(&w.step_player_action(ActionAst::Move(Direction::East)));
            let b = said(&again.step_player_action(ActionAst::Move(Direction::East)));
            assert_eq!(a, b, "{typ:?}");
            assert_eq!(w.plight.utrap, again.plight.utrap, "{typ:?}");
            assert_eq!(w.hero_coord(), again.hero_coord(), "{typ:?}");
        }
    }
}

// C: trap.c:1061 floor_trigger names no web: flying keeps her off an arrow
// trap's plate, not out of a web
#[test]
fn a_flying_hero_is_caught_by_a_web_and_not_by_an_arrow_trap() {
    for (typ, held) in [(TrapType::Web, true), (TrapType::Arrow, false)] {
        let mut w = room();
        grant(&mut w, Prop::Flying);
        let c = at(HERO.0 + 1, HERO.1);
        set_trap(&mut w, c, typ);
        let lines = said(&w.step_player_action(ActionAst::Move(Direction::East)));
        assert_eq!(w.hero_coord(), c);
        assert_eq!(w.plight.utrap > 0, held, "{typ:?}: {lines:?}");
        if held {
            assert_eq!(w.plight.utraptype, UTrapType::Web);
        } else {
            assert!(w.arena.items_at_floor(c).is_empty(), "{lines:?}");
        }
    }
}
