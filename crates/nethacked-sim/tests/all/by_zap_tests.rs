//! M4 repair of I3: what a zap teaches (C `zap.c weffects`, `zapnodir`,
//! `bhitm`, `bhit` and `zap_map`, each calling `learnwand`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId};
use nethacked_sim::{ActionAst, Attr, Buc, GameEvent, SimulationWorld, ALL_WORN};
use nethacked_sim::{Coord, Direction, Tile};
use nethacked_types::DoorState;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/turn.rs"]
mod turn;

pub(super) const HERO: Coord = Coord::new_unchecked(20, 10);
pub(super) const NEXT: Coord = Coord::new_unchecked(21, 10);
/// The nearest range of `bhit`, 6, does not reach it; the seed of `hero` does.
const DOOR: Coord = Coord::new_unchecked(27, 10);

/// A Valkyrie, who knows no wand, alone in an open room with an empty pack.
pub(super) fn hero() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..Default::default()
    };
    let mut w = one_hero::with(6, config);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    w.arena.items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERO;
    w.progress.attr_base[Attr::Wis.index()] = 10;
    w.progress.attr_exercise = [0; 6];
    turn::quiet(&mut w);
    w
}

/// A carried wand of four charges; the hero has looked at it or not.
pub(super) fn wand(w: &mut SimulationWorld, kind: K, dknown: bool) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .unwrap();
    item.enchantment = 4;
    item.obj.dknown = dknown;
    w.arena.spawn_item(item)
}

pub(super) fn zap(w: &mut SimulationWorld, id: ItemId, dir: Direction) -> Vec<GameEvent> {
    let carried = w.arena.items_carried_by(w.player_id);
    let index = carried.iter().position(|c| *c == id).unwrap();
    w.step_player_action(ActionAst::ZapSelectedWand {
        item_index: index as u32,
        expected_item: Some(id),
        dir,
        energy: 6,
    })
}

/// A monster that stands still at `NEXT` and survives a zap.
fn target(w: &mut SimulationWorld) -> ActorId {
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let mut mon = w
        .ruleset
        .create_monster_record_by_id(M::GIANT_ANT, NEXT, &mut rng)
        .unwrap();
    (mon.hp, mon.max_hp, mon.speed, mon.movement) = (500, 500, 0, 0);
    w.arena.spawn_actor(mon)
}

fn blind(w: &mut SimulationWorld) {
    w.hero.afflictions.transient.blinded = 10;
}

fn closed_door(w: &mut SimulationWorld) {
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(DOOR, door);
}

#[test]
fn a_seen_ray_teaches_every_wand_of_its_type_once() {
    for kind in [
        K::WAN_MAGIC_MISSILE,
        K::WAN_FIRE,
        K::WAN_COLD,
        K::WAN_SLEEP,
        K::WAN_DEATH,
        K::WAN_LIGHTNING,
    ] {
        let mut w = hero();
        let first = wand(&mut w, kind, true);
        let other = wand(&mut w, kind, true);
        let stranger = wand(&mut w, K::WAN_OPENING, true);
        let urexp = w.progress.urexp;
        assert!(!w.oc_name_known(kind));
        zap(&mut w, first, Direction::East);
        assert!(w.oc_name_known(kind), "{kind:?}");
        // the type is known, so every wand of it is, and no other wand
        let definition = |id: ItemId| w.arena.items[id].definition.clone();
        assert_eq!(definition(first), definition(other));
        assert_ne!(definition(first), definition(stranger));
        assert!(!w.oc_name_known(K::WAN_OPENING));
        // more_experienced(0, 10) only while the type was unknown
        assert_eq!(w.progress.urexp, urexp + 10, "{kind:?}");
        zap(&mut w, other, Direction::East);
        assert_eq!(w.progress.urexp, urexp + 10, "{kind:?}");
    }
}

#[test]
fn a_ray_from_a_wand_never_seen_names_nothing() {
    let mut w = hero();
    let id = wand(&mut w, K::WAN_FIRE, false);
    blind(&mut w);
    let urexp = w.progress.urexp;
    zap(&mut w, id, Direction::East);
    assert!(!w.oc_name_known(K::WAN_FIRE));
    // C weffects: the points ask only whether the type was unknown
    assert_eq!(w.progress.urexp, urexp + 10);
    // seen before she went blind, the wand is known by its ray
    let id = wand(&mut w, K::WAN_FIRE, true);
    zap(&mut w, id, Direction::East);
    assert!(w.oc_name_known(K::WAN_FIRE));
    // and with her sight the wand she zaps is looked at first
    let mut w = hero();
    let id = wand(&mut w, K::WAN_COLD, false);
    zap(&mut w, id, Direction::East);
    assert!(w.oc_name_known(K::WAN_COLD) && w.arena.items[id].obj.dknown);
}

#[test]
fn zapping_herself_is_not_weffects() {
    let mut w = hero();
    let id = wand(&mut w, K::WAN_FIRE, true);
    let (urexp, t0) = (w.progress.urexp, w.scheduler.turn);
    let mut rng = w.rng.clone();
    zap(&mut w, id, Direction::None);
    // not modelled: zapyourself (M7); no ray flew and nothing was exercised
    assert!(!w.oc_name_known(K::WAN_FIRE));
    assert_eq!(w.progress.urexp, urexp);
    turn::hero_turns(&mut rng, &w, t0, w.scheduler.turn - t0);
    assert_eq!(w.rng, rng);
}

#[test]
fn striking_teaches_who_sees_the_blow() {
    let mut w = hero();
    let id = wand(&mut w, K::WAN_STRIKING, true);
    target(&mut w);
    let urexp = w.progress.urexp;
    zap(&mut w, id, Direction::East);
    assert!(w.oc_name_known(K::WAN_STRIKING));
    // bhitm only calls learnwand: no points
    assert_eq!(w.progress.urexp, urexp);

    let mut w = hero();
    let id = wand(&mut w, K::WAN_STRIKING, true);
    let mon = target(&mut w);
    blind(&mut w);
    zap(&mut w, id, Direction::East);
    assert!(w.arena.actors[mon].hp < 500, "the blow landed");
    assert!(!w.oc_name_known(K::WAN_STRIKING));
}

#[test]
fn a_breaking_door_is_seen_or_heard() {
    for (sees, hears, learns) in [
        (true, true, true),
        (true, false, true),
        (false, true, true),
        (false, false, false),
    ] {
        let mut w = hero();
        let id = wand(&mut w, K::WAN_STRIKING, true);
        closed_door(&mut w);
        if !sees {
            blind(&mut w);
        }
        if !hears {
            w.set_itimeout(Prop::Deaf, 10);
        }
        zap(&mut w, id, Direction::East);
        let shut = DoorState::Closed;
        let tile = w.level.get_tile(DOOR);
        assert!(!matches!(tile, Tile::Door { state, .. } if *state == shut));
        let known = w.oc_name_known(K::WAN_STRIKING);
        assert_eq!(known, learns, "sees {sees}, hears {hears}");
    }
}

/// C `zap_map`: a drawbridge that falls needs no eyes.
#[test]
fn a_destroyed_drawbridge_teaches_even_the_blind() {
    let mut w = hero();
    let id = wand(&mut w, K::WAN_STRIKING, true);
    drawbridge(&mut w, NEXT, true);
    blind(&mut w);
    let urexp = w.progress.urexp;
    zap(&mut w, id, Direction::East);
    assert_eq!(*w.level.get_tile(NEXT), Tile::Moat);
    assert!(w.oc_name_known(K::WAN_STRIKING));
    assert_eq!(w.progress.urexp, urexp);
}

/// The bridge on `span`, down if `open`, with its portcullis `gate` to the east of it.
pub(super) fn drawbridge(w: &mut SimulationWorld, span: Coord, open: bool) -> Coord {
    let gate = span.step(Direction::East).unwrap();
    let state = DoorState::NoDoor;
    let wall = match open {
        true => Tile::Door {
            state,
            trapped: false,
        },
        false => Tile::DrawbridgeWall,
    };
    w.level.set_tile(span, Tile::drawbridge_of(open, 2)); // DB_EAST
    w.level.set_tile(gate, wall);
    gate
}

/// GR24-1. C `zap_map`: the span of a raised bridge is no target. The bolt flies on over it, and
/// strikes who swims there.
// C: zap.c zap_map, bhit
#[test]
fn a_bolt_across_a_raised_drawbridge_leaves_it() {
    let span = NEXT.step(Direction::South).unwrap();
    for swims in [false, true] {
        let mut w = hero();
        let id = wand(&mut w, K::WAN_STRIKING, true);
        let gate = drawbridge(&mut w, span, false);
        let mon = target(&mut w);
        let beyond = span.step(Direction::SouthEast).unwrap();
        w.arena.actors[mon].coord = if swims { span } else { beyond };
        zap(&mut w, id, Direction::SouthEast);
        assert_eq!(*w.level.get_tile(span), Tile::drawbridge_of(false, 2));
        assert_eq!(*w.level.get_tile(gate), Tile::DrawbridgeWall);
        assert!(w.arena.actors[mon].hp < 500, "struck, swims {swims}");
    }
    let mut w = hero();
    let id = wand(&mut w, K::WAN_STRIKING, true);
    drawbridge(&mut w, span, false);
    zap(&mut w, id, Direction::SouthEast);
    assert!(!w.oc_name_known(K::WAN_STRIKING));
}

/// C `zap_map`: the portcullis is a target, raised or down, and so is the span of a lowered
/// bridge; the bolt flies on past what it broke.
// C: zap.c zap_map, bhit
#[test]
fn a_bolt_breaks_a_drawbridge_at_its_span_or_its_portcullis() {
    let ahead = NEXT.step(Direction::East).unwrap();
    // straight at the raised bridge, at the lowered one, and across the open gate alone
    for (open, span, dir) in [
        (false, NEXT, Direction::East),
        (false, ahead, Direction::East),
        (true, NEXT, Direction::East),
        (
            true,
            HERO.step(Direction::North).unwrap(),
            Direction::NorthEast,
        ),
    ] {
        // the debris takes the bolt with it (explode.c scatter moves bhitpos), and it may miss
        let mut struck = 0;
        for seed in 0..40 {
            let mut w = hero();
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            let id = wand(&mut w, K::WAN_STRIKING, true);
            let gate = drawbridge(&mut w, span, open);
            let mon = target(&mut w);
            let past = gate.step(dir).unwrap();
            w.arena.actors[mon].coord = past;
            zap(&mut w, id, dir);
            assert_eq!(*w.level.get_tile(span), Tile::Moat, "{open} {span:?}");
            assert!(matches!(w.level.get_tile(gate), Tile::Door { .. }));
            assert!(w.oc_name_known(K::WAN_STRIKING));
            struck += u32::from(w.arena.actors[mon].hp < 500);
        }
        assert!(struck > 0, "{open} {span:?}");
    }
}

/// GR24-9. C `bhit`: `closed_door` is asked after `doorlock` broke the door, so the bolt flies on:
/// it breaks a second door too, and strikes who stands behind them.
// C: zap.c bhit, lock.c doorlock
#[test]
fn a_bolt_flies_on_through_the_doors_it_breaks() {
    let behind = |n: usize| Coord::new_unchecked(NEXT.x + n, NEXT.y);
    for state in [DoorState::Closed, DoorState::Locked] {
        let mut w = hero();
        let id = wand(&mut w, K::WAN_STRIKING, true);
        for at in [NEXT, behind(2)] {
            let trapped = false;
            w.level.set_tile(at, Tile::Door { state, trapped });
        }
        let mon = target(&mut w);
        w.arena.actors[mon].coord = behind(3);
        zap(&mut w, id, Direction::East);
        for at in [NEXT, behind(2)] {
            let tile = w.level.get_tile(at);
            let state = DoorState::Broken;
            assert!(matches!(tile, Tile::Door { state: s, .. } if *s == state));
        }
        assert!(w.arena.actors[mon].hp < 500, "struck behind {state:?}");
    }
    // a wall behind the door stops it
    let mut w = hero();
    let id = wand(&mut w, K::WAN_STRIKING, true);
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(NEXT, door);
    w.level.set_tile(behind(1), Tile::Stone);
    let mon = target(&mut w);
    w.arena.actors[mon].coord = behind(2);
    zap(&mut w, id, Direction::East);
    assert_eq!(w.arena.actors[mon].hp, 500);
}

/// C dbridge.c:924-929 `destroy_drawbridge`: the boulder on it falls after it,
/// and fills the moat or sinks.
#[test]
fn a_boulder_goes_down_with_the_drawbridge() {
    let mut w = hero();
    let id = wand(&mut w, K::WAN_STRIKING, true);
    drawbridge(&mut w, NEXT, true);
    let floor = ItemLocation::Floor(NEXT);
    let boulder = w
        .ruleset
        .create_item_record_by_id(K::BOULDER, floor, Buc::Uncursed)
        .unwrap();
    let boulder = w.arena.spawn_item(boulder);
    zap(&mut w, id, Direction::East);
    assert!(!w.arena.items.contains_key(boulder));
}

#[test]
fn a_polymorph_must_be_seen_for_what_it_is() {
    for (sees, hallucinates) in [(true, false), (false, false), (true, true)] {
        let mut w = hero();
        let id = wand(&mut w, K::WAN_POLYMORPH, true);
        let mon = target(&mut w);
        if !sees {
            blind(&mut w);
        }
        if hallucinates {
            w.hero.afflictions.transient.hallucinating = 10;
        }
        zap(&mut w, id, Direction::East);
        assert_ne!(w.arena.actors[mon].name, "giant ant");
        let known = w.oc_name_known(K::WAN_POLYMORPH);
        assert_eq!(known, sees && !hallucinates, "{sees} {hallucinates}");
    }
}

#[test]
fn a_zap_that_shows_nothing_teaches_nothing() {
    for (kind, mon) in [
        (K::WAN_STRIKING, false),
        (K::WAN_POLYMORPH, false),
        (K::WAN_OPENING, false),
        (K::WAN_NOTHING, false),
        (K::WAN_NOTHING, true),
        (K::WAN_TELEPORTATION, false),
    ] {
        let mut w = hero();
        let id = wand(&mut w, kind, true);
        if mon {
            target(&mut w);
        }
        let urexp = w.progress.urexp;
        zap(&mut w, id, Direction::East);
        assert!(!w.oc_name_known(kind), "{kind:?} {mon}");
        assert_eq!(w.progress.urexp, urexp, "{kind:?} {mon}");
    }
}

#[test]
fn secret_door_detection_needs_only_a_wand_once_seen() {
    for (dknown, sees) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut w = hero();
        let id = wand(&mut w, K::WAN_SECRET_DOOR_DETECTION, dknown);
        if !sees {
            blind(&mut w);
        }
        let urexp = w.progress.urexp;
        zap(&mut w, id, Direction::East);
        // zapnodir asks obj->dknown before learnwand could look at the wand
        let known = w.oc_name_known(K::WAN_SECRET_DOOR_DETECTION);
        assert_eq!(known, dknown, "{dknown} {sees}");
        let points = if dknown { 10 } else { 0 };
        assert_eq!(w.progress.urexp, urexp + points, "{dknown} {sees}");
    }
}

#[test]
fn create_monster_is_known_by_the_monster_that_appears() {
    for (dknown, sees, learns) in [
        (true, true, true),
        (true, false, false),
        (false, true, false),
    ] {
        let mut w = hero();
        w.moveloop.debug_mongen = false; // C makemon makes nothing under it
        let id = wand(&mut w, K::WAN_CREATE_MONSTER, dknown);
        if !sees {
            blind(&mut w);
        }
        zap(&mut w, id, Direction::East);
        assert!(w.arena.actors.len() > 1, "a monster was made");
        let known = w.oc_name_known(K::WAN_CREATE_MONSTER);
        assert_eq!(known, learns, "{dknown} {sees}");
    }
}

#[test]
fn a_wish_teaches_its_wand() {
    for dknown in [true, false] {
        let mut w = hero();
        wand(&mut w, K::WAN_WISHING, dknown);
        let urexp = w.progress.urexp;
        w.step_player_action(ActionAst::Wish("dagger".into()));
        assert_eq!(w.oc_name_known(K::WAN_WISHING), dknown);
        let points = if dknown { 10 } else { 0 };
        assert_eq!(w.progress.urexp, urexp + points);
    }
}

/// C `weffects` starts with `exercise(A_WIS, TRUE)`, one `rn2(19)` before the
/// effect draws: the zap equals one that draws nothing for Wisdom, from a
/// generator a draw further.
#[test]
fn a_zap_exercises_wisdom_before_its_effect() {
    let (mut gains, mut misses) = (0, 0);
    for seed in 0..40 {
        for kind in [K::WAN_CREATE_MONSTER, K::WAN_OPENING, K::WAN_FIRE] {
            let mut w = hero();
            let id = wand(&mut w, kind, true);
            w.progress.attr_exercise[Attr::Wis.index()] = 50;
            w.makeknown(kind); // nothing left to learn, nothing to exercise
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            let mut capped = w.clone();
            w.progress.attr_exercise[Attr::Wis.index()] = 0;
            let gained = capped.rng.random_range(0..19u32) > 10;

            zap(&mut w, id, Direction::East);
            zap(&mut capped, id, Direction::East);

            assert_eq!(w.rng, capped.rng, "{kind:?} {seed}");
            let coords = |w: &SimulationWorld| -> Vec<Coord> {
                w.arena.actors.values().map(|a| a.coord).collect()
            };
            assert_eq!(coords(&w), coords(&capped), "{kind:?} {seed}");
            let aexe = w.progress.attr_exercise[Attr::Wis.index()];
            assert_eq!(aexe, i8::from(gained), "{kind:?} {seed}");
            gains += usize::from(gained);
            misses += usize::from(!gained);
        }
    }
    assert!(gains > 0 && misses > 0);
}
