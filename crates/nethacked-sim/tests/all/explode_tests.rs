//! M5b R2: explosions (explode.c `explode`, `mon_explodes`), against C's
//! traces and C's lines.

use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::grammar::s_suffix;
use nethacked_sim::mdeath::XKILL_GIVEMSG;
use nethacked_sim::oracle::{self, replay_calls, CallOutcome, CallRet};
use nethacked_sim::{GameEvent, SimulationWorld};

#[path = "support/walk.rs"]
mod walk;

use walk::{at, room, spawn};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// C `MON_EXPLODE` (objclass.h:154): `MAXOCLASSES + 2`, 18 + 2.
const MON_EXPLODE: i32 = 20;

fn lines(events: &[GameEvent]) -> Vec<&str> {
    let mut out = Vec::new();
    for e in events {
        if let GameEvent::LogMessage { text } = e {
            out.push(text.as_str());
        }
    }
    out
}

/// The lit room of `walk`, seen.
fn lit_room() -> SimulationWorld {
    let mut w = room();
    w.vision_recalc();
    w
}

/// Every recorded `explode` of the `boom-*` traces agrees, or waits in a
/// stub of another lane. C's `svk.killer.name`, which `mon_explodes` set
/// for the monster it killed at the blast's centre, is read from that dead
/// monster.
#[test]
fn every_explode_of_the_boom_traces() {
    let stubs = ["burnarmor", "destroy_items", "erode_obj"];
    let mut calls = 0;
    for name in ["boom-gas", "boom-light", "boom-sphere"] {
        let t = oracle::load(name);
        let r = replay_calls(&t, "explode", |w, a| {
            let mut events = Vec::new();
            let c = at(a.int("x") as usize, a.int("y") as usize);
            let (kind, olet) = (a.int("type") as i32, a.int("olet") as i32);
            let killer = (olet == MON_EXPLODE && kind < 0)
                .then(|| {
                    w.arena
                        .actors
                        .iter()
                        .find(|(_, m)| m.coord == c && m.hp == 0)
                })
                .flatten()
                .map(|(_, m)| format!("{} explosion", s_suffix(&m.name)))
                .unwrap_or_default();
            let (dam, expltype) = (a.int("dam") as i32, a.int("expltype") as i32);
            w.explode_as(c, kind, dam, olet, expltype, &killer, &mut events);
            CallOutcome::new(CallRet::Void, events)
        });
        calls += r.calls;
        assert!(r.differed.is_empty(), "{name}: {}", r.summary());
        assert!(
            r.entered.keys().all(|k| stubs.contains(&k.as_str())),
            "{name}: {}",
            r.summary()
        );
    }
    assert!(calls > 0, "the boom traces record no explosion");
}

/// C `corpse_chance` (mon.c:3233): a gas spore the hero kills explodes
/// (explode.c:1019); the monsters beside it are caught (explode.c:508) and
/// die by her hand; one two squares off is not touched.
#[test]
fn a_gas_spore_kills_its_neighbours() {
    let mut w = lit_room();
    let spore = spawn(&mut w, M::GAS_SPORE, at(12, 10));
    let near = [at(11, 10), at(13, 11)].map(|c| spawn(&mut w, M::NEWT, c));
    let far = spawn(&mut w, M::NEWT, at(14, 10));
    for &m in near.iter().chain([&far]) {
        w.arena.actors[m].hp = 1;
    }
    let mut events = Vec::new();
    w.xkilled(spore, XKILL_GIVEMSG, &mut events);
    let said = lines(&events);
    assert!(said.contains(&"Boom!"), "{said:?}");
    let caught = "The newt is caught in the gas spore's explosion!";
    assert_eq!(said.iter().filter(|l| **l == caught).count(), 2, "{said:?}");
    assert!(near.iter().all(|&m| w.arena.actors[m].is_dead));
    assert!(!w.arena.actors[far].is_dead);
}

/// C `explode` (explode.c:452, 602): beside the spore she kills, the hero
/// hears "Boom!" and is caught in "the gas spore's explosion", as the
/// boom-gas trace says; its `d(4, 6)` comes off her hit points.
#[test]
fn the_hero_beside_a_spore_is_caught_in_its_explosion() {
    let mut w = lit_room();
    let hero = w.hero_coord();
    let spore = spawn(&mut w, M::GAS_SPORE, at(hero.x + 1, hero.y));
    let (pid, before) = (w.player_id, w.arena.actors[w.player_id].hp);
    let mut events = Vec::new();
    w.xkilled(spore, XKILL_GIVEMSG, &mut events);
    let said = lines(&events);
    let boom = said.iter().position(|l| *l == "Boom!");
    let caught = said
        .iter()
        .position(|l| *l == "You are caught in the gas spore's explosion!");
    assert!(boom.is_some() && caught > boom, "{said:?}");
    let lost = before - w.arena.actors[pid].hp;
    assert!((4..=24).contains(&lost), "{lost}");
}

/// C `explode` (explode.c:640-676): a blast that kills the hero after
/// "You are caught" is "It is fatal."; she dies of "a gas spore's
/// explosion" (`KILLED_BY_AN`).
#[test]
fn a_spore_kills_the_hero_beside_it() {
    let mut w = lit_room();
    let hero = w.hero_coord();
    let spore = spawn(&mut w, M::GAS_SPORE, at(hero.x, hero.y + 1));
    let pid = w.player_id;
    w.arena.actors[pid].hp = 1;
    w.hero.base_hp = 1;
    let mut events = Vec::new();
    w.xkilled(spore, XKILL_GIVEMSG, &mut events);
    let said = lines(&events);
    let caught = said
        .iter()
        .position(|l| *l == "You are caught in the gas spore's explosion!");
    assert_eq!(
        said.get(caught.unwrap_or(0) + 1),
        Some(&"It is fatal."),
        "{said:?}"
    );
    let end = w.ending.game.as_ref().expect("she died");
    assert_eq!(
        end.killer,
        nethacked_sim::Killer::an("gas spore's explosion")
    );
}

/// C `explode` (explode.c:557): a blast the hero set off kills with
/// `xkilled`, so a newt the spore's blast kills gives her its experience,
/// exper.c `experience`: 1 for a level 0 newt of armor class 8 and speed 6
/// with a bite of 1d3.
#[test]
fn the_hero_gets_the_experience_of_a_spore_she_killed() {
    let mut alone = lit_room();
    let spore = spawn(&mut alone, M::GAS_SPORE, at(12, 10));
    let mut beside = alone.clone();
    let newt = spawn(&mut beside, M::NEWT, at(11, 10));
    (
        beside.arena.actors[newt].hp,
        beside.arena.actors[newt].level,
    ) = (1, 0);
    let mut events = Vec::new();
    alone.xkilled(spore, XKILL_GIVEMSG, &mut events);
    beside.xkilled(spore, XKILL_GIVEMSG, &mut events);
    assert!(beside.arena.actors[newt].is_dead);
    assert_eq!(beside.progress.exp, alone.progress.exp + 1);
    assert!(lines(&events).contains(&"You kill the newt!"));
}

/// C `explmu` (mhitu.c:1623): a yellow light's blast of light blinds the
/// hero, "You are blinded by a blast of light!", for the `d(10, 20)` it
/// draws, and the light dies.
#[test]
fn a_yellow_light_blinds() {
    let mut w = lit_room();
    let hero = w.hero_coord();
    let light = spawn(&mut w, M::YELLOW_LIGHT, at(hero.x + 1, hero.y));
    let mut events = Vec::new();
    w.mattacku(light, &mut events);
    let said = lines(&events);
    assert!(said.contains(&"The yellow light explodes!"), "{said:?}");
    assert!(
        said.contains(&"You are blinded by a blast of light!"),
        "{said:?}"
    );
    assert!(w.blind());
    assert!(w.arena.actors[light].is_dead);
}

/// C `explode` (explode.c:573-576): when a monster's fire blast burns a paper
/// golem away, the blast's own `adtyp` is AD_RBRE for every later square and
/// for the hero: a cold-resistant monster takes no double damage, and a hero
/// it kills dies, not burns.
#[test]
fn a_golem_burned_away_turns_the_rest_of_the_blast_into_no_fire() {
    let mut w = lit_room();
    let (x, y) = (walk::HERO.0, walk::HERO.1 - 1);
    let golem = spawn(&mut w, M::PAPER_GOLEM, at(x - 1, y - 1));
    let cub = spawn(&mut w, M::WINTER_WOLF_CUB, at(x + 1, y));
    w.arena.actors[golem].hp = 1;
    w.arena.actors[cub].hp = 100;
    let pid = w.player_id;
    w.arena.actors[pid].hp = 1;
    w.hero.base_hp = 1;
    w.attack.mon_moving = true;
    let mut events = Vec::new();
    let fiery = nethacked_data::attack_tables::EXPL_FIERY;
    let killer = "flaming sphere's explosion";
    w.explode_as(at(x, y), -21, 20, MON_EXPLODE, fiery, killer, &mut events);
    assert!(w.arena.actors[golem].is_dead, "{:?}", lines(&events));
    // 20, or 10 when it resists, never doubled
    let lost = 100 - w.arena.actors[cub].hp;
    assert!(lost == 20 || lost == 10, "{lost}");
    let end = w.ending.game.as_ref().expect("she died");
    assert_eq!(end.how, nethacked_sim::EndHow::Died);
}
