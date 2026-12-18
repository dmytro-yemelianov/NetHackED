//! The hero's gold (card A5): the purse is C's one `$` stack, so a command
//! takes an object out of it. Replays `purse-throw`; the client's side of the
//! trace `purse` is nethacked-agent/tests/purse_commands.rs.

#[path = "support/stacks.rs"]
mod stacks;

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_core::engraving::EngravingMedium;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::oracle::{self, Draw, Trace, TraceEvent};
use nethacked_sim::progress::A_DEX;
use nethacked_sim::{ActionAst, GoldUse, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Tile};
use stacks::{act, carry, floor, hero, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn rich(gold: u32) -> SimulationWorld {
    let mut w = hero();
    w.player_gold = gold;
    w
}

fn gold(w: &mut SimulationWorld, gold: GoldUse) -> Vec<String> {
    act(w, ActionAst::Gold(gold))
}

fn throw(w: &mut SimulationWorld, count: u32, dir: Direction) -> Vec<String> {
    let dir = Some(dir);
    let count = Some(count);
    gold(w, GoldUse::Throw { count, dir })
}

/// How much gold lies at `at`, and in how many objects.
fn lies(w: &SimulationWorld, at: Coord) -> (u32, usize) {
    let mut pile = w.arena.items_at_floor(at);
    pile.retain(|id| w.arena.items[*id].name == "gold piece");
    let quan = pile.iter().map(|id| w.arena.items[*id].quantity).sum();
    (quan, pile.len())
}

/// How much gold `mon` carries.
fn carries(w: &SimulationWorld, mon: ActorId) -> u32 {
    let ids = w.arena.items_carried_by(mon).into_iter();
    ids.map(|id| &w.arena.items[id])
        .filter(|item| item.name == "gold piece")
        .map(|item| item.quantity)
        .sum()
}

fn rng(w: &SimulationWorld) -> String {
    serde_json::to_string(&w.rng).unwrap()
}

/// The hero's part of each `t` of the trace: what C drew and said before the
/// first draw of the monsters' moves or of the new turn.
fn throws(t: &Trace) -> Vec<(Vec<Draw>, Vec<String>)> {
    let mut throws: Vec<(Vec<Draw>, Vec<String>)> = Vec::new();
    let mut hers = false;
    for e in &t.events {
        match e {
            TraceEvent::Cmd(c) if c == "key t" => {
                throws.push(Default::default());
                hers = true;
            }
            TraceEvent::Rng(d) if hers => {
                let ends = ["distfleeck", "mcalcmove", "maybe_generate_rnd_mon"];
                hers = !ends.iter().any(|s| d.site.starts_with(s));
                if hers {
                    throws.last_mut().unwrap().0.push(d.clone());
                }
            }
            TraceEvent::Msg(l) if hers && !l.starts_with("Count:") => {
                throws.last_mut().unwrap().1.push(l.clone())
            }
            _ => {}
        }
    }
    throws
}

// C: dothrow.c throw_gold, dokick.c ghitm
#[test]
fn gold_thrown_at_a_newt_and_at_a_soldier_is_the_traces() {
    let t = oracle::load("purse-throw");
    let mut w = rich(5000);
    oracle::hero_from_header(&mut w, &t);
    let helmet = carry(&mut w, K::DWARVISH_IRON_HELM, 1);
    w.setworn(Some(helmet), WornMask::W_ARMH);
    let [newt, soldier] = [("newt", 9), ("soldier", 11)].map(|(name, x)| {
        let at = Coord::new_unchecked(x, 5);
        let mon = w.spawn_monster_by_name(name, at).unwrap();
        w.arena.actors[mon].is_peaceful = false;
        (mon, at)
    });
    let actions = [
        (5, Direction::West),
        (1, Direction::West),
        (1, Direction::Up),
        (5, Direction::East),
        (900, Direction::East),
        (5, Direction::East),
    ];
    let expected = throws(&t);
    assert_eq!(expected.len(), actions.len());
    for ((count, dir), (draws, want)) in actions.into_iter().zip(expected) {
        for (mon, at) in [newt, soldier] {
            w.arena.actors[mon].coord = at; // C's could not move away
        }
        let had = w.player_gold;
        w.attach_open_tape(draws);
        let said = throw(&mut w, count, dir);
        assert_eq!(w.tape_left(), 0, "{count} {dir:?}: her draws are C's");
        assert_eq!(said[..want.len()], want, "{count} {dir:?}: {said:?}");
        assert_eq!(w.player_gold, had - count);
    }
    assert!(w.arena.actors[soldier.0].is_peaceful, "bribed");
    assert_eq!(carries(&w, soldier.0), 910);
    assert_eq!(
        lies(&w, newt.1),
        (6, 1),
        "what missed lies there, one stack"
    );
    assert_eq!(lies(&w, HERE), (1, 1));
}

/// The species who catch gold draw once for their temper; the bribe of a
/// watchman does not draw.
// C: dokick.c ghitm
#[test]
fn who_catches_gold_and_what_they_say() {
    let thanks = |name: &str, peaceful: bool, raw: Vec<u64>| {
        let mut w = rich(10);
        let mon = w
            .spawn_monster_by_name(name, Coord::new_unchecked(11, 5))
            .unwrap();
        w.arena.actors[mon].is_peaceful = peaceful;
        w.attach_raw(raw);
        let said = throw(&mut w, 10, Direction::East);
        (said[0].clone(), said[1..].to_vec(), carries(&w, mon))
    };
    let (line, _, caught) = thanks("hill orc", false, vec![1]);
    assert_eq!(
        (line.as_str(), caught),
        ("The hill orc catches the gold.", 10)
    );
    let (_, said, caught) = thanks("watchman", false, vec![1]);
    assert_eq!(said[0], "\"I don't take bribes from scum like you!\"");
    assert_eq!(caught, 10);
    // a peaceful one who is not pleased is angry first
    let (line, said, _) = thanks("watchman", true, vec![0]);
    assert_eq!(line, "The watchman gets angry!");
    assert_eq!(said[0], "The watchman catches the gold.");
    assert_eq!(said[1], "\"I don't take bribes from scum like you!\"");
    let (_, said, _) = thanks("watchman", true, vec![1]);
    assert_eq!(said[0], "\"Thanks for the tip, lady.\"");
}

/// A part that leaves draws its number; all of it, and a throw that is
/// cancelled, aimed at the hero or of nothing, keeps the turn.
// C: mkobj.c splitobj, dothrow.c throw_obj, throw_gold
#[test]
fn only_a_part_draws_and_a_cancelled_throw_keeps_the_gold() {
    let part = |dir| GoldUse::Throw {
        count: Some(5),
        dir,
    };
    let all = |dir| GoldUse::Throw { count: None, dir };
    for (how, draws, said) in [
        (part(None), true, None),
        (
            part(Some(Direction::None)),
            true,
            Some("You cannot throw gold at yourself."),
        ),
        (all(None), false, None),
        (
            GoldUse::Throw {
                count: Some(0),
                dir: None,
            },
            false,
            None,
        ),
        (
            GoldUse::Ready { count: Some(5) },
            true,
            Some("You can't ready only part of your gold."),
        ),
    ] {
        let mut w = rich(20);
        w.progress.purse_picked = true;
        let items = w.arena.items.len();
        let (turn, before) = (w.scheduler.turn, rng(&w));
        let lines = gold(&mut w, how.clone());
        assert_eq!(lines, Vec::from_iter(said.map(String::from)), "{how:?}");
        assert_eq!((w.player_gold, w.scheduler.turn), (20, turn), "{how:?}");
        assert_eq!(w.arena.items.len(), items, "{how:?}");
        assert!(w.progress.purse_picked, "{how:?}");
        assert_eq!(rng(&w) != before, draws, "{how:?}");
    }
}

/// Gold at her feet: thrown down, thrown at a wall, or too much to fly. C's
/// range has no least value.
// C: dothrow.c throw_gold
#[test]
fn gold_that_cannot_fly_falls_at_her_feet() {
    let mut w = rich(100);
    w.level.set_tile(
        Coord::new_unchecked(11, 5),
        Tile::Wall { horizontal: false },
    );
    assert_eq!(
        throw(&mut w, 60, Direction::Down),
        ["The gold hits the floor."]
    );
    assert!(throw(&mut w, 40, Direction::East).is_empty());
    assert_eq!((w.player_gold, lies(&w, HERE)), (0, (100, 1)));

    let mut w = rich(50_000);
    let west = gold(
        &mut w,
        GoldUse::Throw {
            count: None,
            dir: Some(Direction::West),
        },
    );
    assert!(west.iter().all(|l| !l.contains("gold")), "{west:?}");
    assert_eq!(lies(&w, HERE), (50_000, 1));
}

// C: do.c dodrop, doaltarobj
#[test]
fn dropped_gold_joins_the_gold_on_the_floor_and_an_altar_blesses_none() {
    let mut w = rich(30);
    let lying = floor(&mut w, K::GOLD_PIECE, 5, HERE);
    let some = GoldUse::Drop { count: Some(20) };
    assert_eq!(gold(&mut w, some), ["You drop 20 gold pieces."]);
    assert_eq!((w.player_gold, lies(&w, HERE)), (10, (25, 1)));
    assert!(!w.arena.items.contains_key(lying) || w.arena.items[lying].quantity == 25);
    let align = nethacked_types::Alignment::Lawful;
    w.level.set_tile(HERE, Tile::Altar { align });
    let said = gold(&mut w, GoldUse::Drop { count: None });
    assert_eq!(said, ["10 gold pieces land on the altar."]);
    assert!(w.pack_is_empty());
    let pile = w.arena.items_at_floor(HERE);
    assert!(pile
        .iter()
        .all(|id| w.arena.items[*id].buc == Buc::Uncursed));
    // nothing is left to take
    for none in [GoldUse::Drop { count: None }, GoldUse::Read, GoldUse::Flip] {
        assert_eq!(gold(&mut w, none), ["You don't have that object."]);
    }
}

// C: apply.c flip_coin, read.c doread
#[test]
fn a_coin_is_read_and_flipped_and_may_slip() {
    let mut w = rich(2);
    assert!(w.conducts.illiterate);
    let words = "\"1 Zorkmid.  857 GUE.  In Frobs We Trust.\"";
    assert_eq!(gold(&mut w, GoldUse::Read), ["You read:", words]);
    assert!(!w.conducts.illiterate);
    w.progress.attr_base[A_DEX] = 9;
    w.attach_raw(vec![0]);
    let slips = ["You flip a gold piece.", "It slips between your fingers."];
    assert_eq!(gold(&mut w, GoldUse::Flip), slips);
    assert_eq!((w.player_gold, lies(&w, HERE)), (1, (1, 1)));
    w.progress.attr_base[A_DEX] = 10;
    w.attach_raw(vec![1]);
    let heads = ["You flip a gold piece.", "It comes up heads."];
    assert_eq!(gold(&mut w, GoldUse::Flip), heads);
    w.hero.afflictions.transient.hallucinating = 10;
    w.attach_raw(vec![0]);
    let edge = gold(&mut w, GoldUse::Flip);
    assert_eq!(edge[1], "The coin miraculously lands on its edge!");
}

// C: hack.c check_capacity, at the head of doread, doapply, doengrave; after
// floorfood in doeat
#[test]
fn a_load_too_great_refuses_the_command_and_takes_nothing() {
    let engrave = ActionAst::Engrave {
        text: "x".into(),
        medium: EngravingMedium::Dust(0),
    };
    for action in [
        ActionAst::Gold(GoldUse::Read),
        ActionAst::Gold(GoldUse::Flip),
        ActionAst::Read(0),
        ActionAst::Apply(0),
        ActionAst::Eat(0),
        engrave,
    ] {
        let mut w = rich(300_000);
        carry(&mut w, K::APPLE, 1);
        let before = (rng(&w), w.scheduler.turn, w.player_nutrition);
        let said = act(&mut w, action.clone());
        let refusal = "You can't do that while carrying so much stuff.";
        assert_eq!(said, [refusal], "{action:?}");
        let after = (rng(&w), w.scheduler.turn, w.player_nutrition);
        assert_eq!(after, before, "{action:?}");
        assert_eq!(w.player_gold, 300_000);
    }
}

// C: read.c:362 doread (`scroll->pickup_prev = 0`)
#[test]
fn what_is_read_is_no_longer_just_picked_up() {
    let mut w = rich(30);
    let scroll = carry(&mut w, K::SCR_BLANK_PAPER, 1);
    w.progress.purse_picked = true;
    w.arena.items[scroll].obj.pickup_prev = true;
    gold(&mut w, GoldUse::Read);
    assert!(!w.progress.purse_picked && w.arena.items[scroll].obj.pickup_prev);
    act(&mut w, ActionAst::Read(0));
    assert!(!w.arena.items[scroll].obj.pickup_prev);
}

/// No gold is made or lost: the purse, the floor and the monsters hold all.
#[test]
fn the_gold_in_the_world_is_constant() {
    let total = |w: &SimulationWorld| {
        let items = w.arena.items.values();
        let coins = items.filter(|i| i.name == "gold piece" && i.location != ItemLocation::Limbo);
        w.player_gold + coins.map(|i| i.quantity).sum::<u32>()
    };
    let mut w = rich(500);
    let at = Coord::new_unchecked(13, 5);
    let mon = w.spawn_monster_by_name("hill orc", at).unwrap();
    w.arena.actors[mon].is_peaceful = true;
    let (pid, dirs) = (
        w.player_id,
        [Direction::East, Direction::West, Direction::Up],
    );
    for n in 0..60u32 {
        w.arena.actors[pid].hp = 16;
        match n % 5 {
            0 => drop(gold(&mut w, GoldUse::Drop { count: Some(n) })),
            1 | 2 => drop(throw(&mut w, n, dirs[n as usize % 3])),
            3 => drop(act(&mut w, ActionAst::PickUp)),
            _ => drop(gold(&mut w, GoldUse::Flip)),
        }
        assert_eq!(total(&w), 500, "{n}");
    }
}
