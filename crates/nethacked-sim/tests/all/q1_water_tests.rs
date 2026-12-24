//! Q1: what C asks of a hero under water (`Underwater`) all over the
//! engine, and the sounds of fountains and sinks.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{Futile, Locale, Messages};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Direction, DoorState, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use walk::{at, drop_at, grant, room, spawn, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    let said = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    });
    said.collect()
}

/// The hero of [`room`] under the water of a pool of five squares by three.
fn submerged() -> SimulationWorld {
    let mut w = room();
    for x in HERO.0 - 2..=HERO.0 + 2 {
        for y in HERO.1 - 1..=HERO.1 + 1 {
            w.level.set_tile(at(x, y), Tile::Pool);
        }
    }
    w.plight.uinwater = true;
    w
}

/// vision.c:589: only the squares around her that are water too.
#[test]
fn she_sees_the_water_next_to_her_only() {
    let mut w = submerged();
    w.level.set_tile(at(HERO.0 + 1, HERO.1 + 1), Tile::Room);
    let view = w.view_from_here();
    assert_eq!(view.cansee.iter().count(), 8);
    assert!(!view.couldsee.contains(at(HERO.0 + 2, HERO.1)));
    assert!(!view.cansee.contains(at(HERO.0 + 1, HERO.1 + 1)));
}

/// vision.h:45: no monster sees her.
#[test]
fn no_monster_sees_her() {
    let mut w = submerged();
    let mon = spawn(&mut w, M::SOLDIER_ANT, at(HERO.0 + 1, HERO.1));
    assert!(!w.m_canseeu(mon));
    w.plight.uinwater = false;
    assert!(w.m_canseeu(mon));
}

/// monmove.c:2220: a monster takes her for one square off, with no draw
/// for a lucky guess.
#[test]
fn a_monster_looks_for_her_one_square_off() {
    let mut elsewhere = 0;
    for seed in 0..40 {
        let mut w = submerged();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        // of the squares she sees, all water, only a ghost takes one for hers
        let mon = spawn(&mut w, M::GHOST, at(HERO.0 + 2, HERO.1));
        (w.arena.actors[mon].mon.mux, w.arena.actors[mon].mon.muy) = (1, 1);
        w.set_apparxy(mon);
        let m = &w.arena.actors[mon].mon;
        let (dx, dy) = (m.mux as i32 - HERO.0 as i32, m.muy as i32 - HERO.1 as i32);
        assert!(dx.abs() <= 1 && dy.abs() <= 1);
        elsewhere += u32::from((dx, dy) != (0, 0));
    }
    assert!(elsewhere > 20, "{elsewhere}");
}

/// sounds.c:1276.
#[test]
fn her_speech_is_unintelligible() {
    let mut w = submerged();
    let said = lines(&w.step_player_action(ActionAst::Chat(Direction::East)));
    assert_eq!(said[0], "Your speech is unintelligible underwater.");
}

/// hack.c:2258-2296: out of the water she tells nothing apart, not even a
/// boulder; in it is only water. hack.c:2319: harmless is what is solid.
#[test]
fn she_attacks_nothing_out_of_the_water() {
    let mut w = submerged();
    w.rng = rand::SeedableRng::seed_from_u64(1); // no turbulence
    let to = at(HERO.0 + 1, HERO.1);
    w.level.set_tile(to, Tile::Room);
    drop_at(&mut w, to, nethacked_data::ItemKindId::BOULDER);
    let said = lines(&w.step_player_action(ActionAst::MeleeAttack(to)));
    assert_eq!(said[0], "You attack nothing.");

    let door = |state| Tile::Door {
        state,
        trapped: false,
    };
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    for (tile, line) in [
        (door(DoorState::Open), "You attack nothing."),
        (door(DoorState::Closed), "You harmlessly attack nothing."),
        (Tile::Stone, "You harmlessly attack nothing."),
        (fountain, "You harmlessly attack nothing."),
    ] {
        let mut w = submerged();
        w.rng = rand::SeedableRng::seed_from_u64(1); // no turbulence
        w.level.set_tile(to, tile.clone());
        let said = lines(&w.step_player_action(ActionAst::MeleeAttack(to)));
        assert_eq!(said[0], line, "{tile:?}");
    }
}

/// hack.c:2292, 2319: an air bubble is not solid.
#[test]
fn an_air_bubble_is_attacked_without_harmlessly() {
    let line = |locale| Messages::attack_empty(Futile::AirBubble, locale);
    assert_eq!(line(Locale::En), "You attack an air bubble.");
    assert_eq!(line(Locale::Uk), "Ви атакуєте бульбашку повітря.");
}

/// hack.c:1083: a closed door is an obstacle.
#[test]
fn a_door_is_an_obstacle() {
    let mut w = submerged();
    let closed = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(at(HERO.0 + 1, HERO.1), closed);
    w.rng = rand::SeedableRng::seed_from_u64(1); // no turbulence
    let said = lines(&w.step_player_action(ActionAst::Move(Direction::East)));
    assert_eq!(said, ["There is an obstacle there."]);
}

/// mon.c:4746: an eel in her sight does not hide.
#[test]
fn an_eel_she_sees_does_not_hide() {
    let mut w = submerged();
    let eel = spawn(&mut w, M::GIANT_EEL, at(HERO.0 + 1, HERO.1));
    assert!(!w.hideunder(eel, &mut Vec::new()));
    w.plight.uinwater = false;
    assert!(w.hideunder(eel, &mut Vec::new()));
}

/// makemon.c:1578: what comes at random comes in the water.
#[test]
fn critters_come_in_the_water() {
    let mut w = submerged();
    w.create_critters(4, None, &mut Vec::new());
    let hero = w.player_id;
    let made = w.arena.actors.iter().filter(|(id, _)| *id != hero);
    let wet: Vec<bool> = made
        .map(|(_, m)| w.level.get_tile(m.coord).is_pool())
        .collect();
    assert!(!wet.is_empty() && wet.iter().all(|&w| w), "{wet:?}");
}

/// The sounds of `turns` turns.
fn sounds(w: &mut SimulationWorld, turns: u32) -> Vec<String> {
    let mut events = Vec::new();
    for _ in 0..turns {
        w.dosounds(&mut events);
    }
    lines(&events)
}

/// sounds.c:211-222, and none under water (:208).
#[test]
fn fountains_and_sinks_are_heard() {
    let mut w = room();
    assert!(sounds(&mut w, 3000).is_empty());
    (w.level.flags.nfountains, w.level.flags.nsinks) = (1, 1);
    let heard = sounds(&mut w, 6000);
    for line in [
        "You hear bubbling water.",
        "You hear water falling on coins.",
        "You hear the splashing of a naiad.",
        "You hear a slow drip.",
        "You hear a gurgling noise.",
    ] {
        assert!(heard.iter().any(|h| h == line), "{line}: {heard:?}");
    }
    w.plight.uinwater = true;
    assert!(sounds(&mut w, 3000).is_empty());
}

/// hack.c:1154-1169: a load over 600 does not pass between two rocks.
#[test]
fn a_heavy_pack_does_not_squeeze_through() {
    let mut w = room();
    let (x, y) = HERO;
    w.level.set_tile(at(x + 1, y), Tile::Stone);
    w.level.set_tile(at(x, y + 1), Tile::Stone);
    let hero = w.player_id;
    let iron = walk::give(&mut w, hero, nethacked_data::ItemKindId::LOADSTONE);
    w.arena.items[iron].weight = 700;
    let said = lines(&w.step_player_action(ActionAst::Move(Direction::SouthEast)));
    assert_eq!(said, ["You are carrying too much to get through."]);
    assert_eq!(w.hero_coord(), at(x, y));
    w.arena.items.remove(iron);
    w.step_player_action(ActionAst::Move(Direction::SouthEast));
    assert_eq!(w.hero_coord(), at(x + 1, y + 1));
}

/// A blind hero feels the door she walks into (hack.c:1067).
#[test]
fn a_blind_hero_feels_the_door() {
    let mut w = room();
    grant(&mut w, Prop::Blinded);
    let to = at(HERO.0 + 1, HERO.1);
    let locked = Tile::Door {
        state: DoorState::Locked,
        trapped: false,
    };
    w.level.set_tile(to, locked);
    w.level.memory.remove(&to);
    w.step_player_action(ActionAst::Move(Direction::East));
    assert!(w.level.memory.contains_key(&to));
}

/// apply.c use_lamp, use_candelabrum: nothing is lit under water.
#[test]
fn nothing_burns_under_water() {
    for (kind, line) in [
        (K::OIL_LAMP, "This is not a diving lamp."),
        (K::WAX_CANDLE, "Sorry, fire and water don't mix."),
        (
            K::CANDELABRUM_OF_INVOCATION,
            "You cannot make fire under water.",
        ),
    ] {
        let mut w = submerged();
        let hero = w.player_id;
        let lamp = walk::give(&mut w, hero, kind);
        w.arena.items[lamp].enchantment = i8::from(kind == K::CANDELABRUM_OF_INVOCATION) * 7;
        let said = w.step_player_action(ActionAst::Apply(0));
        let is_line = |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text == line);
        assert!(said.iter().any(is_line), "{said:?}");
        assert!(!w.arena.items[lamp].obj.lamplit);
    }
}
