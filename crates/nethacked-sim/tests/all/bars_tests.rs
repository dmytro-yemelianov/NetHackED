//! Y2: iron bars, which stop most and not all (C hack.c `test_move`, mon.c
//! `mfndpos`, monmove.c `postmov`, mhitm.c `engulf_target`, zap.c `bhit`,
//! mthrowu.c `m_throw`), and the door a blind hero feels for (lock.c `doclose`).

#[path = "support/one_hero.rs"]
#[allow(dead_code)]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::mon_types::{DoorTools, MMove};
use nethacked_sim::mturn::post::{SEEN, SPOTTED};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Direction, Tile};
use walk::{at, give, grant, room, spawn, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// `walk::room` with bars east of the hero.
fn barred() -> SimulationWorld {
    let mut w = room();
    w.level.set_tile(at(HERO.0 + 1, HERO.1), Tile::IronBars);
    w
}

// C: hack.c:1011-1036 test_move
#[test]
fn the_hero_does_not_pass_the_bars_unless_she_passes_walls() {
    let east = ActionAst::Move(Direction::East);
    let mut w = barred();
    let turn = w.scheduler.turn;
    assert!(lines(&w.step_player_action(east.clone())).is_empty());
    let here = at(HERO.0, HERO.1);
    assert_eq!((w.hero_coord(), w.scheduler.turn), (here, turn));

    w.plight.uinwater = true;
    w.rng = rand::SeedableRng::seed_from_u64(1); // no turbulence
    let said = lines(&w.step_player_action(east.clone()));
    assert_eq!(said[0], "There is an obstacle there.");

    let mut w = barred();
    grant(&mut w, Prop::PassesWalls);
    w.step_player_action(east);
    assert_eq!(w.hero_coord(), at(HERO.0 + 1, HERO.1));
}

// C: mon.c:2224 mfndpos; mondata.c passes_bars; monmove.c:1624 postmov
#[test]
fn some_monsters_squeeze_past_the_bars_and_some_eat_them() {
    let bars = at(12, 10);
    let from = at(11, 10);
    let may = |species, hard| {
        let mut w = room();
        w.level.set_tile(bars, Tile::IronBars);
        w.level.sq.entry(bars).or_default().nondiggable = hard;
        let mon = spawn(&mut w, species, from);
        let flag = w.mon_allowflags(mon);
        w.mfndpos(mon, flag).iter().any(|s| s.at == bars)
    };
    for (species, soft, hard) in [
        (M::JACKAL, false, false),
        (M::RUST_MONSTER, true, false),
        (M::ROCK_MOLE, true, true),
        (M::EARTH_ELEMENTAL, true, true),
    ] {
        let can = (may(species, false), may(species, true));
        assert_eq!(can, (soft, hard), "{species:?}");
    }
    for (species, hard, line, end) in [
        (M::RUST_MONSTER, false, "eats through", MMove::Done),
        (M::ROCK_MOLE, true, "passes between", MMove::Moved),
        (M::EARTH_ELEMENTAL, false, "crawls through", MMove::Moved),
    ] {
        let mut w = room();
        w.level.set_tile(bars, Tile::IronBars);
        w.level.sq.entry(bars).or_default().nondiggable = hard;
        let mon = spawn(&mut w, species, bars);
        w.vision_recalc();
        w.take_entered_stubs();
        let mut events = Vec::new();
        let r = w.postmov(
            mon,
            from,
            MMove::Moved,
            SEEN | SPOTTED,
            DoorTools::default(),
            &mut events,
        );
        assert_eq!(r, end, "{species:?}");
        let said = lines(&events);
        assert!(
            said[0].contains(line) && said[0].ends_with("the iron bars."),
            "{said:?}"
        );
        let left = *w.level.get_tile(w.arena.actors[mon].coord) == Tile::IronBars;
        assert_eq!(left, end != MMove::Done);
    }
}

// C: zap.c:3904 bhit; hack.c:1998 domove_fight_ironbars
#[test]
fn what_flies_or_strikes_at_bars_asks_them() {
    let mut w = barred();
    let pid = w.player_id;
    give(&mut w, pid, K::DAGGER);
    let said = lines(&w.step_player_action(ActionAst::Throw {
        item: 0,
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    }));
    assert!(said.iter().any(|t| t == "Clonk!"), "{said:?}");
    let club = give(&mut w, pid, K::MACE);
    w.set_uwep(Some(club));
    let bars = ActionAst::MeleeAttack(at(HERO.0 + 1, HERO.1));
    let said = lines(&w.step_player_action(bars));
    assert!(said.iter().any(|t| t == "Clonk!"), "{said:?}");
}

// C: lock.c:997-1015 doclose: to learn something of the square takes the turn
#[test]
fn a_blind_hero_feels_for_the_door_she_closes() {
    let mut w = room();
    w.hero.afflictions.transient.blinded = 100;
    let east = at(HERO.0 + 1, HERO.1);
    w.level.last_seen.remove(&east);
    for learns in [true, false] {
        let turn = w.scheduler.turn;
        let said = lines(&w.step_player_action(ActionAst::CloseDoor(east)));
        assert_eq!(said, ["You feel no door there."]);
        assert_eq!(w.scheduler.turn > turn, learns);
    }
}
