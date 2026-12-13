//! M5a C1: making a monster (C makemon.c `makemon`), by the oracle's calls and
//! by the sheet.

use std::collections::{BTreeMap, BTreeSet};

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::RoomType;
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::{
    self, replay_calls, CallDiff, CallOutcome, CallRet, Diff, DiffKind, Draw, Trace, TraceEvent,
};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Coord, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "support/pack.rs"]
mod pack;
use pack::{hero, HERE};

// ---- all that the replay of `makemon` leaves out ----

/// The C functions whose draws are another card's: D2's new shape, and the
/// tail of a long worm (worm.c, M5b).
const OTHERS: [&str; 5] = [
    "rnd_nextto_goodpos",
    "select_newcham_form",
    "mgender_from_permonst",
    "pickvampshape",
    "pick_nasty",
];

// ---- nothing else ----

/// The C function that made the draw.
fn caller(d: &Draw) -> &str {
    d.site.split(' ').next().unwrap_or_default()
}

/// The draws of the call whose `call` line is event `at`.
fn draws_of(t: &Trace, at: usize) -> Vec<Draw> {
    let mut depth = 0;
    let mut draws = Vec::new();
    for e in &t.events[at..] {
        match e {
            TraceEvent::State { tag, .. } if tag == "call" => depth += 1,
            TraceEvent::State { tag, .. } if tag == "ret" => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            TraceEvent::Rng(d) => draws.push(d.clone()),
            _ => {}
        }
    }
    draws
}

/// The line shown last before each call of `makemon`, in order (C
/// `gp.prevmsg`, which `Norep` asks).
fn lines_before(t: &Trace) -> Vec<Option<String>> {
    let (mut last, mut before, mut depth) = (None, Vec::new(), 0);
    for e in &t.events {
        match e {
            TraceEvent::Msg(line) => last = Some(line.clone()),
            TraceEvent::State { tag, text } if tag == "call" => {
                if depth == 0 && text.starts_with("makemon ") {
                    before.push(last.clone());
                }
                depth += 1;
            }
            TraceEvent::State { tag, .. } if tag == "ret" => depth -= 1,
            _ => {}
        }
    }
    before
}

/// Whether only C's line names the god of a priest or of an angel (priest.c
/// `priestname`, M5c).
fn of_a_god(diffs: &[Diff]) -> bool {
    diffs.iter().all(|d| {
        let (c, rust) = d.text.split_once("Rust").unwrap_or((&d.text, ""));
        d.kind == DiffKind::Message && c.contains(" of ") && !rust.contains(" of ")
    })
}

/// The stub of another lane that alone makes the call differ: D2's
/// `pm_to_cham`, or those of lanes `sight` and `gear`, without which the hero
/// sees less (another square is out of her sight, no line, no mimicked object
/// made for its name) and the monster wears nothing. Its draws and its pack
/// are C's.
fn waits_for(d: &CallDiff) -> Option<&'static str> {
    const UNSEEN: [&str; 4] = [
        "suddenly appear",
        "meverseen:",
        "C made 1 draws Rust did not",
        "hero ident",
    ];
    const UNWORN: [&str; 3] = ["misc_worn_check:", "mextrinsics:", "invis_blkd:"];
    let is = |text: &str, fields: &[&str]| fields.iter().any(|f| text.contains(f));
    let shape = |text: &str| is(text, &["cham:"]);
    let rest = |text: &str| is(text, &UNSEEN) || is(text, &UNWORN) || same_but_worn(text);
    let place = |text: &str| is(text, &[" x:", " y:"]);
    let mut texts = d.diffs.iter().map(|x| x.text.as_str());
    let stub = if texts.clone().all(shape) {
        "pm_to_cham"
    } else if texts.clone().all(|t| shape(t) || rest(t)) {
        "vision_recalc"
    } else if texts.all(|t| shape(t) || rest(t) || place(t)) {
        "cansee"
    } else {
        return None;
    };
    d.entered.iter().any(|s| s == stub).then_some(stub)
}

/// Whether the two packs of a line "minvent: C [..], Rust [..]" hold the same
/// objects, whatever is worn and whatever the hero knows of it. Most types
/// have no species, and C leaves 0 or -1 there.
fn same_but_worn(text: &str) -> bool {
    let Some((c, rust)) = text
        .split_once("minvent: C ")
        .and_then(|(_, packs)| packs.split_once(", Rust "))
    else {
        return false;
    };
    let pack = |json: &str| -> Vec<serde_json::Map<String, serde_json::Value>> {
        let mut pack: Vec<serde_json::Map<_, _>> = serde_json::from_str(json).expect("a pack");
        for object in &mut pack {
            let none = |k: &str, v: i64| k == "corpsenm" && v <= 0;
            object.retain(|k, v| {
                k != "owornmask" && !k.ends_with("known") && !none(k, v.as_i64().unwrap_or(1))
            });
        }
        pack
    };
    pack(c) == pack(rust)
}

/// What the replay of a trace's calls of `makemon` gave: how many agree whole,
/// and how many up to the first draw of another card, by the card's function.
#[derive(Debug, Default, PartialEq, Eq)]
struct Replayed {
    calls: usize,
    whole: usize,
    until: BTreeMap<String, usize>,
    /// The calls that are neither.
    wrong: Vec<String>,
}

fn replayed(name: &str) -> Replayed {
    let t = oracle::load(name);
    let before = lines_before(&t);
    let mut nth = 0;
    // The script makes all of them in one moment, so C looks round only when it
    // has a line to show and something blocks the view that did not (pline.c).
    let (mut view, mut full_recalc) = (None, false);
    let r = replay_calls(&t, "makemon", |w, a| {
        let mut events = Vec::new();
        if let Some(text) = before[nth].clone() {
            w.event_log.push(GameEvent::LogMessage { text });
        }
        nth += 1;
        w.vision_recalc();
        if let Some(older) = view.take() {
            let now = w.vision.computed_for.take();
            w.vision = older;
            w.vision.computed_for = now;
        }
        let seen = w.vision.clone();
        let species = a.mndx(w, "ptr");
        let at = (a.int("x") != 0 || a.int("y") != 0).then(|| a.at());
        let flags = MmFlags(a.int("mmflags") as u32);
        let mon = w.makemon(species, at, flags, &mut events);
        full_recalc |= w.vision.full_recalc;
        if events.is_empty() || !full_recalc {
            view = Some(seen);
        } else {
            full_recalc = false;
        }
        CallOutcome::new(CallRet::Mon(mon), events)
    });
    let mut out = Replayed {
        calls: r.calls,
        whole: r.agreed,
        ..Replayed::default()
    };
    let entered = r.entered.values().flatten();
    let all: BTreeMap<usize, _> = r
        .differed
        .iter()
        .chain(entered)
        .map(|d| (d.call, d))
        .collect();
    for d in all.into_values() {
        let draws = draws_of(&t, d.event);
        let name_of = |n: usize| draws.get(n).map(caller);
        // S1: the engine's hero sees only eight squares far, but through a
        // mimic that looks like a boulder; so one side takes a place and the
        // other one goes on
        let near = d.draws_agreed.saturating_sub(1)..=d.draws_agreed;
        let unseen = d.entered.iter().any(|s| s == "cansee")
            && near
                .into_iter()
                .any(|n| name_of(n) == Some("makemon_rnd_goodpos"));
        let other = draws.iter().position(|x| OTHERS.contains(&caller(x)));
        // an object's number comes before its other draws
        let other = other.map(|n| {
            if name_of(n - 1) == Some("next_ident") {
                n - 1
            } else {
                n
            }
        });
        match other {
            _ if unseen => *out.until.entry("cansee".into()).or_default() += 1,
            None if of_a_god(&d.diffs) => *out.until.entry("priestname".into()).or_default() += 1,
            None if waits_for(d).is_some() => {
                let stub = waits_for(d).expect("just asked");
                *out.until.entry(stub.into()).or_default() += 1;
            }
            Some(n) if d.draws_agreed >= n => {
                let held = OTHERS.contains(&caller(&draws[n]));
                let by = name_of(n + usize::from(!held)).unwrap_or_default();
                *out.until.entry(by.to_owned()).or_default() += 1;
            }
            _ => out.wrong.push(format!(
                "{name}: call {}, event {}, after {} draws: {:?}",
                d.call, d.event, d.draws_agreed, d.diffs
            )),
        }
    }
    out
}

// C: makemon.c makemon
#[test]
fn every_species_is_made_as_c_makes_it() {
    let r = replayed("makemon-all");
    println!("{} calls, {} whole, until {:?}", r.calls, r.whole, r.until);
    assert!(r.calls > 0);
    assert!(
        r.wrong.is_empty(),
        "{} wrong: {:#?}",
        r.wrong.len(),
        &r.wrong[..r.wrong.len().min(9)]
    );
}

// C: makemon.c makemon, makemon_rnd_goodpos, m_initgrp
#[test]
fn a_random_monster_comes_as_c_makes_it() {
    let r = replayed("makemon-random");
    println!("{} calls, {} whole, until {:?}", r.calls, r.whole, r.until);
    assert!(r.calls > 0);
    assert!(
        r.wrong.is_empty(),
        "{} wrong: {:#?}",
        r.wrong.len(),
        &r.wrong[..r.wrong.len().min(9)]
    );
}

// C: makemon.c set_mimic_sym, makemon
#[test]
fn a_mimic_comes_as_c_makes_it() {
    let r = replayed("makemon-mimics");
    println!("{} calls, {} whole, until {:?}", r.calls, r.whole, r.until);
    assert!(r.calls > 0);
    assert!(
        r.wrong.is_empty(),
        "{} wrong: {:#?}",
        r.wrong.len(),
        &r.wrong[..r.wrong.len().min(9)]
    );
}

// C: makemon.c makemon, the saddle of a domestic animal
#[test]
fn a_pony_comes_as_c_makes_it() {
    let r = replayed("makemon-ponies");
    println!("{} calls, {} whole, until {:?}", r.calls, r.whole, r.until);
    assert!(r.calls > 0);
    assert!(
        r.wrong.is_empty(),
        "{} wrong: {:#?}",
        r.wrong.len(),
        &r.wrong[..r.wrong.len().min(9)]
    );
}

// ---- by the sheet ----

/// Far enough from the hero for a whole group.
const THERE: Coord = Coord::new_unchecked(40, 10);

fn index(w: &SimulationWorld, species: M) -> usize {
    let mut all = w.ruleset.monsters.iter();
    all.position(|d| d.id == Some(species)).unwrap()
}

/// A new `species` at [`THERE`].
fn make(w: &mut SimulationWorld, species: M) -> Option<nethacked_arena::ActorId> {
    let m = index(w, species);
    w.makemon(Some(m), Some(THERE), MmFlags::NONE, &mut Vec::new())
}

fn at_level(level: u32, seed: u64) -> SimulationWorld {
    let mut w = hero();
    w.arena.actors[w.player_id].level = level;
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    w
}

// C: makemon.c m_initgrp, makemon.c:115
#[test]
fn a_low_level_hero_meets_small_packs() {
    // rnd(10) of a large group and rnd(3) of a small one, a quarter of it
    // below level 3 and a half below 5, and the first one
    for (level, most) in [(1, 3), (3, 6), (5, 11)] {
        let mut sizes = BTreeSet::new();
        for seed in 0..400 {
            let mut w = at_level(level, seed);
            w.depth = 12;
            w.makemon(None, Some(THERE), MmFlags::NONE, &mut Vec::new());
            let names: BTreeSet<_> = w.arena.actors.values().map(|a| a.name.clone()).collect();
            assert!(names.len() <= 2, "a group is of one kind: {names:?}");
            sizes.insert(w.arena.actors.len() - 1);
        }
        assert_eq!(sizes.last(), Some(&most), "level {level}: {sizes:?}");
        assert!(sizes.contains(&1));
    }
}

// C: makemon.c makemon, MM_NOGRP and a species that was asked for
#[test]
fn a_monster_that_was_asked_for_comes_alone() {
    for seed in 0..50 {
        let mut w = at_level(8, seed);
        make(&mut w, M::JACKAL).unwrap();
        assert_eq!(w.arena.actors.len(), 2);
    }
}

/// The monsters of the first level but for the shopkeepers, and its ordinary
/// rooms.
fn first_level(seed: u64) -> (SimulationWorld, Vec<Coord>, usize) {
    let w = SimulationWorld::new_with_seed(seed);
    let others = w.arena.actors.iter();
    let others = others.filter(|(id, a)| *id != w.player_id && !a.mon.isshk);
    let at = others.map(|(_, a)| a.coord).collect();
    let ordinary = |r: &&nethacked_dungeon::Room| r.room_type == RoomType::Normal;
    let rooms = w.level.rooms.iter().filter(ordinary).count();
    (w, at, rooms)
}

// C: mklev.c fill_ordinary_room
// C: allmain.c newgame, the monster on the stairs
#[test]
fn the_first_level_has_one_monster_in_three_rooms() {
    let (mut monsters, mut rooms, mut first) = (0, 0, 0);
    for seed in 0..200 {
        let (w, at, ordinary) = first_level(seed);
        assert!(at.len() <= ordinary, "seed {seed}: at most one in a room");
        assert!(!at.contains(&w.arena.actors[w.player_id].coord));
        let entry = &w.level.rooms[0];
        let inside = |c: &&Coord| {
            (entry.x1..=entry.x2).contains(&c.x) && (entry.y1..=entry.y2).contains(&c.y)
        };
        first += at.iter().filter(inside).count();
        (monsters, rooms) = (monsters + at.len(), rooms + ordinary);
    }
    let part = monsters as f64 / rooms as f64;
    assert!((0.28..0.38).contains(&part), "{monsters} in {rooms} rooms");
    assert!(first > 0, "the first room is as good as any");
}

// C: mklev.c mklev, all of it on the one stream
#[test]
fn the_same_seed_makes_the_same_level() {
    for seed in 0..10 {
        let [a, b] = [0; 2].map(|_| {
            let w = SimulationWorld::new_with_seed(seed);
            let json = w.to_save_json().unwrap();
            serde_json::from_str::<serde_json::Value>(&json).unwrap()
        });
        assert_eq!(a, b, "seed {seed}");
    }
}

// C: makemon.c makemon, makemon.c:1207-1209 G_GENOD
#[test]
fn a_genocided_species_is_not_made() {
    let mut w = hero();
    let names = &mut w.genocide_registry.genocided_species;
    names.insert("jackal".into());
    names.insert("uruk-hai".into());
    assert_eq!(make(&mut w, M::JACKAL), None);
    assert_eq!(make(&mut w, M::URUK_HAI), None);
    assert!(make(&mut w, M::FOX).is_some());
}

// C: makemon.c makemon, makemon.c:1210 G_EXTINCT stops only the random choice
// C: makemon.c propagate, mbirth_limit
#[test]
fn a_named_tenth_nazgul_is_still_made() {
    let mut w = hero();
    for nth in 1..=10 {
        assert_eq!(
            w.extinct.contains(&M::NAZGUL),
            nth > 9,
            "before the {nth}th"
        );
        let mon = make(&mut w, M::NAZGUL).expect("asked for by name");
        w.arena.actors.remove(mon);
    }
    assert_eq!(w.births[&M::NAZGUL], 10);
}

// C: makemon.c propagate, makemon.c:961-980
#[test]
fn a_species_dies_out_at_its_limit_and_a_unique_one_at_once() {
    let mut w = hero();
    let erinys = index(&w, M::ERINYS);
    let born: Vec<bool> = (0..4).map(|_| w.propagate(erinys, true, false)).collect();
    assert_eq!(born, [true, true, true, false]);
    assert!(w.extinct.contains(&M::ERINYS));
    let (medusa, cleric) = (index(&w, M::MEDUSA), index(&w, M::HIGH_CLERIC));
    assert!(w.propagate(medusa, false, false)); // not counted, and still
    assert!(w.extinct.contains(&M::MEDUSA));
    assert!(w.propagate(cleric, true, false));
    assert!(!w.extinct.contains(&M::HIGH_CLERIC));
    // one never made at random does not die out: makemon.c:974 G_NOGEN
    let shopkeeper = index(&w, M::SHOPKEEPER);
    w.births.insert(M::SHOPKEEPER, 254);
    assert!(!w.propagate(shopkeeper, true, false));
    assert!(!w.extinct.contains(&M::SHOPKEEPER));
    // and the count stops at 255
    w.propagate(shopkeeper, true, false);
    assert_eq!(w.births[&M::SHOPKEEPER], 255);
}

// C: makemon.c unmakemon
#[test]
fn a_monster_that_is_taken_back_was_never_born() {
    let mut w = hero();
    for species in [M::JACKAL, M::MEDUSA] {
        let mon = make(&mut w, species).unwrap();
        assert_eq!(w.births[&species], 1);
        w.unmakemon(mon, MmFlags::NONE, &mut Vec::new());
        assert_eq!(w.births[&species], 0);
        assert!(!w.extinct.contains(&species));
        assert!(w.arena.actors.get(mon).is_none_or(|a| a.is_dead));
    }
    let mon = make(&mut w, M::JACKAL).unwrap();
    w.unmakemon(mon, MmFlags::NOCOUNTBIRTH, &mut Vec::new());
    assert_eq!(w.births[&M::JACKAL], 1, "it was not counted at its birth");
}

// C: makemon.c create_critters
#[test]
fn critters_come_next_to_the_hero_who_knows_it_if_she_sees_one() {
    let mut w = hero();
    let jackal = index(&w, M::JACKAL);
    assert!(w.create_critters(3, Some(jackal), &mut Vec::new()));
    let near = |a: &&nethacked_arena::ActorRecord| {
        a.coord.x.abs_diff(HERE.x).max(a.coord.y.abs_diff(HERE.y)) == 1
    };
    assert_eq!(w.arena.actors.values().filter(near).count(), 3);
    let mut w = hero();
    w.hero.afflictions.transient.blinded = 10;
    assert!(!w.create_critters(1, Some(jackal), &mut Vec::new()));
    assert_eq!(w.arena.actors.len(), 2, "it came, and she does not know");
}

// C: makemon.c makemon, makemon.c:1181, 1189, 1197: there is no place
#[test]
fn nothing_is_made_where_there_is_no_place() {
    let mut w = hero();
    let jackal = index(&w, M::JACKAL);
    let mut events = Vec::new();
    make(&mut w, M::FOX).unwrap();
    let taken = w.makemon(Some(jackal), Some(THERE), MmFlags::NONE, &mut events);
    assert_eq!(taken, None, "a fox is there");
    let next = w.makemon(Some(jackal), Some(THERE), MmFlags::ADJACENTOK, &mut events);
    let at = w.arena.actors[next.unwrap()].coord;
    assert!(at != THERE && at.x.abs_diff(THERE.x) <= 1 && at.y.abs_diff(THERE.y) <= 1);

    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    w.level.set_tile(HERE, Tile::Room);
    w.arena.actors.retain(|id, _| id == w.player_id);
    for at in [Some(HERE), None] {
        let mon = w.makemon(Some(jackal), at, MmFlags::NONE, &mut events);
        assert_eq!(mon, None, "{at:?}");
    }
}

// C: makemon.c makemon, makemon.c:1221 tryct == 1 && throws_rocks && In_sokoban
#[test]
fn sokoban_takes_no_giant_at_the_first_try() {
    let giants = |branch| {
        let mut n = 0;
        for seed in 0..300 {
            let mut w = at_level(10, seed);
            (w.current_branch, w.depth) = (branch, 12);
            let mon = w.makemon(None, Some(THERE), MmFlags::NOGRP, &mut Vec::new());
            let glyph = w.arena.actors[mon.unwrap()].species.clone();
            let def = w
                .ruleset
                .monsters
                .iter()
                .find(|d| d.id.is_some() && d.name == w.arena.actors[mon.unwrap()].name);
            let _ = glyph;
            n += usize::from(def.is_some_and(nethacked_data::mondata::throws_rocks));
        }
        n
    };
    let (dungeon, sokoban) = (giants(BranchId::DungeonsOfDoom), giants(BranchId::Sokoban));
    assert!(sokoban < dungeon, "{sokoban} < {dungeon}");
}

// C: makemon.c makemon, makemon.c:1287 ALL_TRAPS, 1290 mwandexp
#[test]
fn a_nemesis_knows_the_traps_and_some_places_know_wands() {
    let mut w = hero();
    let seen = |w: &mut SimulationWorld, species| {
        let mon = make(w, species).unwrap();
        let m = w.arena.actors.remove(mon).unwrap().mon;
        (m.mtrapseen, m.mwandexp)
    };
    w.current_branch = BranchId::Gehennom;
    assert_eq!(seen(&mut w, M::JACKAL), (0, true));
    w.current_branch = BranchId::DungeonsOfDoom;
    assert_eq!(seen(&mut w, M::JACKAL), (0, false));
    assert_eq!(seen(&mut w, M::MINION_OF_HUHETOTL).0, !0, "a nemesis");
}

// C: makemon.c makemon, makemon.c:1307-1345
#[test]
fn the_kinds_that_have_a_nature_of_their_own() {
    let mut w = hero();
    let mut made = |species| {
        let mon = make(&mut w, species).unwrap();
        w.arena.actors.remove(mon).unwrap()
    };
    for species in [M::STALKER, M::BLACK_LIGHT] {
        let m = made(species).mon;
        assert!(m.minvis && m.perminvis, "{species:?}");
    }
    assert!(!made(M::AIR_ELEMENTAL).mon.minvis);
    assert!(made(M::LEPRECHAUN).mon.msleeping);
    let asleep = (0..200).filter(|_| made(M::WATER_NYMPH).mon.msleeping);
    let asleep = asleep.count();
    assert!((140..180).contains(&asleep), "four in five: {asleep}");
    // a neutral human Valkyrie and the unicorns
    assert!(made(M::GRAY_UNICORN).is_peaceful);
    assert!(!made(M::WHITE_UNICORN).is_peaceful);
}

// C: makemon.c makemon, makemon.c:1399-1407
#[test]
fn a_raven_is_a_friend_of_the_beak_and_a_prince_can_be_bribed() {
    let mut w = hero();
    let raven = make(&mut w, M::RAVEN).unwrap();
    assert!(!w.arena.actors.remove(raven).unwrap().is_peaceful);
    let beak = pack::carry(&mut w, K::BEC_DE_CORBIN, 1);
    w.set_uwep(Some(beak));
    let raven = make(&mut w, M::RAVEN).unwrap();
    assert!(w.arena.actors.remove(raven).unwrap().is_peaceful);
    let prince = make(&mut w, M::ASMODEUS).unwrap();
    let m = w.arena.actors.remove(prince).unwrap();
    assert!(m.is_peaceful && m.mon.minvis && m.mon.perminvis && !m.mon.mavenge);
    w.arena.items[beak].artifact_id = Some("ART_EXCALIBUR".into());
    let prince = make(&mut w, M::BAALZEBUB).unwrap();
    assert!(!w.arena.actors[prince].is_peaceful);
}

// C: makemon.c makemon, makemon.c:1386-1390, in_mklev
#[test]
fn a_new_level_has_sleepers() {
    let asleep = |in_mklev, species| {
        let mut w = hero();
        w.in_mklev = in_mklev;
        let mut n = 0;
        for _ in 0..200 {
            let mon = make(&mut w, species).unwrap();
            n += usize::from(w.arena.actors.remove(mon).unwrap().mon.msleeping);
        }
        n
    };
    for species in [M::WUMPUS, M::LONG_WORM, M::HOMUNCULUS] {
        assert_eq!(asleep(false, species), 0, "{species:?}");
    }
    assert!((140..180).contains(&asleep(true, M::WUMPUS)));
    assert!((140..180).contains(&asleep(true, M::LONG_WORM)));
    assert_eq!(
        asleep(true, M::HOMUNCULUS),
        0,
        "a minor demon by its letter only"
    );
}

// C: makemon.c adj_lev, makemon.c:2020-2031
#[test]
fn the_wizard_grows_with_each_death_and_a_demon_lord_not_at_all() {
    let mut w = hero();
    let wizard = w.ruleset.monsters[index(&w, M::WIZARD_OF_YENDOR)].clone();
    let lord = w.ruleset.monsters[index(&w, M::ORCUS)].clone();
    for (died, level) in [(0, 30), (5, 35), (40, 49)] {
        w.ending.died.insert(M::WIZARD_OF_YENDOR, died);
        assert_eq!(w.adj_lev(&wizard), level);
    }
    assert_eq!(w.adj_lev(&lord), 50);
}

// C: makemon.c monhp_per_lvl, golemhp
#[test]
fn a_level_is_worth_hit_points_by_the_kind() {
    let mut w = hero();
    let mut worth = |species, level: Option<u32>| {
        let mon = make(&mut w, species).unwrap();
        if let Some(level) = level {
            w.arena.actors[mon].level = level;
        }
        let of = (0..200)
            .map(|_| w.monhp_per_lvl(mon))
            .collect::<BTreeSet<_>>();
        w.arena.actors.remove(mon);
        (*of.first().unwrap(), *of.last().unwrap())
    };
    assert_eq!(worth(M::STRAW_GOLEM, None), (20 / 3, 20 / 3));
    assert_eq!(worth(M::IRON_GOLEM, None), (120 / 18, 120 / 18));
    assert_eq!(worth(M::ORCUS, None), (5, 8)); // 4 + rnd(4)
    assert_eq!(worth(M::RED_DRAGON, None), (4, 8)); // 4 + rn2(5)
    assert_eq!(worth(M::BABY_RED_DRAGON, None), (1, 8));
    assert_eq!(worth(M::JACKAL, Some(0)), (1, 4));
    assert_eq!(worth(M::JACKAL, Some(1)), (1, 8));
}
