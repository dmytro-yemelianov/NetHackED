//! M5b R1: the ray and the breath (zap.c `dobuzz`, `zhitm`, `zhitu`,
//! `resist`; mthrowu.c `breamm`), against C's traces and C's lines.

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::oracle::{self, replay_calls, CallOutcome, CallRet};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{AttackType, Coord, ItemClass};

#[path = "support/walk.rs"]
mod walk;

use walk::{at, room, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// C `BZ_M_BREATH(BZ_OFS_AD(AD_FIRE))` (hack.h:1488): a monster's fire.
const M_BREATH_FIRE: i32 = -21;

fn said(events: &[GameEvent], text: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text: t } if t.contains(text)))
}

fn lines(events: &[GameEvent]) -> Vec<&str> {
    let mut out = Vec::new();
    for e in events {
        if let GameEvent::LogMessage { text } = e {
            out.push(text.as_str());
        }
    }
    out
}

/// The squares C draws of the ray, with its symbols.
fn drawn(events: &[GameEvent]) -> Vec<(Coord, u8)> {
    let squares = |e: &GameEvent| match e {
        GameEvent::RayDrawn { squares } => Some(squares.clone()),
        _ => None,
    };
    events.iter().filter_map(squares).flatten().collect()
}

/// The lit room of `walk`, seen, the hero tough enough for any breath.
fn lit_room() -> SimulationWorld {
    let mut w = room();
    let pid = w.player_id;
    w.arena.actors[pid].hp = 2000;
    w.arena.actors[pid].max_hp = 2000;
    w.vision_recalc();
    w
}

fn breath_of(w: &SimulationWorld, species: &str) -> nethacked_types::Attack {
    let def = w.ruleset.monster(species).expect("a breather");
    *def.attacks
        .iter()
        .find(|a| a.at == AttackType::Breath)
        .expect("a breath")
}

/// `breamm` until the breather breathes (its `rn2(3)` and rest).
fn breathe_at_her(w: &mut SimulationWorld, dragon: ActorId, species: &str) -> Vec<GameEvent> {
    let breath = breath_of(w, species);
    let hero = w.player_id;
    for _ in 0..40 {
        w.arena.actors[dragon].mspec_used = 0;
        let mut events = Vec::new();
        w.breamm(dragon, &breath, hero, &mut events);
        if said(&events, "breathes") {
            return events;
        }
    }
    panic!("the dragon never breathed");
}

/// Every recorded `dobuzz` of the `ray-*` traces agrees, or waits in a
/// stub of another lane; the poison gas differs only by the line of entering
/// a cloud.
#[test]
fn every_dobuzz_of_the_ray_traces() {
    let stubs = [
        "burnarmor",
        "destroy_items",
        "erode_obj",
        "inventory_resistance_check",
        "death_inflicted_by",
        "sleep_monst",
    ];
    let mut agreed = 0;
    for name in [
        "ray-fire",
        "ray-cold",
        "ray-sleep",
        "ray-elec",
        "ray-poison",
        "ray-acid",
    ] {
        let t = oracle::load(name);
        let r = replay_calls(&t, "dobuzz", |w, a| {
            let mut events = Vec::new();
            let at = at(a.int("sx") as usize, a.int("sy") as usize);
            let (kind, nd) = (a.int("type") as i32, a.int("nd") as i32);
            let (dx, dy) = (a.int("dx") as i32, a.int("dy") as i32);
            let (hit, miss, force) = (a.flag("sayhit"), a.flag("saymiss"), a.flag("forcemiss"));
            w.dobuzz(kind, nd, at, dx, dy, hit, miss, force, &mut events);
            CallOutcome::new(CallRet::Void, events)
        });
        agreed += r.agreed;
        assert_eq!(
            r.calls,
            r.agreed + r.differed.len() + r.entered_calls(),
            "{name}"
        );
        // the trace is older than `level regions`: the loaded world does not
        // know that she is in a cloud already, and enters it again
        let gas = |d: &oracle::CallDiff| {
            let entered = |x: &oracle::Diff| x.text.contains("enveloped in a cloud of noxious gas");
            name == "ray-poison" && d.diffs.iter().all(entered)
        };
        let odd: Vec<_> = r.differed.iter().filter(|d| !gas(d)).collect();
        assert!(odd.is_empty(), "{name}: {}", r.summary());
        assert!(
            r.entered.keys().all(|k| stubs.contains(&k.as_str())),
            "{name}: {}",
            r.summary()
        );
    }
    assert!(agreed > 0);
}

/// C `dobuzz`'s `make_bounce` and `bounce_dir` (zap.c:4999, :4664): a
/// breath along a row turns at the stone and comes back over its squares;
/// "The blast of fire bounces!" (zap.c:5013).
#[test]
fn a_breath_bounces_from_a_wall_and_comes_back() {
    let mut w = lit_room();
    walk::put_hero(&mut w, at(7, 10));
    w.vision_recalc();
    let mut events = Vec::new();
    w.dobuzz(
        M_BREATH_FIRE,
        6,
        at(6, 10),
        -1,
        0,
        true,
        true,
        false,
        &mut events,
    );
    assert!(
        said(&events, "The blast of fire bounces!"),
        "{:?}",
        lines(&events)
    );
    let path = drawn(&events);
    let first = path
        .iter()
        .position(|(c, _)| *c == at(5, 10))
        .expect("the ray passes x=5");
    assert!(
        path[first + 1..].iter().any(|(c, _)| *c == at(6, 10)),
        "{path:?}"
    );
    // fire is beam 1, a row is `-`: (1 << 2) | 1 (display.c zapdir_to_glyph)
    assert!(path.iter().all(|(_, g)| *g == 5), "{path:?}");
    let hit_or_not = said(&events, "The blast of fire hits you!")
        || said(&events, "The blast of fire whizzes by you!");
    assert!(
        hit_or_not,
        "it comes back to her square: {:?}",
        lines(&events)
    );
}

/// C `dobuzz` (zap.c:4964-4972) and `ureflects` (muse.c:2836): her amulet
/// sends the breath back, "But it reflects from your medallion!", and it
/// meets the dragon that breathed it.
#[test]
fn reflection_turns_a_breath_on_its_dragon() {
    let mut w = lit_room();
    let here = w.hero_coord();
    let amulet = walk::drop_at(&mut w, here, K::AMULET_OF_REFLECTION);
    let pid = w.player_id;
    w.arena.items[amulet].location = nethacked_arena::ItemLocation::CarriedBy(pid);
    w.setworn(Some(amulet), WornMask::W_AMUL);
    let dragon = spawn(&mut w, M::RED_DRAGON, at(HERO.0 + 2, HERO.1));
    w.vision_recalc();
    for _ in 0..40 {
        let events = breathe_at_her(&mut w, dragon, "red dragon");
        let all = lines(&events);
        let Some(i) = all
            .iter()
            .position(|l| l.contains("reflects from your medallion!"))
        else {
            continue;
        };
        assert_eq!(all[i], "But it reflects from your medallion!");
        let back = all[i + 1..].iter().any(|l| l.contains("the red dragon"));
        assert!(back, "{all:?}");
        return;
    }
    panic!("the breath never reached her");
}

/// C `dobuzz` (zap.c:4915-4919): a monster's breath kills the jackals in
/// its line (`monkilled`, mon.c: "The jackal is killed by the blast of
/// fire!"), not hit first.
#[test]
fn a_breath_kills_monsters_in_its_line() {
    let mut w = lit_room();
    walk::put_hero(&mut w, at(8, 10));
    let jackals = [
        spawn(&mut w, M::JACKAL, at(23, 10)),
        spawn(&mut w, M::JACKAL, at(22, 10)),
    ];
    w.vision_recalc();
    let mut events = Vec::new();
    w.dobuzz(
        M_BREATH_FIRE,
        6,
        at(24, 10),
        -1,
        0,
        false,
        false,
        false,
        &mut events,
    );
    for j in jackals {
        assert!(
            w.arena.actors.get(j).is_none_or(|m| m.is_dead || m.hp == 0),
            "{:?}",
            lines(&events)
        );
    }
    let killed = lines(&events)
        .iter()
        .filter(|l| **l == "The jackal is killed by the blast of fire!")
        .count();
    assert_eq!(killed, 2, "{:?}", lines(&events));
    assert!(!said(&events, "hits the jackal"), "{:?}", lines(&events));
}

/// C `resist` (zap.c:6100): `rn2(100 + alev - dlev) < mr`, `alev` 12 for
/// a wand, 10 a tool or a weapon, 9 a scroll, 6 a potion, 5 a ring, the
/// hero's level for a spell; `dlev` the monster's level, at least 1.
#[test]
fn resist_follows_the_level_and_the_class() {
    let mut w = lit_room();
    let mon = spawn(&mut w, M::ORC_SHAMAN, at(25, 10));
    let mr = i32::from(w.ruleset.monster("orc shaman").unwrap().mr);
    // C's class numbers (defsym.h): `RANDOM_CLASS` 0 comes first
    let c = |k: ItemClass| k as i32 + 1;
    let classes = [
        (c(ItemClass::Wand), 12),
        (c(ItemClass::Tool), 10),
        (c(ItemClass::Weapon), 10),
        (c(ItemClass::Scroll), 9),
        (c(ItemClass::Potion), 6),
        (c(ItemClass::Ring), 5),
        (0, w.arena.actors[w.player_id].level as i32),
    ];
    for level in [0u32, 7, 60] {
        w.arena.actors[mon].level = level;
        let dlev = (level as i32).clamp(1, 50);
        for (oclass, alev) in classes {
            for _ in 0..30 {
                let want = (w.clone().rn2((100 + alev - dlev) as u32) as i32) < mr;
                let mut events = Vec::new();
                assert_eq!(
                    w.resist(mon, oclass, 0, 0, &mut events),
                    want,
                    "class {oclass}, level {level}"
                );
            }
        }
    }
}

/// C `breamm` (mthrowu.c:1124): the breath goes toward where the dragon
/// takes her to be, `mux`, `muy`, not where she is.
#[test]
fn an_unseeing_dragon_breathes_where_it_guesses() {
    let mut w = lit_room();
    let dragon = spawn(&mut w, M::RED_DRAGON, at(25, 10));
    // it guesses her up the column
    (
        w.arena.actors[dragon].mon.mux,
        w.arena.actors[dragon].mon.muy,
    ) = (25, 6);
    w.vision_recalc();
    let events = breathe_at_her(&mut w, dragon, "red dragon");
    let path = drawn(&events);
    assert!(!path.is_empty());
    assert!(path.iter().all(|(c, _)| c.x == 25), "{path:?}");
    assert!(!said(&events, "you"), "{:?}", lines(&events));
}

/// C zap.c burn_floor_objects (zap.c:4634-4641): the hero's fire burns part
/// of a stack through invent.c useupf, which splits it first (mkobj.c
/// splitobj, a `rnd(2)` of `next_ident`); the stack keeps its object.
#[test]
fn the_heros_fire_splits_a_stack_it_burns_in_part() {
    let mut w = room();
    let c = at(HERO.0 + 4, HERO.1);
    let scrolls = walk::drop_at(&mut w, c, K::SCR_IDENTIFY);
    w.arena.items[scrolls].quantity = 5;
    let (o_id, ident) = (w.arena.items[scrolls].obj.o_id, w.ident);
    let draw = |func: &str, arg: i64, result: i64| oracle::Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    };
    // obj_resists, one rn2(3) a scroll (one burns), next_ident
    let mut tape = vec![draw("rn2", 100, 99), draw("rn2", 3, 0)];
    tape.extend((0..4).map(|_| draw("rn2", 3, 1)));
    tape.push(draw("rnd", 2, 2));
    w.attach_open_tape(tape);
    let mut events = Vec::new();
    let fiery = nethacked_data::attack_tables::EXPL_FIERY;
    w.explode_as(c, 11, 10, 0, fiery, "", &mut events);
    assert_eq!(w.tape_left(), 0, "{:?}", lines(&events));
    assert_eq!(w.arena.items[scrolls].quantity, 4);
    assert_eq!(w.arena.items[scrolls].obj.o_id, o_id);
    // nextoid takes the first number at or past `ident` that prices as the
    // stack, then next_ident adds the rnd(2)
    assert!(w.ident >= ident + 2, "{} {ident}", w.ident);
}

/// C `dobuzz` at the hero's square (zap.c:4975-4990): a ray that kills her
/// ends the game in `zhitu`, and C's `done` does not return, so there is
/// no flash and the ray does not go on to the jackal behind her.
#[test]
fn a_ray_that_kills_the_hero_stops_there() {
    const M_BREATH_LIGHTNING: i32 = -25;
    let mut w = lit_room();
    spawn(&mut w, M::JACKAL, at(HERO.0 - 2, HERO.1));
    for _ in 0..200 {
        let p = w.player_id;
        (w.arena.actors[p].hp, w.arena.actors[p].max_hp) = (1, 1);
        let mut events = Vec::new();
        let east = at(HERO.0 + 1, HERO.1);
        w.dobuzz(
            M_BREATH_LIGHTNING,
            6,
            east,
            -1,
            0,
            false,
            false,
            false,
            &mut events,
        );
        if w.ending.game.is_none() {
            continue;
        }
        let said = lines(&events);
        let died = said
            .iter()
            .position(|l| *l == "You die...")
            .expect("the death line");
        let after = ["flash", "jackal", "bounces"];
        let ray_lines = said[died..]
            .iter()
            .filter(|l| after.iter().any(|a| l.contains(a)));
        assert_eq!(ray_lines.count(), 0, "{said:?}");
        return;
    }
    panic!("the ray never hit her");
}

/// C trap.c acid_damage (trap.c:4635-4651), from zap.c zhitu's acid: every
/// scroll but blank paper turns blank; a scroll of mail only says nothing.
#[test]
fn acid_blanks_a_wielded_scroll_of_mail_without_a_word() {
    const M_BREATH_ACID: i32 = -27;
    let mut w = lit_room();
    let hero = w.player_id;
    let mail = walk::give(&mut w, hero, K::SCR_MAIL);
    w.setworn(Some(mail), WornMask::W_WEP);
    for _ in 0..200 {
        w.arena.actors[hero].hp = 2000;
        let mut events = Vec::new();
        let east = at(HERO.0 + 1, HERO.1);
        w.dobuzz(
            M_BREATH_ACID,
            1,
            east,
            -1,
            0,
            true,
            false,
            false,
            &mut events,
        );
        assert!(!said(&events, "fade"), "{:?}", lines(&events));
        if w.otyp(mail) == Some(K::SCR_BLANK_PAPER) {
            assert!(!w.arena.items[mail].obj.dknown);
            return;
        }
    }
    panic!("the acid never reached the scroll");
}
