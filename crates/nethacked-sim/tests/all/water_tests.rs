//! W1: water, lava and ice (C trap.c `drown`, `lava_effects`, `water_damage`;
//! do.c `flooreffects`; zap.c `zap_over_floor`; hack.c `pooleffects`).

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::attack_tables::{ZT_COLD, ZT_FIRE};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{Coord, Direction, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use walk::{at, drop_at, give, grant, put_hero, room, set_trap, spawn, HERO};

/// The traces of the card that agree to their end.
const AGREE: [&str; 10] = [
    "water-acid",
    "water-crawl-out",
    "water-pack-wet",
    "water-walk-in",
    "ice-melt-hero",
    "ice-melt-mon",
    "ice-melt-object",
    "ice-walk",
    "lava-flood",
    "lava-resist",
];

const BONES: &str = "the death's can_make_bones rn2(1) (bones.c, M8)";
const PUSH: &str = "the push of the boulder, card D2's moverock";
const ZAP: &str = "the hero's own zap: exercise and dobuzz of a wand (M7)";

const DRAWS_4: &str = "C made 4 draws Rust did not";
const DRAW_1: &str = "C made 1 draws Rust did not";
const EXERCISE: &str = "at exercise attrib.c:509";
const DOBUZZ: &str = "at dobuzz zap.c:4824";
const VAPORS: &str = "the vapors of the boiled potion, potionbreathe (M7)";

/// The other traces: exactly the commands that agree, a word of the difference
/// that ends the replay, and who owns it.
#[rustfmt::skip]
const STOPS: [(&str, usize, &str, &str); 12] = [
    ("water-boulder", 0, DRAWS_4, PUSH),
    ("lava-boulder", 0, DRAWS_4, PUSH),
    ("water-drown", 3, DRAW_1, BONES),
    ("lava-walk-in", 0, DRAW_1, BONES),
    ("lava-sink", 13, DRAW_1, BONES),
    ("lava-pack", 1, EXERCISE, VAPORS),
    ("lava-drop", 3, EXERCISE, VAPORS),
    ("water-freeze", 0, EXERCISE, ZAP),
    ("water-pack-burn", 0, DOBUZZ, ZAP),
    ("ice-freeze", 0, EXERCISE, ZAP),
    ("ice-fire", 0, DOBUZZ, ZAP),
    ("ice-fire-trap", 0, DOBUZZ, ZAP),
];

#[test]
fn the_traces_of_water_lava_and_ice() {
    let mut bad = Vec::new();
    let all = AGREE.iter().map(|n| (*n, None));
    let stops = STOPS.iter().map(|s| (s.0, Some(s)));
    for (name, stop) in all.chain(stops) {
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

fn walk_east(w: &mut SimulationWorld) -> Vec<String> {
    act(w, ActionAst::Move(Direction::East))
}

fn east() -> Coord {
    at(HERO.0 + 1, HERO.1)
}

/// `walk::room` with `tile` east of a hero of 60 hit points; bad luck, so
/// that nothing escapes the water or the fire (C `Luck + 5 > rn2(20)`).
fn beside(tile: Tile) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    w.player_luck = -5;
    w.level.set_tile(east(), tile);
    let pid = w.player_id;
    let hero = &mut w.arena.actors[pid];
    (hero.hp, hero.max_hp) = (60, 60);
    w
}

/// The hero stands on `tile`, resists fire and walks on water, with `kinds`.
fn standing_on(tile: Tile, kinds: &[K]) -> (SimulationWorld, Vec<ItemId>) {
    let mut w = beside(tile);
    grant(&mut w, Prop::FireRes);
    grant(&mut w, Prop::Wwalking);
    put_hero(&mut w, east());
    let pid = w.player_id;
    let ids = kinds.iter().map(|k| give(&mut w, pid, *k)).collect();
    (w, ids)
}

/// Water all around, and one square of land out of reach.
fn flood(w: &mut SimulationWorld) {
    for x in 5..=30 {
        for y in 5..=15 {
            if at(x, y) != w.hero_coord() {
                w.level.set_tile(at(x, y), Tile::Pool);
            }
        }
    }
    w.level.set_tile(at(5, 5), Tile::Room);
}

fn melts_in(w: &mut SimulationWorld, c: Coord, turns: u64) {
    let spot = ObjectTimerTarget::Spot(c);
    w.start_object_timer(spot, ObjectTimerKind::MeltIceAway, turns)
        .unwrap();
}

fn wait(w: &mut SimulationWorld) -> Vec<String> {
    act(w, ActionAst::Wait)
}

const CRAWL: [&str; 2] = [
    "You try to crawl out of the water.",
    "Pheew!  That was close.",
];

/// The slip into water of a hero who neither swims nor walks on it.
const FALLS: [&str; 2] = ["You fall into the pool of water!", "You sink like a rock."];

fn drop_it(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let index = w.invent().iter().position(|i| *i == id).unwrap();
    let mut said = act(w, ActionAst::Drop(index));
    assert!(said.remove(0).starts_with("You drop "));
    said
}

fn has(said: &[String], line: &str) -> bool {
    said.iter().any(|l| l == line)
}

// C: trap.c drown, water_damage
#[test]
fn the_pack_gets_wet_and_the_hero_crawls_out() {
    let mut w = beside(Tile::Pool);
    let pid = w.player_id;
    let kinds = [
        K::SCR_FIRE,
        K::SPE_SLEEP,
        K::POT_HEALING,
        K::POT_ACID,
        K::SACK,
        K::OILSKIN_SACK,
        K::DAGGER,
    ];
    let ids = kinds.map(|k| give(&mut w, pid, k));
    let held = give(&mut w, pid, K::SCR_LIGHT);
    w.arena
        .set_location(held, ItemLocation::InContainer(ids[4]));
    let said = walk_east(&mut w);
    assert_eq!(said[..2], FALLS);
    assert_eq!(said[said.len() - 2..], CRAWL);
    assert!(has(&said, "Your dagger rusts!"));
    assert!(has(&said, "Some water gets into your bag!"));
    assert!(has(&said, "The water cannot get into your bag."));
    assert_eq!(w.otyp(ids[0]), Some(K::SCR_BLANK_PAPER));
    assert_eq!(w.otyp(ids[1]), Some(K::SPE_BLANK_PAPER));
    assert!(w.arena.items[ids[2]].obj.odiluted);
    assert!(!w.arena.items.contains_key(ids[3]));
    assert_eq!(w.otyp(held), Some(K::SCR_BLANK_PAPER));
    assert_eq!(w.arena.items[ids[6]].erosion, 1);
    assert_eq!(w.hero_coord().chebyshev_distance(east()), 1);
}

// C: trap.c emergency_disrobe: a cursed loadstone stays in the pack
#[test]
fn a_loaded_hero_leaves_gear_in_the_water_or_drowns() {
    for cursed in [false, true] {
        let mut w = beside(Tile::Room);
        let here = w.hero_coord();
        w.level.set_tile(here, Tile::Ice { was_moat: false });
        let pid = w.player_id;
        for _ in 0..4 {
            let stone = give(&mut w, pid, K::LOADSTONE);
            if cursed {
                w.arena.items[stone].buc = nethacked_sim::Buc::Cursed;
            }
        }
        melts_in(&mut w, here, 1);
        let said = wait(&mut w);
        let gear = "You dump some of your gear to lose weight...";
        assert_eq!(has(&said, gear), !cursed, "{said:?}");
        assert_eq!(has(&said, CRAWL[1]), !cursed);
        assert_eq!(has(&said, "But in vain."), cursed);
        assert_eq!(w.ending.game.is_some(), cursed);
        assert_eq!(w.arena.items_at_floor(here).is_empty(), cursed);
    }
}

// C: trap.c drown, rescued_from_terrain; end.c done
#[test]
fn no_way_out_of_the_water_is_death_or_life_saving() {
    for saved in [false, true] {
        let mut w = beside(Tile::Pool);
        flood(&mut w);
        let here = w.hero_coord();
        w.level.set_tile(here, Tile::Ice { was_moat: false });
        melts_in(&mut w, here, 1);
        if saved {
            let pid = w.player_id;
            let amulet = give(&mut w, pid, K::AMULET_OF_LIFE_SAVING);
            w.setworn(Some(amulet), nethacked_data::WornMask::W_AMUL);
        }
        let said = wait(&mut w);
        assert_eq!(said[0], "Some ice melts away.");
        assert_eq!(said[1..3], FALLS);
        assert_eq!(said[3], "You drown.");
        if saved {
            assert!(has(&said, "You find yourself on solid ground."));
            assert_eq!(w.hero_coord(), at(5, 5));
            assert!(w.ending.game.is_none() && !w.plight.uinwater);
        } else {
            let end = w.ending.game.as_ref().unwrap();
            assert_eq!(end.killer.name, "pool of water");
        }
    }
}

/// A master of teleportitis with teleport control walks into the pool: she
/// is asked where to, and nothing else happens before the answer.
fn sinks_and_is_asked() -> SimulationWorld {
    let mut w = beside(Tile::Pool);
    let pid = w.player_id;
    w.arena.actors[pid].level = 12;
    (w.player_pw, w.player_max_pw, w.player_nutrition) = (99, 99, 900);
    grant(&mut w, Prop::Teleport);
    grant(&mut w, Prop::TeleportControl);
    let turn = w.scheduler.turn;
    let said = walk_east(&mut w);
    assert_eq!(said[..2], FALLS);
    let asks = "Where do you want to be teleported?";
    assert_eq!(said[2..], ["You attempt a teleport spell.", asks]);
    assert!(matches!(w.pending, Some(PendingQuestion::Position(_))));
    assert_eq!((w.hero_coord(), w.scheduler.turn), (east(), turn));
    w
}

// C: trap.c:5127 drown, dotele(FALSE), then is_pool(u.ux, u.uy)
#[test]
fn a_drowning_hero_chooses_where_she_teleports_to() {
    let mut w = sinks_and_is_asked();
    let json = serde_json::to_string(&w).unwrap();
    let mut loaded: SimulationWorld = serde_json::from_str(&json).unwrap();
    let nutrition = w.player_nutrition;
    for w in [&mut w, &mut loaded] {
        let turn = w.scheduler.turn;
        let said = act(w, ActionAst::Answer(Reply::Position(at(10, 7))));
        assert_eq!(w.hero_coord(), at(10, 7), "{said:?}");
        assert!(!has(&said, CRAWL[0]) && !has(&said, "You drown."));
        assert!(w.pending.is_none() && !w.plight.uinwater);
        // the hunger of the spell, and the time of the step
        assert_eq!(w.player_nutrition, nutrition - 100);
        assert_eq!(w.scheduler.turn, turn + 1);
    }
}

// C: trap.c:5132 drown goes on when she is still in the water
#[test]
fn a_drowning_hero_who_escapes_the_question_crawls_or_drowns() {
    let mut w = sinks_and_is_asked();
    let json = serde_json::to_string(&w).unwrap();
    let mut w2: SimulationWorld = serde_json::from_str(&json).unwrap();
    let said = act(&mut w, ActionAst::Answer(Reply::Quit));
    assert_eq!(said[..2], CRAWL);
    assert_eq!(w.hero_coord().chebyshev_distance(east()), 1);
    flood(&mut w2);
    w2.level.set_tile(at(HERO.0, HERO.1), Tile::Pool);
    let said = act(&mut w2, ActionAst::Answer(Reply::Quit));
    assert_eq!(said[0], "You drown.");
    assert!(w2.ending.game.is_some());
}

// C: dothrow.c hurtle_step: "allow movement now so that drown() will give a
// chance to crawl out"; lava only passes under the one who flies over it
#[test]
fn a_push_into_water_and_over_lava() {
    let push = |tile| {
        let mut w = beside(tile);
        let mut events = Vec::new();
        w.hurtle(1, 0, 1, false, &mut events);
        (w, lines(&events))
    };
    let (w, said) = push(Tile::Pool);
    assert_eq!(said, [FALLS, CRAWL].concat());
    assert_eq!(w.hero_coord().chebyshev_distance(east()), 1);
    let (w, said) = push(Tile::Lava);
    assert_eq!(said, ["You move over some lava."]);
    assert_eq!(w.hero_coord(), east());
}

// C: hack.c domove_core, swim_move_danger
#[test]
fn a_step_beside_water_she_sees() {
    let mut w = beside(Tile::Pool);
    w.level.memory.insert(east(), Default::default());
    let turn = w.scheduler.turn;
    let said = walk_east(&mut w);
    assert_eq!(said[0], "You avoid stepping into the pool of water.");
    assert_eq!(
        (w.hero_coord(), w.scheduler.turn),
        (at(HERO.0, HERO.1), turn)
    );
}

// C: trap.c lava_effects
#[test]
fn a_walk_into_lava() {
    let mut w = beside(Tile::Lava);
    let said = walk_east(&mut w);
    let dies = ["You fall into the molten lava!", "You burn to a crisp..."];
    assert_eq!(said[..2], dies);
    assert_eq!(w.ending.game.as_ref().unwrap().killer.name, "molten lava");

    let mut w = beside(Tile::Lava);
    grant(&mut w, Prop::FireRes);
    let said = walk_east(&mut w);
    let sinks = "You sink into the molten lava, but it only burns slightly!";
    assert_eq!(said, [sinks]);
    // rn1(4, 4) + ((rn1(4, 12)) << 8), less the turn's own sink_into_lava
    let (low, high) = (w.plight.utrap & 0xff, w.plight.utrap >> 8);
    assert!((4..8).contains(&low) && (11..15).contains(&high));

    let mut w = beside(Tile::Lava);
    grant(&mut w, Prop::Wwalking);
    assert_eq!(walk_east(&mut w), ["The lava here burns you!"]);
    let hp = w.arena.actors[w.player_id].hp;
    assert!((24..=54).contains(&hp), "d(6, 6) of 60: {hp}");
}

// C: do.c flooreffects; trap.c lava_damage, fire_damage
#[test]
fn what_is_dropped_in_lava_burns() {
    let kinds = [
        (K::SCR_LIGHT, "catches fire and burns."),
        (K::SPE_SLEEP, "catches fire and burns."),
        (K::POT_HEALING, "boils and explodes."),
        (K::POT_OIL, "ignites and explodes."),
        (K::BOW, "You see a +0 bow hit lava and burn up!"),
        (K::DAGGER, ""),
        (K::SCR_FIRE, ""),
        (K::WAN_FIRE, ""),
        (K::LARGE_BOX, "The large box catches fire and burns."),
    ];
    let (mut w, ids) = standing_on(Tile::Lava, &kinds.map(|k| k.0));
    let held = drop_at(&mut w, at(1, 1), K::SCR_LIGHT);
    w.arena
        .set_location(held, ItemLocation::InContainer(ids[8]));
    for ((_, line), id) in kinds.iter().zip(&ids) {
        let said = drop_it(&mut w, *id);
        let burns = said.first().is_some_and(|l| l.ends_with(line));
        assert_eq!(burns, !line.is_empty(), "{said:?}");
        assert_eq!(w.arena.items.contains_key(*id), line.is_empty());
        if *id == ids[8] {
            assert_eq!(said[1], "Its contents fall out.");
        }
    }
    assert!(!w.arena.items.contains_key(held));
}

// C: do.c flooreffects; trap.c water_damage, pot_acid_damage
#[test]
fn what_is_dropped_in_water_gets_wet() {
    let kinds = [K::SCR_LIGHT, K::POT_HEALING, K::POT_ACID, K::DAGGER];
    let (mut w, ids) = standing_on(Tile::Pool, &kinds);
    let said: Vec<_> = ids.iter().map(|id| drop_it(&mut w, *id)).collect();
    let boom = said[2].iter().any(|l| l.ends_with("potion explodes!"));
    assert!(boom && !w.arena.items.contains_key(ids[2]), "{said:?}");
    assert_eq!(w.otyp(ids[0]), Some(K::SCR_BLANK_PAPER));
    assert!(w.arena.items[ids[1]].obj.odiluted);
    assert_eq!(w.arena.items[ids[3]].erosion, 1);
}

// C: hack.c pooleffects, switch_terrain
#[test]
fn under_water_and_in_the_wall_of_water() {
    let under = ["But you aren't drowning.", "You touch bottom."];
    let mut w = beside(Tile::Pool);
    grant(&mut w, Prop::MagicalBreathing);
    let said = walk_east(&mut w);
    let falls = ["You fall into the pool of water.", FALLS[1]];
    assert_eq!(said, [falls, under].concat());
    assert!(w.plight.uinwater);
    let west = ActionAst::Move(Direction::West);
    assert_eq!(act(&mut w, west), ["You are back on solid ground."]);
    assert!(!w.plight.uinwater);

    let mut w = beside(Tile::Water);
    for p in [Prop::MagicalBreathing, Prop::Levitation, Prop::Flying] {
        grant(&mut w, p);
    }
    let blocked = ["You can't levitate in here.", "You can't fly in here."];
    let said = walk_east(&mut w);
    assert_eq!(said[..2], blocked);
    assert_eq!(said[2], "You plunge into the wall of water.");
    assert_eq!(said[3..], under);
}

// C: zap.c zap_over_floor; a ray of a monster's wand
#[test]
fn rays_freeze_melt_and_boil() {
    let (pool, moat) = (Tile::Ice { was_moat: false }, Tile::Ice { was_moat: true });
    let cases = [
        (ZT_COLD, Tile::Pool, pool, "The water freezes."),
        (
            ZT_COLD,
            Tile::Moat,
            moat.clone(),
            "The moat is bridged with ice!",
        ),
        (
            ZT_COLD,
            Tile::Lava,
            Tile::Room,
            "The lava cools and solidifies.",
        ),
        (
            ZT_COLD,
            Tile::Water,
            Tile::Water,
            "The water freezes for a moment.",
        ),
        (ZT_FIRE, moat, Tile::Moat, "The ice crackles and melts."),
        (ZT_FIRE, Tile::Pool, Tile::Room, "The water evaporates."),
        (ZT_FIRE, Tile::Moat, Tile::Moat, "Some water evaporates."),
    ];
    for (ray, before, after, line) in cases {
        let boils = ray == ZT_FIRE && before == Tile::Pool;
        let mut w = beside(before);
        let mut events = Vec::new();
        let start = at(HERO.0 + 1, HERO.1 - 3);
        w.buzz(-30 - ray, 6, start, 0, 1, &mut events);
        // zap.c:5183-5207 `msggiven`: steam that reaches her says so instead
        let said = |x: &str| lines(&events).iter().any(|l| l == x);
        let steam = line.contains("evaporates") && said("You are enveloped in a cloud of steam!");
        assert_ne!(said(line), steam, "{line}");
        assert_eq!(*w.level.get_tile(east()), after, "{line}");
        let trap = w.level.traps.get(&east()).map(|t| t.trap_type);
        assert_eq!(trap, boils.then_some(TrapType::Pit));
    }
}

// C: zap.c zap_over_floor, fountain.c dryup: one time in three
#[test]
fn a_ray_of_fire_boils_a_fountain_and_may_dry_it_up() {
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    let base = beside(fountain.clone());
    let mut dry = 0;
    for seed in 0..90 {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let mut events = Vec::new();
        let start = at(HERO.0 + 1, HERO.1 - 3);
        w.buzz(-30 - ZT_FIRE, 6, start, 0, 1, &mut events);
        let steam = "Steam billows from the fountain.";
        assert!(lines(&events).iter().any(|l| l == steam));
        match w.level.get_tile(east()) {
            Tile::Room => dry += 1,
            tile => assert_eq!(*tile, fountain),
        }
    }
    assert!((15..=45).contains(&dry), "{dry} of 90");
}

// C: zap.c melt_ice_away, melt_ice; a world saved between keeps the timer
#[test]
fn ice_melts_under_the_hero_on_the_same_turn_after_a_load() {
    let mut w = beside(Tile::Room);
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Ice { was_moat: true });
    melts_in(&mut w, here, 3);
    let json = serde_json::to_string(&w).unwrap();
    let back: SimulationWorld = serde_json::from_str(&json).unwrap();
    for mut w in [w, back] {
        assert!(wait(&mut w).is_empty());
        assert!(wait(&mut w).is_empty());
        let said = wait(&mut w);
        assert_eq!(said[0], "Some ice melts away.");
        assert_eq!(said[1], "You fall into the moat!");
        assert_eq!(said[said.len() - 2..], CRAWL);
        assert_eq!(*w.level.get_tile(here), Tile::Moat);
    }
}

// C: zap.c melt_ice; trap.c trap_ice_effects; mon.c minliquid
#[test]
fn ice_melts_under_a_trapped_monster() {
    let mut w = beside(Tile::Ice { was_moat: false });
    let gnome = spawn(&mut w, M::GNOME, east());
    let m = &mut w.arena.actors[gnome].mon;
    (m.mtrapped, m.mcanmove) = (true, false);
    set_trap(&mut w, east(), TrapType::Web);
    melts_in(&mut w, east(), 1);
    let said = wait(&mut w);
    assert_eq!(said, ["Some ice melts away.", "The gnome drowns."]);
    assert!(w.level.traps.is_empty());
}

// C: zap.c melt_ice; do.c boulder_hits_pool: rn2(10) of water, 90% fill it
#[test]
fn a_boulder_on_melting_ice_settles() {
    let mut w = beside(Tile::Ice { was_moat: false });
    let boulder = drop_at(&mut w, east(), K::BOULDER);
    melts_in(&mut w, east(), 1);
    let said = wait(&mut w);
    assert_eq!(said[..2], ["Some ice melts away.", "A boulder settles..."]);
    let fills = "There is a large splash as the boulder fills the pool of water.";
    let sinks = "There is a large splash as the boulder falls into the pool of water.";
    let filled = *w.level.get_tile(east()) == Tile::Room;
    assert_eq!(said[2], if filled { fills } else { sinks });
    assert_eq!(has(&said, "It sinks without a trace!"), !filled);
    assert!(!w.arena.items.contains_key(boulder));
}

// C: mkobj.c obj_timer_checks: ROT_ICE_ADJUSTMENT 2
#[test]
fn a_corpse_on_ice_rots_half_as_fast() {
    let (mut w, ids) = standing_on(Tile::Ice { was_moat: false }, &[K::CORPSE]);
    let target = ObjectTimerTarget::Active(ids[0]);
    w.start_object_timer(target, ObjectTimerKind::RotCorpse, 100)
        .unwrap();
    let dropped = w.scheduler.turn;
    let due = |w: &SimulationWorld| {
        let mut all = w.object_timers.entries().iter();
        all.find(|t| t.target == target).unwrap().due
    };
    drop_it(&mut w, ids[0]);
    assert_eq!(due(&w), dropped + 200);
    let left = due(&w) - w.scheduler.turn;
    let picked = w.scheduler.turn;
    act(&mut w, ActionAst::PickUp);
    assert_eq!(w.invent(), ids);
    assert_eq!(due(&w), picked + left / 2);
}
