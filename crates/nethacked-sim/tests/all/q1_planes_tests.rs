//! M6c Q1: what the Planes of Air and Water change in the rules that other levels share.

use nethacked_arena::DLevel;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::Locale;
use nethacked_sim::mtrap::mintrapflags::FORCETRAP;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{
    Alignment, BranchId, Buc, Coord, Direction, MountState, RingHand, Tile, TrapType,
};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, grant, put_hero, room, set_trap, spawn, HERO};

const WATER: usize = 2;
const AIR: usize = 4;
const EAST: Coord = Coord::new_unchecked(HERO.0 + 1, HERO.1);

/// The hero alone on a plane of nothing but `tile`.
fn plane(plane: usize, tile: Tile) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    let level = |dlevel| DLevel { dnum: 7, dlevel };
    let top = &mut w.dungeon.topology;
    (top.water_level, top.air_level) = (level(2), level(4));
    (w.current_branch, w.depth) = (BranchId::ElementalPlanes, plane);
    for x in 1..80 {
        for y in 0..21 {
            w.level.set_tile(at(x, y), tile.clone());
        }
    }
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
    w.vision_recalc();
    w
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

fn has(said: &[String], line: &str) {
    assert!(said.iter().any(|l| l == line), "{line:?} in {said:?}");
}

// C: trap.c float_up, float_down; do.c dodown; engrave.c can_reach_floor
#[test]
fn a_ring_of_levitation_steers_in_the_air_and_lifts_in_a_bubble() {
    for (level, up, held, down) in [
        (
            AIR,
            "You gain control over your movements.",
            "You are floating in the air.",
            "You begin to tumble in place.",
        ),
        (
            WATER,
            "You start to float in the air!",
            "You are floating in a bubble of air.",
            "You feel heavier.",
        ),
    ] {
        let mut w = plane(level, Tile::Air);
        let pid = w.player_id;
        give(&mut w, pid, K::RIN_LEVITATION);
        let hand = Some(RingHand::Left);
        has(&act(&mut w, ActionAst::PutOn { item: 0, hand }), up);
        assert!(w.levitation() && w.can_reach_floor(false));
        has(&act(&mut w, ActionAst::Descend), held);
        has(&act(&mut w, ActionAst::Remove(0)), down);
    }
}

// C: youprop.h Wwalking; mon.c m_poisongas_ok
#[test]
fn nothing_is_above_the_water_of_its_plane() {
    let mut w = plane(WATER, Tile::Water);
    grant(&mut w, Prop::Wwalking);
    assert!(!w.wwalking());
    let ant = spawn(&mut w, M::GIANT_ANT, EAST);
    let there = format!("{:?}", w.m_poisongas_ok(ant));
    w.depth = AIR;
    assert!(w.wwalking());
    let here = format!("{:?}", w.m_poisongas_ok(ant));
    assert_ne!(there, here, "an ant breathes no gas under water");
}

// C: zap.c dobuzz: the flag `fireball` is set once, so the blast still comes, off the map
#[test]
fn a_ray_leaves_the_plane_of_air() {
    for (kind, name, booms) in [(1, "bolt of fire", 0), (11, "fireball", 1)] {
        let mut w = plane(AIR, Tile::Air);
        let mut events = Vec::new();
        put_hero(&mut w, at(HERO.0, 2));
        w.vision_recalc();
        w.buzz(kind, 6, at(HERO.0, 2), 0, -1, &mut events);
        let said = lines(&events);
        has(&said, &format!("The {name} vanishes into the aether!"));
        let boom = said.iter().filter(|l| *l == "Boom!").count();
        assert_eq!(boom, booms, "{said:?}");
    }
}

// C: zap.c zap_over_floor
#[test]
fn fire_boils_some_water_and_makes_no_steam() {
    let mut w = plane(WATER, Tile::Air);
    w.level.set_tile(EAST, Tile::Water);
    let mut events = Vec::new();
    w.buzz(1, 6, w.hero_coord(), 1, 0, &mut events);
    has(&lines(&events), "Some water boils.");
    assert!(w.level.regions.is_empty());
    assert_eq!(*w.level.get_tile(EAST), Tile::Water);
}

// C: hack.c pooleffects
#[test]
fn she_pops_out_of_the_water_into_a_bubble() {
    let mut w = plane(WATER, Tile::Water);
    w.level.set_tile(EAST, Tile::Air);
    grant(&mut w, Prop::MagicalBreathing);
    w.plight.uinwater = true;
    w.vision_recalc();
    let said = act(&mut w, ActionAst::Move(Direction::East));
    // the currents can turn her aside, but there is only one bubble
    if w.hero_coord() == EAST {
        has(&said, "You pop into an air bubble.");
        assert!(!w.plight.uinwater);
    } else {
        assert!(w.plight.uinwater, "{said:?}");
    }
}

// C: trap.c blow_up_landmine
#[test]
fn a_land_mine_leaves_no_pit_in_the_air() {
    let mut w = plane(AIR, Tile::Air);
    set_trap(&mut w, EAST, TrapType::Landmine);
    let mut events = Vec::new();
    // two of three do not set it off
    for _ in 0..40 {
        let giant = spawn(&mut w, M::STONE_GIANT, EAST);
        w.mintrap(giant, FORCETRAP, &mut events);
        w.arena.actors.remove(giant);
    }
    assert!(w.level.traps.is_empty(), "{:?}", w.level.traps);
}

// C: vision.c do_clear_area; detect.c detecting
#[test]
fn a_bell_opens_through_the_clouds() {
    let mut w = plane(AIR, Tile::Cloud);
    let chest = drop_at(&mut w, at(HERO.0 + 4, HERO.1), K::CHEST);
    w.arena.items[chest].locked = true;
    let pid = w.player_id;
    let bell = give(&mut w, pid, K::BELL_OF_OPENING);
    w.arena.items[bell].enchantment = 3;
    w.arena.items[bell].buc = Buc::Blessed;
    act(&mut w, ActionAst::Apply(0));
    assert!(!w.arena.items[chest].locked);
}

// C: mon.c minliquid_core
#[test]
fn a_wall_of_water_drowns_who_flies() {
    let mut w = plane(1, Tile::Room); // no plane: one bat in a wall of water
    w.level.set_tile(EAST, Tile::Water);
    let bat = spawn(&mut w, M::BAT, EAST);
    w.arena.actors[bat].is_peaceful = true;
    let said: Vec<_> = (0..3)
        .flat_map(|_| act(&mut w, ActionAst::Search))
        .collect();
    has(&said, "The bat drowns.");
    assert!(!w.arena.actors.contains_key(bat));
}

// C: mon.c minliquid_core
#[test]
fn a_flying_rider_keeps_her_steed_out_of_the_water() {
    let mut w = plane(1, Tile::Pool);
    grant(&mut w, Prop::Flying);
    let pony = spawn(&mut w, M::PONY, at(HERO.0, HERO.1));
    w.arena.actors[pony].is_tame = true;
    w.hero.mount = Some(MountState {
        steed_id: pony,
        saddle_equipped: true,
    });
    for _ in 0..3 {
        act(&mut w, ActionAst::Wait);
    }
    assert!(w.arena.actors.contains_key(pony));
}

// every line of the planes has its Ukrainian text
#[test]
fn a_ukrainian_hero_floats_in_no_english() {
    let mut w = plane(WATER, Tile::Air);
    w.locale = Locale::Uk;
    let pid = w.player_id;
    give(&mut w, pid, K::RIN_LEVITATION);
    let hand = Some(RingHand::Left);
    let mut said = act(&mut w, ActionAst::PutOn { item: 0, hand });
    said.extend(act(&mut w, ActionAst::Descend));
    said.extend(act(&mut w, ActionAst::Remove(0)));
    assert!(said.len() >= 3);
    for line in said {
        assert!(!line.contains("You"), "{line}");
    }
}

// C: pager.c lookat, waterbody_name
#[test]
fn the_far_look_names_water_clouds_and_the_high_altars() {
    let far = at(HERO.0 + 5, HERO.1);
    let look = |w: &mut SimulationWorld, tile: &Tile, c: Coord| {
        w.level.set_tile(c, tile.clone());
        [Locale::En, Locale::Uk].map(|locale| {
            w.locale = locale;
            w.terrain_lookat(c)
        })
    };
    let mut w = plane(0, Tile::Room);
    for (tile, en, uk) in [
        (Tile::Pool, "pool of water", "ставок з водою"),
        (Tile::Moat, "moat", "рів"),
        (Tile::Water, "wall of water", "стіна води"),
        (Tile::Lava, "molten lava", "розплавлена лава"),
        (Tile::LavaWall, "wall of lava", "стіна лави"),
        (Tile::Cloud, "fog/vapor cloud", "хмара туману чи пари"),
    ] {
        assert_eq!(look(&mut w, &tile, far), [en, uk]);
    }
    let here = w.u_uz();
    w.dungeon.topology.medusa_level = here;
    assert_eq!(
        look(&mut w, &Tile::Moat, far),
        ["shallow sea", "мілке море"]
    );
    w.dungeon.topology.medusa_level = DLevel::default();
    w.dungeon.topology.juiblex_level = here;
    assert_eq!(look(&mut w, &Tile::Moat, far), ["swamp", "болото"]);

    let mut w = plane(WATER, Tile::Water);
    assert_eq!(
        look(&mut w, &Tile::Water, far),
        ["limitless water", "безмежна вода"]
    );
    let mut w = plane(AIR, Tile::Air);
    assert_eq!(
        look(&mut w, &Tile::Cloud, far),
        ["cloudy area", "хмарна місцина"]
    );

    let high = Tile::Altar {
        align: Alignment::Lawful,
        sanctum: true,
        shrine: true,
    };
    let known = ["lawful high altar", "праведний високий вівтар"];
    assert_eq!(look(&mut w, &high, far), known);
    w.dungeon.topology.astral_level = w.dungeon.topology.air_level;
    let aligned = ["aligned high altar", "високий вівтар якогось світогляду"];
    assert_eq!(look(&mut w, &high, far), aligned);
    assert_eq!(look(&mut w, &high, EAST), known);
}
