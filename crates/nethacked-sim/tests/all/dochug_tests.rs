//! M5a T2: the turn of a monster (C monmove.c `dochugw`, `dochug`,
//! `distfleeck`, `disturb`, `monflee`; mon.c `minliquid`, `m_respond`).

#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::mgear::NEED_WEAPON;
use nethacked_sim::oracle::{replay_turns, DiffKind, Draw, Trace, TraceEvent, TurnDiff};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Coord, Tile};
use walk::{at, drop_at, give, put_hero, room, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn draw(func: &str, arg: i64, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    }
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn attacked(events: &[GameEvent]) -> bool {
    let blow = |e: &GameEvent| {
        matches!(
            e,
            GameEvent::AttackLanded { .. } | GameEvent::AttackMissed { .. }
        )
    };
    events.iter().any(blow)
}

/// Its turn, and what it said.
fn chug(w: &mut SimulationWorld, mon: ActorId) -> Vec<GameEvent> {
    let mut events = Vec::new();
    w.dochugw(mon, true, &mut events);
    events
}

/// Next to the hero, east of her.
fn beside() -> Coord {
    at(HERO.0 + 1, HERO.1)
}

// C: monmove.c:690-760
#[test]
fn the_draws_of_a_turn_come_in_c_order() {
    // confusion rn2(50), stun rn2(10), flight by teleport rn2(40), courage
    // rn2(25), then distfleeck's rn2(5)
    let mut w = room();
    let newt = spawn(&mut w, M::NEWT, at(8, 8));
    let m = &mut w.arena.actors[newt];
    (m.mon.mconf, m.mon.mstun, m.is_fleeing) = (true, true, true);
    let first = [
        draw("rn2", 50, 1),
        draw("rn2", 10, 1),
        draw("rn2", 40, 1),
        draw("rn2", 25, 1),
        draw("rn2", 5, 1),
    ];
    w.attach_open_tape(first.to_vec());
    chug(&mut w, newt);
    assert_eq!(w.tape_left(), 0);
    let m = &w.arena.actors[newt];
    assert!(m.mon.mconf && m.mon.mstun && m.is_fleeing);
}

// C: monmove.c:757-760
#[test]
fn a_fleeing_one_regains_its_courage() {
    let mut w = room();
    let newt = spawn(&mut w, M::NEWT, at(8, 8));
    w.arena.actors[newt].is_fleeing = true;
    w.attach_open_tape(vec![draw("rn2", 40, 1), draw("rn2", 25, 0)]);
    chug(&mut w, newt);
    assert!(!w.arena.actors[newt].is_fleeing);
    // a timed flight runs out instead: no rn2(25)
    let mut w = room();
    let newt = spawn(&mut w, M::NEWT, at(8, 8));
    let m = &mut w.arena.actors[newt];
    (m.is_fleeing, m.mon.mfleetim) = (true, 3);
    w.attach_open_tape(vec![draw("rn2", 40, 1), draw("rn2", 5, 1)]);
    chug(&mut w, newt);
    assert!(w.arena.actors[newt].is_fleeing);
    assert_eq!(w.tape_left(), 0);
}

// C: monmove.c:745-759 (dochug)
#[test]
fn a_fleeing_one_that_cannot_teleport_draws_the_chance_all_the_same() {
    // `mflee && !rn2(40)` comes before `can_teleport`, `noteleport_level`
    // and the courage rn2(25): a newt, and a nymph on a level that holds her
    for (species, no_teleport) in [(M::NEWT, false), (M::WOOD_NYMPH, true)] {
        let mut w = room();
        w.level.no_teleport = no_teleport;
        let mon = spawn(&mut w, species, at(8, 8));
        w.arena.actors[mon].is_fleeing = true;
        w.attach_open_tape(vec![draw("rn2", 40, 0), draw("rn2", 25, 1)]);
        let from = w.arena.actors[mon].coord;
        chug(&mut w, mon);
        assert_eq!(w.tape_left(), 0);
        assert!(w.arena.actors[mon].is_fleeing);
        assert!(w.arena.actors[mon].coord.chebyshev_distance(from) <= 1);
    }
}

// C: monmove.c:327-358
#[test]
fn a_sleeping_monster_behind_the_wall_sleeps_on() {
    let mut w = room();
    for y in 5..=15 {
        w.level
            .set_tile(at(15, y), Tile::Wall { horizontal: false });
    }
    let newt = spawn(&mut w, M::NEWT, at(12, 10));
    w.arena.actors[newt].mon.msleeping = true;
    w.attach_tape(Vec::new());
    chug(&mut w, newt);
    assert!(w.arena.actors[newt].mon.msleeping);
    // in sight but farther than ten squares: no draw either
    let mut w = room();
    put_hero(&mut w, at(28, 10));
    let newt = spawn(&mut w, M::NEWT, at(6, 10));
    w.arena.actors[newt].mon.msleeping = true;
    w.attach_tape(Vec::new());
    chug(&mut w, newt);
    assert!(w.arena.actors[newt].mon.msleeping);
    // in sight and near: rn2(7) wakes it; a dog wakes without one
    let mut w = room();
    let newt = spawn(&mut w, M::NEWT, at(16, 10));
    w.arena.actors[newt].mon.msleeping = true;
    w.attach_open_tape(vec![draw("rn2", 7, 0)]);
    chug(&mut w, newt);
    assert!(!w.arena.actors[newt].mon.msleeping);
    let jackal = spawn(&mut w, M::JACKAL, at(16, 12));
    w.arena.actors[jackal].mon.msleeping = true;
    w.attach_open_tape(vec![draw("rn2", 5, 1)]);
    chug(&mut w, jackal);
    assert!(!w.arena.actors[jackal].mon.msleeping);
}

// C: monmove.c:533-567, 897-901, 942-948
#[test]
fn a_scared_monster_in_a_corner_attacks() {
    let mut w = room();
    put_hero(&mut w, at(6, 6));
    drop_at(&mut w, at(6, 6), K::SCR_SCARE_MONSTER);
    w.level.set_tile(at(6, 5), Tile::Stone);
    w.level.set_tile(at(5, 6), Tile::Stone);
    let jackal = spawn(&mut w, M::JACKAL, at(5, 5));
    // distfleeck: rn2(5), rn2(7) for the long flight, rnd(10)
    let first = [draw("rn2", 5, 1), draw("rn2", 7, 1), draw("rnd", 10, 4)];
    w.attach_open_tape(first.to_vec());
    let events = chug(&mut w, jackal);
    assert_eq!(w.tape_left(), 0);
    let m = &w.arena.actors[jackal];
    assert!(m.is_fleeing);
    assert_eq!(m.mon.mfleetim, 4);
    assert_eq!(m.coord, at(5, 5), "nowhere to go");
    assert!(attacked(&events), "it strikes in its panic");
    // with a way out it runs and does not strike
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    drop_at(&mut w, at(10, 10), K::SCR_SCARE_MONSTER);
    let jackal = spawn(&mut w, M::JACKAL, at(11, 10));
    let events = chug(&mut w, jackal);
    assert!(!attacked(&events));
}

// C: monmove.c:462-530
#[test]
fn flight_adds_up_and_says_so_once() {
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, beside());
    let mut events = Vec::new();
    w.monflee(jackal, 1, false, true, &mut events);
    assert_eq!(lines(&events), ["The jackal turns to flee."]);
    // a flight of one turn lasts two, then they add up to 127
    assert_eq!(w.arena.actors[jackal].mon.mfleetim, 2);
    w.monflee(jackal, 200, false, true, &mut events);
    assert_eq!(w.arena.actors[jackal].mon.mfleetim, 127);
    assert_eq!(lines(&events).len(), 1);
    // first: an old flight is not made longer; an endless one stays endless
    let m = &mut w.arena.actors[jackal];
    m.mon.mfleetim = 5;
    w.monflee(jackal, 10, true, true, &mut events);
    assert_eq!(w.arena.actors[jackal].mon.mfleetim, 5);
    w.arena.actors[jackal].mon.mfleetim = 0;
    w.monflee(jackal, 10, false, false, &mut events);
    assert_eq!(w.arena.actors[jackal].mon.mfleetim, 0);
    // a frozen one flinches
    let newt = spawn(&mut w, M::NEWT, at(HERO.0, HERO.1 + 1));
    w.arena.actors[newt].mon.mcanmove = false;
    let mut events = Vec::new();
    w.monflee(newt, 3, false, true, &mut events);
    assert_eq!(lines(&events), ["The immobile newt seems to flinch."]);
}

// C: monmove.c:833-851
#[test]
fn an_orc_draws_its_weapon_before_it_strikes() {
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, beside());
    let dagger = give(&mut w, orc, K::ORCISH_DAGGER);
    w.arena.actors[orc].mon.weapon_check = NEED_WEAPON;
    let events = chug(&mut w, orc);
    assert_eq!(w.arena.actors[orc].mon.mw, Some(dagger));
    assert!(!attacked(&events), "wielding was its move");
    // the next turn it strikes
    let events = chug(&mut w, orc);
    assert!(attacked(&events));
}

// C: mhitu.c:491 (range2, foundyou), monmove.c:2198 set_apparxy
#[test]
fn an_invisible_hero_is_struck_at_in_the_wrong_square() {
    let mut w = room();
    let jackal = spawn(&mut w, M::JACKAL, beside());
    // it takes her to be on the square north of her
    let m = &mut w.arena.actors[jackal];
    (m.mon.mux, m.mon.muy) = (HERO.0 as i16, HERO.1 as i16 - 1);
    let hp = w.arena.actors[w.player_id].hp;
    let mut events = Vec::new();
    w.mattacku(jackal, &mut events);
    assert!(!attacked(&events));
    assert_eq!(w.arena.actors[w.player_id].hp, hp);
    // where it finds her, it strikes
    let m = &mut w.arena.actors[jackal];
    (m.mon.mux, m.mon.muy) = (HERO.0 as i16, HERO.1 as i16);
    let mut events = Vec::new();
    w.mattacku(jackal, &mut events);
    assert!(attacked(&events));
}

// C: mon.c:984-990, potion.c:2873
#[test]
fn a_gremlin_divides_in_water() {
    let mut w = room();
    put_hero(&mut w, at(28, 14));
    w.level.set_tile(at(6, 6), Tile::Pool { frozen: false });
    let gremlin = spawn(&mut w, M::GREMLIN, at(6, 6));
    let m = &mut w.arena.actors[gremlin];
    (m.hp, m.max_hp, m.movement) = (12, 12, 12);
    w.attach_open_tape(vec![draw("rn2", 3, 1)]);
    w.step_player_action(ActionAst::Wait);
    let gremlins: Vec<_> = w
        .fmon()
        .into_iter()
        .filter(|id| w.arena.actors[*id].species == w.arena.actors[gremlin].species)
        .collect();
    assert_eq!(gremlins.len(), 2);
    let hp: u32 = gremlins.iter().map(|id| w.arena.actors[*id].max_hp).sum();
    assert_eq!(hp, 12, "the maximum is shared");
    assert_eq!(w.arena.actors[gremlin].max_hp, 6);
}

// C: mon.c:4089-4131
#[test]
fn a_shrieker_shrieks_next_to_the_hero() {
    let mut w = room();
    let shrieker = spawn(&mut w, M::SHRIEKER, beside());
    w.attach_open_tape(vec![draw("rn2", 10, 1)]);
    let events = chug(&mut w, shrieker);
    assert_eq!(lines(&events)[0], "The shrieker shrieks.");
    assert_eq!(w.tape_left(), 0);
    // two squares away it does not
    let mut w = room();
    let shrieker = spawn(&mut w, M::SHRIEKER, at(HERO.0 + 2, HERO.1));
    let events = chug(&mut w, shrieker);
    assert!(lines(&events).iter().all(|l| !l.contains("shrieks")));
}

// C: monmove.c:204-238
#[test]
fn a_threat_in_view_stops_the_search() {
    let mut w = room();
    w.step_player_action(ActionAst::Search);
    w.moveloop.occupation = Some(nethacked_sim::occupation::Occupation::Searching);
    let jackal = spawn(&mut w, M::JACKAL, at(HERO.0 + 3, HERO.1));
    let mut events = Vec::new();
    w.dochugw(jackal, false, &mut events);
    assert_eq!(w.occupation(), None);
    assert_eq!(lines(&events), ["You stop searching."]);
    // a peaceful one is no threat
    w.moveloop.occupation = Some(nethacked_sim::occupation::Occupation::Searching);
    let gnome = spawn(&mut w, M::GNOME, at(HERO.0 - 3, HERO.1));
    w.arena.actors[gnome].is_peaceful = true;
    w.dochugw(gnome, false, &mut Vec::new());
    assert_eq!(w.occupation(), Some("searching"));
}

// ---- the traces ----

/// The traces of monsters that walk, sleep and flee.
fn turn_traces() -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the traces")
        .filter_map(|e| {
            let name = e.ok()?.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".trace")?.to_string();
            [
                "walk-", "sleep-", "flee-", "items-", "shape-", "death-", "pet-",
            ]
            .iter()
            .any(|p| stem.starts_with(p))
            .then_some(stem)
        })
        .collect();
    names.sort();
    names
}

/// The C functions of lane `turn` (T1, T2): a difference that starts in one
/// of them is this lane's.
const OURS: [&str; 22] = [
    "dochug",
    "dochugw",
    "distfleeck",
    "disturb",
    "monflee",
    "m_calcdistress",
    "mcalcmove",
    "mon_regen",
    "minliquid",
    "minliquid_core",
    "movemon",
    "movemon_singlemon",
    "m_respond",
    "m_respond_shrieker",
    "mind_blast",
    "bee_eat_jelly",
    "leppie_stash",
    "split_mon",
    "postmov",
    "mdig_tunnel",
    "maybe_spin_web",
    "mb_trapped",
];

/// Where the traces of gate 2 (items-, shape-, death-, pet-) and the seven
/// item commands stop, by trace, command, kind of difference and a word of its
/// text: a stub of a later card, or a gap with its owner (each is in the
/// report of F2 with C's call and the Rust one). Q5 owns "Q5"; a row of
/// `docs/findings.md` is named by its id.
const STOPS: &[(&str, usize, DiffKind, &str, &str)] = &[
    ("items-search", 16, DiffKind::Draw, "mcalcmove", "the hobbit drinks its potion of invisibility, find_misc and use_misc (muse.c), U1 (M5b wave 2); the engine's stubs let it move on"),
    ("shape-armor", 11, DiffKind::Draw, "no draw left", "`s` next to the fire elemental: C's dosearch refuses it, \"You already found a monster.\" (cmd_safety_prevention, do.c:2325, detect.c:2097); the engine has no safe_wait (gap, reported by I1)"),
    ("shape-burst", 47, DiffKind::Hero, "props[15]", "the raven blinds the hero: the engine keeps timed blindness in hero.afflictions, which props_of (oracle/hero_state.rs) does not read (M7)"),
    ("walk-mindflayer", 19, DiffKind::Draw, "mhitm_ad_drin", "the wizard mode's `Die?` answered no (end.c:1112): C's hero lives on with Int ATTRMIN + 2 (eat.c:718), the engine's game ends (gap, reported by I1)"),
    ("items-meat-corpse", 1, DiffKind::Message, "rises from the dead", "the troll's revive timer runs out (the loader starts it from the turn it rose in, oracle/risings.rs); revive_corpse says the line of a corpse on the floor, do.c:2161-2173; the engine's revive is silent (M5b, corpse_revival.rs)"),
    ("items-meat-cube", 12, DiffKind::Message, "rises from the dead", "the troll's revive timer runs out (the loader starts it from the turn it rose in, oracle/risings.rs); revive_corpse says the line of a corpse on the floor, do.c:2161-2173; the engine's revive is silent (M5b, corpse_revival.rs)"),
    ("walk-squeeze", 26, DiffKind::Message, "wields", "select_hwep: touch_artifact refuses Giantslayer to the lawful dwarf lord, artifact.c:908; the engine takes any artifact (mgear/select.rs, M7)"),
    ("pet-away-long", 2, DiffKind::Draw, "maybe_generate_rnd_mon", "a trap door under a monster: the gnome falls through it in C (mlevel_tele_trap, teleport.c:2051), the engine has no such trap (M6)"),
    ("walk-leprechaun", 2, DiffKind::Draw, "obj_resists", "leppie_stash buries the gold, monmove.c:1169 bury_an_obj (dig.c:2007 obj_resists); the engine only drops it (M6, special.rs:274)"),
    ("walk-traps-known", 3, DiffKind::Message, "spider web", "trapeffect_web of a monster: C says \"The rust monster is caught in a spider web.\" (trap.c:2235 trapeffect_web); the engine has no web for monsters (M6)"),
    ("pet-crowd", 4, DiffKind::Draw, "no draw left", "the fights of the pets with the grid bug (dog_move, mattackm, M5b): C killed it (mhitm.c), the engine still moves it"),
    ("pet-left", 2, DiffKind::Draw, "makelevel", "makelevel of the new level, mklev.c:1287 (M6)"),
    ("pet-nowhere", 0, DiffKind::Draw, "C made", "a hole under the pet: the engine has no such trap (M6)"),
    ("pet-stairs", 2, DiffKind::Draw, "makelevel", "makelevel of the new level (M6)"),
    ("shape-chameleon", 151, DiffKind::Draw, "newcham", "a long worm's tail in newcham (M5b)"),
    ("death-lifesaving", 0, DiffKind::Draw, "passive", "hmon's FALSE for a monster killed then life-saved (uhitm.c:1903, 1934): the engine's known_hitum says it lives, so passive draws its rn2(3), uhitm.c:6019 (L1, M5b wave 2)"),
    ("walk-dig-claws", 20, DiffKind::Hero, "props[14]", "make_confused, X5's stub: the umber hulk's gaze (gazemu, mhitu.c:1767) leaves the hero clear-headed (M5b wave 2)"),
    ("walk-water", 8, DiffKind::Message, "The exit?", "`s` of a swallowed hero: dosearch0 says the line and draws nothing (detect.c:2024), E2 (M5b wave 2)"),
    ("walk-aggress", 23, DiffKind::Draw, "distfleeck", "`s` of a swallowed hero: dosearch0 says the line and draws nothing (detect.c:2024), E2 (M5b wave 2)"),
    ("pet-dog", 144, DiffKind::Draw, "C made", "the wizard mode's `Die?` answered no (end.c:1112): C's hero lives on, the engine's game ends (gap, reported by I1)"),
    ("death-undead", 8, DiffKind::Draw, "exercise", "the hero's blow, uhitm (M5b)"),
    ("flee-elbereth", 0, DiffKind::Draw, "doengrave", "the hero's engraving draws C's rn2(25) per letter; step_player_action does not (M7, engrave.c: M7-14, M7-17)"),
    ("pet-abuse", 2, DiffKind::Draw, "abuse_dog", "the hero's blow on her pet: hmon_hitmon_pet calls abuse_dog, uhitm.c:1595, before the pet dies; the engine's blow does not (M5b)"),
    ("sleep-noise", 0, DiffKind::Draw, "C made", "`a` of a tooled horn or whistle: C's apply draws are not drawn (M7, music.c: M7-43)"),
    ("walk-hallu", 0, DiffKind::Draw, "peffect_hallucination", "`q` of a potion of hallucination: peffect_hallucination's draws are not drawn (F133: potion.c is in no milestone, U-03)"),
    ("walk-unseen", 0, DiffKind::Draw, "peffect_invisibility", "`q` of a potion of invisibility: peffect_invisibility's draws are not drawn (F133: potion.c is in no milestone, U-03)"),
    ("walk-lamp", 0, DiffKind::Hero, "age", "`a` of a lamp: begin_burn's age of the lamp differs (M7, apply.c use_lamp: M7-22)"),
];

/// Who owns the first difference of a trace's turns: the card that ports
/// C's side of it.
pub(crate) fn owner(name: &str, d: &TurnDiff) -> Option<&'static str> {
    let stop = |(n, c, k, word, _): &&(&str, usize, DiffKind, &str, &str)| {
        *n == name && *c == d.command && *k == d.kind && d.text.contains(word)
    };
    if let Some((.., why)) = STOPS.iter().find(stop) {
        return Some(why);
    }
    let text = d.text.as_str();
    match d.kind {
        DiffKind::Draw => {
            let c_site = text.split("; C: ").nth(1)?.split(" at ").nth(1)?;
            let function = c_site.split(' ').next()?;
            if OURS.contains(&function) {
                return None;
            }
            Some(match function {
                // the engine keeps no u.ux0, u.uy0 (oracle/hero.rs, M7): thrwmu never
                // sees the hero retreat (missile/shoot.rs, thrwmu)
                "thrwmu" if text.contains("mthrowu.c:1258") => {
                    "URETREATING of thrwmu: the engine keeps no u.ux0, u.uy0 (gap, M7)"
                }
                // known_hitum's `!rn2(25) && mhp < mhpmax / 2` flight of the target
                "known_hitum" => "the 1 in 25 flight of the hero's blow, uhitm.c:625 (gap, M5-22)",
                "trapeffect_pit" | "create_gas_cloud" => "traps and gas clouds (M6)",
                // gap of gate 2: minliquid (T2) does not call C's
                // water_damage_chain on the pack of one that drowns
                "water_damage" => "water_damage_chain of a drowned monster's pack (gap of gate 2)",
                // C's makemon returns at once on a level without rndmongen
                // (makemon.c:1168), before the regen_hp of the turn's end
                "moveloop_core" | "regen_hp" if text.contains("makemon") => {
                    "a level without random monsters, rndmongen (M6)"
                }
                _ => return None,
            })
        }
        // known_hitum's missum (uhitm.c:610, 5208): the engine says its own line
        DiffKind::Message if text.starts_with("C [\"You miss ") => {
            Some("missum of the hero's blow, L1's known_hitum (M5b wave 2)")
        }
        // gap of gate 2: nothing says what lies under the hero who steps on objects
        DiffKind::Message if text.contains("You see here") => {
            Some("look_here of a hero who steps on objects (gap of gate 2)")
        }
        _ => None,
    }
}

/// C's draws in `dochug`, `distfleeck` and `mcalcmove` before the command
/// `upto` of the trace (all when `None`).
fn our_draws(t: &Trace, upto: Option<usize>) -> usize {
    let (mut command, mut draws, mut prefix) = (0, 0, false);
    for e in &t.events {
        match e {
            TraceEvent::Cmd(c) => {
                let answer = ["yn ", "pick ", "line ", "ext "]
                    .iter()
                    .any(|p| c.starts_with(p));
                let key = c.strip_prefix("key ");
                if !answer && !prefix {
                    if upto == Some(command) {
                        return draws;
                    }
                    command += 1;
                }
                prefix = key.is_some_and(|k| k == "m" || k == "F" || k.parse::<u32>().is_ok());
            }
            TraceEvent::Rng(d) => {
                let f = d.site.split(' ').next().unwrap_or("");
                draws += usize::from(matches!(f, "dochug" | "distfleeck" | "mcalcmove"));
            }
            _ => {}
        }
    }
    draws
}

// C: allmain.c moveloop_core; mon.c movemon; monmove.c dochug, distfleeck
#[test]
fn the_turns_of_the_traces() {
    let (mut agreed, mut draws, mut bad) = (0, 0, Vec::new());
    for name in turn_traces() {
        let t = nethacked_sim::oracle::load(&name);
        let r = replay_turns(&t);
        agreed += r.agreed;
        // the draws of the commands played, up to the one that differs or stopped
        let ended = r.difference.is_some() || r.stopped.is_some();
        draws += our_draws(&t, ended.then(|| r.commands - 1));
        if let Some(why) = &r.stopped {
            bad.push(format!("{name}: the replay stopped: {why}"));
            continue;
        }
        let Some(d) = &r.difference else {
            println!("{name}: {} commands agree", r.agreed);
            continue;
        };
        match owner(&name, d) {
            Some(why) => println!("{name}: {} agree, then {why}", r.agreed),
            None => bad.push(format!(
                "{name}: command {}: {:?} {}",
                d.command, d.kind, d.text
            )),
        }
    }
    println!("{agreed} commands agree, with {draws} draws of dochug, distfleeck and mcalcmove");
    assert!(draws > 100);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
