//! The hero's kick: by the lines of C's dokick.c and zap.c that the traces
//! box-kick, fall-kick, bars-walk, fountain-kick, sink-kick, throne-kick and
//! grave-kick do not reach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::progress::{A_CON, A_DEX, A_STR};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Coord, DoorState, Locale, Tile, TrapType};
use rand::SeedableRng;

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::p1_pay_tests::store;
use walk::{at, drop_at, grant, room, set_trap, spawn, HERO};

const EAST: Coord = Coord::new_unchecked(HERO.0 + 1, HERO.1);

fn east(n: usize) -> Coord {
    at(HERO.0 + n, HERO.1)
}

fn strong(seed: u64) -> SimulationWorld {
    let mut w = room();
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    w.progress.attr_base[A_STR] = 125; // C's encoding of St 25
    w.progress.attr_base[A_DEX] = 18;
    w.progress.attr_base[A_CON] = 18;
    w
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

fn kick(w: &mut SimulationWorld, at: Coord) -> Vec<String> {
    lines(&w.step_player_action(ActionAst::Kick(at)))
}

fn has(lines: &[String], part: &str) -> bool {
    lines.iter().any(|l| l.contains(part))
}

fn place(w: &SimulationWorld, id: ItemId) -> Option<Coord> {
    match w.arena.items.get(id)?.location {
        ItemLocation::Floor(c) => Some(c),
        _ => None,
    }
}

fn door(w: &mut SimulationWorld, state: DoorState, trapped: bool) {
    w.level.set_tile(EAST, Tile::Door { state, trapped });
}

/// The first world of a hundred in which `good` holds after one kick east.
fn some_kick(
    set: impl Fn(&mut SimulationWorld),
    good: impl Fn(&SimulationWorld, &[String]) -> bool,
) -> (SimulationWorld, Vec<String>) {
    (0..100)
        .find_map(|seed| {
            let mut w = strong(seed);
            set(&mut w);
            let said = kick(&mut w, EAST);
            good(&w, &said).then_some((w, said))
        })
        .expect("one kick of a hundred")
}

// C: dokick.c really_kick_object; zap.c bhit
#[test]
fn a_light_thing_flies_and_is_drawn_on_its_way() {
    let mut w = strong(1);
    let dagger = drop_at(&mut w, EAST, K::DAGGER);
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Kick(EAST));
    assert!(has(&lines(&events), "You kick a"), "{:?}", lines(&events));
    // range 25 / 2 - 0 = 12, from the square in front of her; the wall of
    // the room at column 31 stops it
    assert_eq!(place(&w, dagger), Some(at(30, HERO.1)));
    let squares = events.iter().find_map(|e| match e {
        GameEvent::FlightDrawn { squares, .. } => Some(squares.clone()),
        _ => None,
    });
    let way: Vec<Coord> = (2..=10).map(east).collect();
    assert_eq!(squares, Some(way));
    assert!(w.scheduler.turn > turn, "the kick takes a turn");
    assert_eq!(w.kickedloc, Some(EAST), "pets keep off the square");
}

// C: dokick.c really_kick_object: one of a stack
#[test]
fn one_of_a_stack_goes() {
    let mut w = strong(2);
    let pile = drop_at(&mut w, EAST, K::DAGGER);
    w.arena.items[pile].quantity = 5;
    kick(&mut w, EAST);
    assert_eq!(w.arena.items[pile].quantity, 4);
    assert_eq!(place(&w, pile), Some(EAST));
    let far = w.arena.items_at_floor(at(30, HERO.1));
    assert_eq!(far.len(), 1);
    assert_eq!(w.arena.items[far[0]].quantity, 1);
}

// C: dokick.c really_kick_object: range < 2
#[test]
fn a_heavy_thing_and_a_boulder_do_not_move() {
    let mut w = strong(3);
    let anvil = drop_at(&mut w, EAST, K::HEAVY_IRON_BALL);
    w.arena.items[anvil].weight = 480;
    let said = kick(&mut w, EAST);
    assert_eq!(place(&w, anvil), Some(EAST));
    assert!(has(&said, "Thump!"), "{said:?}");
    let mut w = strong(3);
    drop_at(&mut w, EAST, K::BOULDER);
    let hp = w.arena.actors[w.player_id].hp;
    let said = kick(&mut w, EAST);
    assert!(has(&said, "Ouch!  That hurts!"), "{said:?}");
    assert!(w.arena.actors[w.player_id].hp < hp);
}

// C: dokick.c really_kick_object: hero_breaks
#[test]
fn a_potion_breaks_where_it_lies() {
    let mut w = strong(4);
    let potion = drop_at(&mut w, EAST, K::POT_WATER);
    kick(&mut w, EAST);
    assert!(!w.arena.items.contains_key(potion));
}

// C: dokick.c really_kick_object: a pit, a web
#[test]
fn what_lies_in_a_pit_is_out_of_reach() {
    for (trap, word) in [(TrapType::Pit, "in a pit!"), (TrapType::Web, "in a web!")] {
        let mut w = strong(5);
        let dagger = drop_at(&mut w, EAST, K::DAGGER);
        set_trap(&mut w, EAST, trap);
        let said = kick(&mut w, EAST);
        assert!(has(&said, word), "{said:?}");
        assert_eq!(place(&w, dagger), Some(EAST));
        assert!(w.level.traps[&EAST].tseen);
    }
}

// C: dokick.c really_kick_object: breakchestlock, chest_trap
#[test]
fn a_locked_box_breaks_open() {
    let boxed = |w: &mut SimulationWorld| {
        let b = drop_at(w, EAST, K::LARGE_BOX);
        w.arena.items[b].locked = true;
    };
    let (w, said) = some_kick(boxed, |_, said| has(said, "You break open the lock!"));
    let b = w.arena.items_at_floor(EAST)[0];
    assert!(!w.arena.items[b].locked && w.arena.items[b].obj.obroken);
    assert!(has(&said, "large box."), "{said:?}");
}

// C: dokick.c really_kick_object: flyingcoinmsg, scatter
#[test]
fn a_heap_of_coins_flies_apart() {
    let mut w = strong(6);
    let gold = drop_at(&mut w, EAST, K::GOLD_PIECE);
    w.arena.items[gold].quantity = 50;
    let said = kick(&mut w, EAST);
    assert!(has(&said, "Thwwpingg!") && has(&said, "coins"), "{said:?}");
    let coins = |c: Coord| -> u32 {
        let pile = w.arena.items_at_floor(c).into_iter();
        pile.map(|i| w.arena.items[i].quantity).sum()
    };
    let all: u32 = (5..=30)
        .flat_map(|x| (5..=15).map(move |y| at(x, y)))
        .map(coins)
        .sum();
    assert_eq!(all, 50, "no coin is lost");
    assert!(coins(EAST) < 50);
}

// C: dothrow.c thitmonst: HMON_KICKED
#[test]
fn a_kicked_thing_hits_a_monster_or_falls_by_it() {
    let far = |w: &mut SimulationWorld| {
        drop_at(w, EAST, K::DAGGER);
        let newt = spawn(w, M::NEWT, east(3));
        w.arena.actors[newt].mon.msleeping = true;
    };
    let (_, hit) = some_kick(far, |_, said| has(said, "kill"));
    assert!(has(&hit, "newt"), "{hit:?}");
    let (_, miss) = some_kick(far, |_, said| has(said, "misses"));
    assert!(has(&miss, "newt"), "{miss:?}");
}

// C: zap.c bhit: a web, a pool
#[test]
fn a_web_and_a_pool_stop_the_flight() {
    let web = |w: &mut SimulationWorld| {
        drop_at(w, EAST, K::DAGGER);
        set_trap(w, east(3), TrapType::Web);
    };
    let (w, _) = some_kick(web, |_, said| has(said, "gets stuck in a web!"));
    assert_eq!(w.arena.items_at_floor(east(3)).len(), 1);
    let mut w = strong(7);
    let dagger = drop_at(&mut w, EAST, K::DAGGER);
    w.level.set_tile(east(4), Tile::Pool);
    kick(&mut w, EAST);
    assert_eq!(place(&w, dagger), Some(east(4)));
}

// C: dokick.c kick_door
#[test]
fn a_door_holds_or_crashes_open() {
    let locked = |w: &mut SimulationWorld| door(w, DoorState::Locked, false);
    let (w, _) = some_kick(locked, |_, said| has(said, "it crashes open!"));
    let broken = Tile::Door {
        state: DoorState::Broken,
        trapped: false,
    };
    assert_eq!(*w.level.get_tile(EAST), broken);
    let (w, _) = some_kick(locked, |_, said| has(said, "it shatters to pieces!"));
    assert!(matches!(
        w.level.get_tile(EAST),
        Tile::Door {
            state: DoorState::NoDoor,
            ..
        }
    ));
    let (w, _) = some_kick(locked, |_, said| {
        has(said, "Whammm!!") || has(said, "Thwack!!")
    });
    assert!(w.level.get_tile(EAST).is_closed_door());
}

// C: dokick.c kick_door: D_TRAPPED
#[test]
fn a_trapped_door_explodes() {
    let trapped = |w: &mut SimulationWorld| door(w, DoorState::Locked, true);
    let (w, said) = some_kick(trapped, |_, said| has(said, "You kick the door."));
    assert!(has(&said, "booby-trapped"), "{said:?}");
    assert!(!w.level.get_tile(EAST).is_closed_door());
}

// C: dokick.c kick_nondoor, kick_dumb
#[test]
fn a_wall_hurts_and_the_air_does_not() {
    let mut w = strong(8);
    w.level.set_tile(EAST, Tile::VWALL);
    assert!(has(&kick(&mut w, EAST), "Ouch!"));
    let mut w = strong(8);
    assert_eq!(kick(&mut w, EAST), ["You kick at empty space."]);
}

// C: dokick.c kickstr
#[test]
fn a_wall_can_kill_her() {
    let mut w = strong(9);
    w.level.set_tile(EAST, Tile::VWALL);
    w.arena.actors[w.player_id].hp = 1;
    kick(&mut w, EAST);
    let end = w.ending.game.as_ref().expect("she is dead");
    assert!(format!("{end:?}").contains("kicking a wall"), "{end:?}");
}

// C: dokick.c kick_nondoor: SDOOR, SCORR
#[test]
fn a_kick_finds_what_is_secret() {
    let sdoor = |w: &mut SimulationWorld| {
        let (locked, trapped) = (true, false);
        w.level.set_tile(EAST, Tile::SecretDoor { locked, trapped });
    };
    let (w, _) = some_kick(sdoor, |_, s| has(s, "Your kick uncovers a secret door!"));
    assert!(w.level.get_tile(EAST).is_closed_door());
    let scorr = |w: &mut SimulationWorld| {
        w.level.set_tile(EAST, Tile::SecretCorr);
    };
    let (w, _) = some_kick(scorr, |_, s| has(s, "You kick open a secret passage!"));
    assert_eq!(*w.level.get_tile(EAST), Tile::Corr);
}

// C: dokick.c dokick: no_kick, which takes no time
#[test]
fn some_heroes_cannot_kick() {
    let mut w = strong(10);
    drop_at(&mut w, at(HERO.0, HERO.1), K::BOULDER);
    let before = (w.scheduler.turn, w.scheduler.hero_energy);
    let said = kick(&mut w, EAST);
    assert_eq!(said, ["There's not enough room to kick in here."]);
    assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), before);
    let mut w = strong(10);
    w.hero_props.get_mut(Prop::WoundedLegs).intrinsic = 20;
    grant(&mut w, Prop::WoundedLegs);
    let said = kick(&mut w, EAST);
    assert_eq!(said, ["Your left leg is in no shape for kicking."]);
    let mut w = strong(10);
    grant(&mut w, Prop::Levitation);
    let said = kick(&mut w, EAST);
    assert_eq!(said, ["You have nothing to brace yourself against."]);
}

/// C kick_nondoor (dokick.c:1065): the god of an altar minds a kick at it.
#[test]
fn a_kicked_altar_has_an_angry_god() {
    let mut w = strong(11);
    let (align, shrine, sanctum) = (Alignment::Chaotic, false, false);
    w.level.set_tile(
        EAST,
        Tile::Altar {
            align,
            shrine,
            sanctum,
        },
    );
    let said = kick(&mut w, EAST);
    assert!(has(&said, "You kick the altar."), "{said:?}");
    assert!(has(&said, "\"Thou shalt pay, infidel!\""), "{said:?}");
}

/// The recorded games of C in which she kicks a tree: its fruit, its bees,
/// their buzzing, none of them left, and none that may be made.
#[cfg(feature = "oracle")]
#[test]
fn the_traces_of_kicked_trees() {
    whole(&[
        "tree-fruit",
        "tree-bees",
        "tree-buzz",
        "tree-bare",
        "tree-honey",
    ]);
}

/// Each of the recorded games replays to its end.
#[cfg(feature = "oracle")]
fn whole(names: &[&str]) {
    let mut bad = Vec::new();
    for name in names {
        let r = nethacked_sim::oracle::replay_turns(&nethacked_sim::oracle::load(name));
        let end = r.difference.map(|d| d.text).or(r.stopped);
        if end.is_some() || r.agreed != r.played {
            bad.push(format!("{name}: {} of {}: {end:?}", r.agreed, r.played));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn tree(w: &mut SimulationWorld, looted: bool, swarm: bool) {
    w.level.set_tile(EAST, Tile::Tree { looted, swarm });
}

// C: dokick.c kick_nondoor
#[test]
fn a_tree_gives_its_fruit_once() {
    let fell = |_: &SimulationWorld, said: &[String]| has(said, "from the tree!");
    let (mut w, _) = some_kick(|w| tree(w, false, true), fell);
    let is = |w: &SimulationWorld| w.level.get_tile(EAST).clone();
    let bare = Tile::Tree {
        looted: true,
        swarm: true,
    };
    assert_eq!(is(&w), bare);
    let fruit = [K::APPLE, K::ORANGE, K::PEAR, K::BANANA, K::EUCALYPTUS_LEAF];
    let lies: u32 = w
        .arena
        .items
        .values()
        .filter(|i| {
            let kind = w.otyp_of(i);
            matches!(i.location, ItemLocation::Floor(_)) && kind.is_some_and(|k| fruit.contains(&k))
        })
        .map(|i| i.quantity)
        .sum();
    assert!((2..=8).contains(&lies), "{lies}");
    for _ in 0..20 {
        assert!(!has(&kick(&mut w, EAST), "from the tree!"));
    }
}

/// The stone of an arboreal level is a tree too.
// C: rm.h IS_TREE
#[test]
fn the_stone_of_a_wood_is_a_tree() {
    let wood = |w: &mut SimulationWorld| {
        w.level.flags.arboreal = true;
        w.level.set_tile(EAST, Tile::Stone);
    };
    let (w, said) = some_kick(wood, |_, said| has(said, "former occupants"));
    let kept = Tile::Tree {
        looted: false,
        swarm: true,
    };
    assert_eq!(*w.level.get_tile(EAST), kept, "{said:?}");
}

/// The recorded games of C in which she kicks a monster.
#[cfg(feature = "oracle")]
#[test]
fn the_traces_of_kicked_monsters() {
    whole(&[
        "kick-acid",
        "kick-block",
        "kick-evade",
        "kick-float",
        "kick-kill",
        "kick-loaded",
        "kick-monk",
        "kick-peaceful",
        "kick-pet",
        "kick-shade",
    ]);
}

// C: dokick.c really_kick_object: costly, stolen_value
#[test]
fn a_shops_goods_kicked_about_in_it_are_not_hers() {
    let (mut w, _) = store(0);
    // the hero, the dagger and a square for it to fly to, all in the shop
    let row = |w: &mut SimulationWorld, c: Coord| {
        (0..3).all(|n| {
            let c = at(c.x + n, c.y);
            w.costly_spot(c) && w.actor_at(c).is_none_or(|a| a == w.player_id)
        })
    };
    let squares = (1..77).flat_map(|x| (1..20).map(move |y| at(x, y)));
    let mut look = w.clone();
    let here = squares.into_iter().find(|c| row(&mut look, *c));
    let here = here.expect("three squares of the shop in a row");
    walk::put_hero(&mut w, here);
    let next = at(here.x + 1, here.y);
    for thing in w.arena.items_at_floor(next) {
        w.arena.items.remove(thing);
    }
    let dagger = drop_at(&mut w, next, K::DAGGER);
    let said = kick(&mut w, next);
    assert!(has(&said, "You kick"), "{said:?}");
    let end = place(&w, dagger).expect("on the floor");
    assert!(end != next && w.costly_spot(end), "{end:?}");
    assert!(!w.arena.items[dagger].obj.unpaid);
    assert!(!has(&said, "stole"), "{said:?}");
}

fn with_monster(species: M, seed: u64) -> (SimulationWorld, nethacked_arena::ActorId) {
    let mut w = strong(seed);
    let mon = spawn(&mut w, species, EAST);
    (w.arena.actors[mon].hp, w.arena.actors[mon].max_hp) = (90, 90);
    (w, mon)
}

// C: dokick.c maybe_kick_monster: a peaceful one is asked about, and no is free
#[test]
fn she_is_asked_before_she_kicks_the_peaceful() {
    let (mut w, dwarf) = with_monster(M::DWARF, 1);
    w.arena.actors[dwarf].is_peaceful = true;
    let before = (w.scheduler.turn, w.scheduler.hero_energy);
    kick(&mut w, EAST);
    assert!(w.pending.is_some());
    w.step_player_action(ActionAst::Answer(Reply::No));
    assert!(w.pending.is_none() && w.arena.actors[dwarf].is_peaceful);
    assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), before);
    kick(&mut w, EAST);
    let said = lines(&w.step_player_action(ActionAst::Answer(Reply::Yes)));
    assert!(has(&said, "You kick the dwarf."), "{said:?}");
    assert!(!w.arena.actors[dwarf].is_peaceful);
    assert_ne!((w.scheduler.turn, w.scheduler.hero_energy), before);
}

// C: dokick.c kickdmg: thick_skinned
#[test]
fn a_dragon_does_not_feel_it() {
    let (mut w, dragon) = with_monster(M::RED_DRAGON, 2);
    w.arena.actors[dragon].mon.msleeping = true;
    let said = kick(&mut w, EAST);
    assert!(has(&said, "You kick the red dragon."), "{said:?}");
    assert_eq!(w.arena.actors[dragon].hp, 90);
}

// C: dokick.c kickdmg: KICKING_BOOTS, uarmf->spe
#[test]
fn boots_add_to_the_blow() {
    let hurt = |kind: Option<K>, spe: i8| -> u32 {
        let one = |seed| {
            let (mut w, orc) = with_monster(M::HILL_ORC, seed);
            w.arena.actors[orc].mon.msleeping = true;
            if let Some(kind) = kind {
                let hero = w.player_id;
                let boots = walk::give(&mut w, hero, kind);
                w.arena.items[boots].enchantment = spe;
                w.setworn(Some(boots), nethacked_data::WornMask::W_ARMF);
            }
            kick(&mut w, EAST);
            90 - w.arena.actors[orc].hp
        };
        (0..20).map(one).sum()
    };
    let bare = hurt(None, 0);
    let plain = hurt(Some(K::HIGH_BOOTS), 0);
    assert!(bare > 0 && plain == bare, "{bare} {plain}");
    assert_eq!(hurt(Some(K::HIGH_BOOTS), 3), bare + 60);
    assert!(hurt(Some(K::KICKING_BOOTS), 0) > bare);
}

// C: dokick.c kick_monster: mundetected; what is posing shows itself
#[test]
fn a_kick_reveals_what_hides() {
    let (mut w, snake) = with_monster(M::SNAKE, 3);
    drop_at(&mut w, EAST, K::DAGGER);
    w.arena.actors[snake].mon.mundetected = true;
    let said = kick(&mut w, EAST);
    assert!(has(&said, "There is a snake here."), "{said:?}");
    assert!(has(&said, "You kick the snake."), "{said:?}");
}

// C: uhitm.c check_caitiff
#[test]
fn a_knight_is_ashamed_to_kick_the_sleeping() {
    let (mut w, orc) = with_monster(M::HILL_ORC, 4);
    w.role_id = Some(nethacked_data::RoleId::Knight);
    let hero = w.player_id;
    w.arena.actors[hero].alignment = nethacked_types::Alignment::Lawful;
    w.arena.actors[orc].mon.msleeping = true;
    w.arena.actors[orc].mon.mcanmove = false;
    let said = kick(&mut w, EAST);
    assert!(has(&said, "You caitiff!"), "{said:?}");
}

// C: dokick.c dokick: map_invisible
#[test]
fn an_unseen_monster_leaves_its_mark() {
    let (mut w, orc) = with_monster(M::HILL_ORC, 5);
    w.arena.actors[orc].mon.minvis = true;
    w.arena.actors[orc].mon.mcanmove = false;
    let said = kick(&mut w, EAST);
    assert!(has(&said, "You kick it."), "{said:?}");
    assert!(w.level.remembered_unseen.contains(&EAST));
}

// C: dokick.c kickdmg: the reeling target lands on a trap
#[test]
fn a_martial_kick_sends_it_into_a_pit() {
    let (w, said) = some_kick(
        |w| {
            w.role_id = Some(nethacked_data::RoleId::Monk);
            let orc = spawn(w, M::HILL_ORC, EAST);
            w.arena.actors[orc].hp = 90;
            set_trap(w, east(2), TrapType::Pit);
        },
        |_, said| has(said, "reels from the blow."),
    );
    let orc = w.actor_at(east(2)).expect("a square further");
    assert!(w.arena.actors[orc].mon.mtrapped, "{said:?}");
}

#[test]
fn the_kick_speaks_ukrainian() {
    let mut w = strong(1);
    w.set_locale(Locale::Uk);
    drop_at(&mut w, EAST, K::DAGGER);
    let said = kick(&mut w, EAST);
    assert!(has(&said, "Ви копаєте: "), "{said:?}");
}
