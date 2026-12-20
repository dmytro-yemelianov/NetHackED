//! Long worms (M5b L1; C worm.c): the replays of the worm traces and the
//! world tests of the tail, its cuts, its moves and its levels.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::{self, replay_calls, CallOutcome, CallReport, CallRet, Draw};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Coord, Direction, ItemClass};
use walk::{at, drop_at, put_hero, room, spawn};

/// A long worm with its head at `head` and the segments of its tail at
/// `tail`, from the one next to the head to the tail end.
fn worm(w: &mut SimulationWorld, head: Coord, tail: &[Coord]) -> ActorId {
    let id = spawn(w, M::LONG_WORM, head);
    let n = w.get_wormno();
    assert_ne!(n, 0, "a free slot");
    w.arena.actors[id].mon.wormno = n;
    let mut segs = vec![head];
    segs.extend_from_slice(tail);
    w.worms.segments[usize::from(n)] = segs;
    id
}

/// The squares of the tail of `id`, from next to the head to the tail end.
fn tail(w: &SimulationWorld, id: ActorId) -> Vec<Coord> {
    let n = usize::from(w.arena.actors[id].mon.wormno);
    w.worms.segments[n].iter().skip(1).copied().collect()
}

fn draw(func: &str, args: &[i64], result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: args.to_vec(),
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

/// Each square of the tail is next to the one before it, from the head.
fn joined(w: &SimulationWorld, id: ActorId) -> bool {
    let mut prev = w.arena.actors[id].coord;
    tail(w, id).into_iter().all(|c| {
        let next = prev.x.abs_diff(c.x).max(prev.y.abs_diff(c.y)) == 1;
        prev = c;
        next
    })
}

/// The long worm of the level.
fn the_worm(w: &SimulationWorld) -> Option<ActorId> {
    let mut actors = w.arena.actors.iter();
    actors
        .find(|(_, a)| !a.is_dead && a.mon.wormno != 0 && a.name.contains("long worm"))
        .map(|(id, _)| id)
}

// C: worm.c save_worm, rest_worm (savelev, getlev); GR9-4
#[test]
fn the_tail_stays_on_its_level_while_the_hero_is_away() {
    let mut w = SimulationWorld::new_with_seed(1);
    w.arena.actors[w.player_id].hp = 5000;
    let start = w.level.stairs_down;
    let head = (5..70)
        .flat_map(|x| (2..19).map(move |y| at(x, y)))
        .find(|&c| {
            let free = |c: Coord| w.level.get_tile(c).is_passable() && w.actor_at(c).is_none();
            free(c) && free(at(c.x + 1, c.y)) && c.x.abs_diff(start.x) > 3
        })
        .expect("room for a worm");
    let id = worm(&mut w, head, &[at(head.x + 1, head.y)]);
    let segs = w.worms.segments[usize::from(w.arena.actors[id].mon.wormno)].clone();
    w.arena.actors[w.player_id].coord = start;
    w.step_player_action(ActionAst::Descend);
    assert_eq!(w.depth, 2);
    assert!(
        w.worms.segments.iter().all(|s| *s != segs),
        "the table stayed upstairs"
    );
    w.arena.actors[w.player_id].coord = w.level.stairs_up;
    w.step_player_action(ActionAst::Ascend);
    assert_eq!(w.depth, 1);
    let back = the_worm(&w).expect("the worm is back");
    assert_eq!(
        w.worms.segments[usize::from(w.arena.actors[back].mon.wormno)],
        segs
    );
    assert_eq!(
        w.actor_at(at(head.x + 1, head.y)),
        Some(back),
        "its tail is where it was"
    );
}

// C: worm.c save_worm, rest_worm (savegamestate)
#[test]
fn the_tail_is_saved_with_the_game() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 10)]);
    let json = serde_json::to_string(&w).unwrap();
    let back: SimulationWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(tail(&back, id), [at(11, 10), at(12, 10)]);
    assert_eq!(back.worms, w.worms);
}

/// The calls of `function` in `trace`, replayed.
fn replay(trace: &str, function: &str) -> CallReport {
    replay_calls(&oracle::load(trace), function, |w, a| {
        let mut ev = Vec::new();
        let worm = a.mon.expect("the worm");
        if function == "cutworm" {
            let at = at(a.int("x") as usize, a.int("y") as usize);
            w.cutworm(worm, at, a.flag("cuttier"), &mut ev);
        } else {
            w.worm_move(worm);
        }
        CallOutcome::new(CallRet::Void, ev)
    })
}

fn assert_replays(trace: &str, function: &str, calls: usize) {
    let r = replay(trace, function);
    assert_eq!(r.calls, calls, "{trace} {function}");
    assert_eq!(
        r.agreed,
        calls,
        "{trace} {function}: {:#?}",
        r.first_difference()
    );
}

// C: worm.c:373-447 cutworm (no cut; a cut of part of the tail)
#[test]
fn the_cuts_of_worm_cut_are_as_in_c() {
    assert_replays("worm-cut", "cutworm", 2);
}

// C: worm.c:448-477 cutworm (the worm cut in half, clone_mon)
#[test]
fn the_cuts_of_worm_split_are_as_in_c() {
    assert_replays("worm-split", "cutworm", 5);
}

// C: worm.c:196-278 worm_move (growth, the tail end let go, the hit points)
#[test]
fn the_moves_of_worm_tail_are_as_in_c() {
    assert_replays("worm-tail", "worm_move", 3);
}

// C: worm.c:196-278 worm_move, worm.c:175 shrink_worm; monmove.c m_move
#[test]
fn the_tail_follows_the_head() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 10)]);
    let n = usize::from(w.arena.actors[id].mon.wormno);
    // not its time to grow: the end of the tail goes
    w.worms.growtime[n] = w.scheduler.turn as i64 + 100;
    w.arena.actors[id].coord = at(9, 10);
    w.worm_move(id);
    assert_eq!(w.worms.segments[n][0], at(9, 10));
    assert_eq!(tail(&w, id), [at(10, 10), at(11, 10)]);
    assert_eq!(w.actor_at(at(12, 10)), None);
    // the first time it moves, it grows and starts the counter
    w.worms.growtime[n] = 0;
    w.arena.actors[id].coord = at(8, 10);
    w.worm_move(id);
    assert_eq!(tail(&w, id), [at(9, 10), at(10, 10), at(11, 10)]);
    assert!(w.worms.growtime[n] > w.scheduler.turn as i64);
    // its own turn: the head steps toward the hero and the tail comes after
    let before = w.arena.actors[id].coord;
    let mut events = Vec::new();
    for _ in 0..9 {
        w.dochugw(id, true, &mut events);
        if w.arena.actors[id].coord != before {
            break;
        }
    }
    assert_ne!(w.arena.actors[id].coord, before, "the worm moved");
    assert_eq!(tail(&w, id)[0], before);
    assert!(joined(&w, id));
}

// C: worm.c:288-297 worm_nomove
#[test]
fn a_worm_that_stays_shrinks() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 10)]);
    w.arena.actors[id].hp = 20;
    w.attach_open_tape(vec![draw("d", &[2, 2], 3)]);
    w.worm_nomove(id);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(tail(&w, id), [at(11, 10)]);
    assert_eq!(w.arena.actors[id].hp, 17, "d(2, 2) off its hit points");
    assert_eq!(w.actor_at(at(12, 10)), None);
    // no fewer than 1 hit point; its maximum stays
    let max = w.arena.actors[id].max_hp;
    w.arena.actors[id].hp = 2;
    w.attach_open_tape(vec![draw("d", &[2, 2], 4)]);
    w.worm_nomove(id);
    assert_eq!(tail(&w, id), []);
    assert_eq!((w.arena.actors[id].hp, w.arena.actors[id].max_hp), (1, max));
}

/// A level 6 worm with a tail of four, cut at its second segment after the
/// draws `tape`.
fn cut(tape: &[Draw], level: u32, c: Coord) -> (SimulationWorld, ActorId, Vec<String>) {
    let mut w = room();
    let segs = [at(11, 10), at(12, 10), at(13, 10), at(14, 10)];
    let id = worm(&mut w, at(10, 10), &segs);
    w.arena.actors[id].level = level;
    w.arena.actors[id].hp = 30;
    w.attach_open_tape(tape.to_vec());
    let mut events = Vec::new();
    w.cutworm(id, c, true, &mut events);
    (w, id, lines(&events))
}

// C: worm.c:448-477 cutworm, the worm cut in half
#[test]
fn a_cut_splits_a_worm_of_level_3_or_more() {
    let tape = [draw("rnd", &[20], 7), draw("rn2", &[3], 0)];
    let (w, id, said) = cut(&tape, 6, at(12, 10));
    let new = w.actor_at(at(12, 10)).expect("the new worm");
    assert_ne!(new, id);
    assert_eq!(w.arena.actors[new].coord, at(12, 10));
    assert_eq!(tail(&w, new), [at(13, 10), at(14, 10)]);
    assert_eq!(tail(&w, id), [at(11, 10)]);
    assert_eq!(said, ["You cut the long worm in half."]);
    for m in [id, new] {
        let m = &w.arena.actors[m];
        assert_eq!(m.level, 4, "two levels less");
        assert!(m.hp <= m.max_hp && (4..=32).contains(&m.max_hp), "d(4, 8)");
    }
    assert!(!w.arena.actors[new].mon.mcloned);
    assert_eq!(w.arena.actors[new].hp, w.arena.actors[new].max_hp);
}

// C: worm.c:388-392, 407-410, 426-447 cutworm: no cut, the tail end, the tail dies
#[test]
fn a_cut_at_the_tail_end_only_shrinks_it() {
    // 6 + 10 is below 17
    let (w, id, said) = cut(&[draw("rnd", &[20], 6)], 6, at(12, 10));
    assert_eq!(tail(&w, id).len(), 4);
    assert!(said.is_empty());
    let (w, id, said) = cut(&[draw("rnd", &[20], 7)], 6, at(14, 10));
    assert_eq!(tail(&w, id), [at(11, 10), at(12, 10), at(13, 10)]);
    assert!(said.is_empty());
    assert_eq!(w.arena.actors[id].hp, 30);
    // a worm below level 3 does not split: the part behind the cut dies
    let (w, id, said) = cut(&[draw("rnd", &[20], 7)], 2, at(12, 10));
    assert_eq!(tail(&w, id), [at(11, 10)]);
    assert_eq!(said, ["You cut part of the tail off of the long worm."]);
    assert_eq!(w.arena.actors[id].hp, 15);
    assert_eq!(w.actor_at(at(13, 10)), None);
}

// C: worm.c:898-942 worm_cross; hack.c:1172-1175 test_move
#[test]
fn nothing_passes_between_two_segments() {
    let mut w = room();
    worm(&mut w, at(11, 10), &[at(10, 11)]);
    assert!(w.worm_cross(10, 10, 11, 11));
    assert!(w.worm_cross(11, 11, 10, 10));
    assert!(!w.worm_cross(10, 10, 11, 9));
    put_hero(&mut w, at(10, 10));
    let said = lines(&w.step_player_action(ActionAst::Move(Direction::SouthEast)));
    assert!(
        said.iter().any(|l| l == "The long worm is in your way."),
        "{said:?}"
    );
    assert_eq!(w.hero_coord(), at(10, 10));
    // the head and the tail end are next to each other, but not joined
    let mut w = room();
    let ring = [
        at(12, 10),
        at(12, 11),
        at(12, 12),
        at(11, 12),
        at(10, 12),
        at(10, 11),
    ];
    worm(&mut w, at(11, 10), &ring);
    assert!(!w.worm_cross(10, 10, 11, 11));
}

// C: worm.c:738-792 place_worm_tail_randomly, worm.c:146 toss_wsegs
#[test]
fn a_tail_with_no_room_is_cut_short() {
    let mut w = room();
    let id = spawn(&mut w, M::LONG_WORM, at(5, 5));
    w.arena.actors[id].mon.wormno = w.get_wormno();
    w.initworm(id, 4);
    assert_eq!(w.count_wsegs(id), 4);
    for c in [
        at(6, 5),
        at(5, 6),
        at(7, 5),
        at(7, 6),
        at(7, 7),
        at(6, 7),
        at(5, 7),
    ] {
        spawn(&mut w, M::NEWT, c);
    }
    w.place_worm_tail_randomly(id, at(5, 5));
    assert_eq!(tail(&w, id), [at(6, 6)]);
    assert_eq!(w.count_wsegs(id), 1);
}

// C: display.h m_at, level.monsters of a tail square (worm.c place_worm_seg)
#[test]
fn a_tail_square_holds_the_worm() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 11)]);
    for c in [at(10, 10), at(11, 10), at(12, 11)] {
        assert_eq!(w.actor_at(c), Some(id), "{c:?}");
    }
    assert_eq!(w.actor_at(at(12, 10)), None);
    // a segment off the map is on no square
    w.initworm(id, 2);
    assert_eq!(w.count_wsegs(id), 2);
    assert_eq!(w.actor_at(at(11, 10)), None);
}

// C: teleport.c:1676, 1688 rloc_to (remove_worm, place_worm_tail_randomly)
#[test]
fn the_tail_follows_a_teleport() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 10)]);
    w.rloc_to(id, at(25, 12), &mut Vec::new());
    assert_eq!(w.arena.actors[id].coord, at(25, 12));
    assert_eq!(tail(&w, id).len(), 2);
    assert!(joined(&w, id));
    for c in [at(10, 10), at(11, 10), at(12, 10)] {
        assert_eq!(w.actor_at(c), None);
    }
}

// C: dog.c:744-758 mon_leave, dog.c:436-443 mon_arrive (keepdogs, losedogs)
#[test]
fn a_tame_worm_takes_its_tail_down_the_stairs() {
    let mut w = SimulationWorld::new_with_seed(1);
    w.arena.actors[w.player_id].hp = 5000;
    let start = w.level.stairs_down;
    w.arena.actors[w.player_id].coord = start;
    let free = |w: &SimulationWorld, c: Coord| {
        w.level.get_tile(c).is_passable() && w.actor_at(c).is_none()
    };
    let near = |c: Coord| {
        (c.x.saturating_sub(1)..=c.x + 1)
            .flat_map(move |x| (c.y - 1..=c.y + 1).map(move |y| at(x, y)))
    };
    let head = near(start)
        .find(|&c| c != start && free(&w, c))
        .expect("a square by the stairs");
    let id = worm(&mut w, head, &[]);
    w.initworm(id, 2);
    w.place_worm_tail_randomly(id, head);
    let segs = w.count_wsegs(id);
    assert!(segs > 0);
    assert!(w.tamedog(id, None, false, &mut Vec::new()));
    w.step_player_action(ActionAst::Descend);
    assert_eq!(w.depth, 2);
    let back = the_worm(&w).expect("the worm came along");
    assert_eq!(w.count_wsegs(back), segs);
    assert!(
        tail(&w, back).iter().all(|c| c.x != 0),
        "its tail is placed"
    );
    assert!(joined(&w, back));
}

// ---- make_corpse ----

/// What `species` leaves when it dies at (10, 10) after the draws `tape`:
/// the object `make_corpse` returns, the objects on the square and the lines.
fn remains(
    w: &mut SimulationWorld,
    species: M,
    revived: bool,
    tape: &[Draw],
) -> (Option<ItemId>, Vec<(K, u32)>, Vec<String>) {
    w.arena
        .items
        .retain(|_, i| i.location != ItemLocation::Floor(at(10, 10)));
    let id = spawn(w, species, at(10, 10));
    w.arena.actors[id].mon.mrevived = revived;
    w.attach_open_tape(tape.to_vec());
    let mut events = Vec::new();
    let obj = w.make_corpse(id, &mut events);
    w.arena.actors.remove(id);
    (obj, floor(w, at(10, 10)), lines(&events))
}

/// The objects on the floor at `c` and their counts.
fn floor(w: &SimulationWorld, c: Coord) -> Vec<(K, u32)> {
    let here = w
        .arena
        .items
        .iter()
        .filter(|(_, i)| i.location == ItemLocation::Floor(c));
    here.filter_map(|(id, i)| Some((w.otyp(id)?, i.quantity)))
        .collect()
}

fn kinds(objs: &[(K, u32)]) -> Vec<K> {
    objs.iter().map(|&(k, _)| k).collect()
}

// C: mon.c:582-602 make_corpse, the dragons
#[test]
fn a_dragon_leaves_its_scales_one_time_in_3() {
    let mut w = room();
    for nth in 0..10 {
        let dragon = M(M::GRAY_DRAGON.0 + nth);
        let (_, objs, _) = remains(&mut w, dragon, false, &[draw("rn2", &[3], 0)]);
        let scales = w
            .arena
            .items
            .iter()
            .find(|(_, i)| i.class == ItemClass::Armor);
        let (_, scales) = scales.expect("its scales");
        let name = w
            .ruleset
            .monsters
            .iter()
            .find(|d| d.id == Some(dragon))
            .unwrap()
            .name
            .clone();
        assert_eq!(scales.name, format!("{name} scales"));
        assert_eq!((scales.enchantment, scales.buc), (0, Buc::Uncursed));
        assert!(kinds(&objs).contains(&K::CORPSE));
    }
    let (_, objs, _) = remains(&mut w, M::RED_DRAGON, false, &[draw("rn2", &[3], 1)]);
    assert_eq!(kinds(&objs), [K::CORPSE]);
    // a revived one, one time in 20
    let (_, objs, _) = remains(&mut w, M::RED_DRAGON, true, &[draw("rn2", &[20], 0)]);
    assert!(kinds(&objs).contains(&K::RED_DRAGON_SCALES));
    let (_, objs, _) = remains(&mut w, M::RED_DRAGON, true, &[draw("rn2", &[20], 1)]);
    assert_eq!(kinds(&objs), [K::CORPSE]);
}

// C: mon.c:604-617 make_corpse, the unicorns; mon.c:618-620 the long worm
#[test]
fn a_unicorn_leaves_its_horn_and_a_worm_its_tooth() {
    let mut w = room();
    for unicorn in [M::WHITE_UNICORN, M::GRAY_UNICORN, M::BLACK_UNICORN] {
        let (_, objs, said) = remains(&mut w, unicorn, false, &[]);
        assert!(kinds(&objs).contains(&K::UNICORN_HORN) && kinds(&objs).contains(&K::CORPSE));
        assert!(said.is_empty());
    }
    // a revived one's horn crumbles half the times
    let (_, objs, said) = remains(&mut w, M::WHITE_UNICORN, true, &[draw("rn2", &[2], 1)]);
    assert_eq!(kinds(&objs), [K::CORPSE]);
    assert_eq!(
        said,
        ["The white unicorn's recently regrown horn crumbles to dust."]
    );
    let (_, objs, _) = remains(&mut w, M::WHITE_UNICORN, true, &[draw("rn2", &[2], 0)]);
    assert!(kinds(&objs).contains(&K::UNICORN_HORN));
    let (_, objs, _) = remains(&mut w, M::LONG_WORM, false, &[]);
    assert!(kinds(&objs).contains(&K::WORM_TOOTH) && kinds(&objs).contains(&K::CORPSE));
}

// C: mon.c:650-713 make_corpse, the golems
#[test]
fn a_golem_leaves_what_it_was_made_of() {
    let golems: [(M, &[K], u32, u32); 9] = [
        (M::IRON_GOLEM, &[K::IRON_CHAIN], 2, 12),
        (M::CLAY_GOLEM, &[K::ROCK], 50, 69),
        (M::STONE_GOLEM, &[K::STATUE], 1, 1),
        (
            M::WOOD_GOLEM,
            &[
                K::QUARTERSTAFF,
                K::SMALL_SHIELD,
                K::CLUB,
                K::ELVEN_SPEAR,
                K::BOOMERANG,
            ],
            2,
            8,
        ),
        (
            M::ROPE_GOLEM,
            &[K::LEASH, K::BULLWHIP, K::GRAPPLING_HOOK],
            0,
            2,
        ),
        (
            M::LEATHER_GOLEM,
            &[K::LEATHER_ARMOR, K::LEATHER_CLOAK, K::SADDLE],
            2,
            8,
        ),
        (M::GOLD_GOLEM, &[K::GOLD_PIECE], 100, 200),
        (M::PAPER_GOLEM, &[K::SCR_BLANK_PAPER], 1, 4),
        // a glass gem is sometimes two
        (M::GLASS_GOLEM, &[], 2, 16),
    ];
    let glass = K::WORTHLESS_WHITE_GLASS.obj_index().0..=K::WORTHLESS_VIOLET_GLASS.obj_index().0;
    let mut w = room();
    for (golem, made_of, least, most) in golems {
        for _ in 0..4 {
            let (_, objs, _) = remains(&mut w, golem, false, &[]);
            let count: u32 = objs.iter().map(|&(_, n)| n).sum();
            assert!((least..=most).contains(&count), "{golem:?}: {objs:?}");
            let ok = |k: &K| {
                made_of.contains(k) || made_of.is_empty() && glass.contains(&k.obj_index().0)
            };
            assert!(kinds(&objs).iter().all(ok), "{golem:?}: {objs:?}");
        }
    }
    // the rope golem's rn2(3) of nothing; the paper golem's rnd(4)
    let (obj, objs, _) = remains(&mut w, M::ROPE_GOLEM, false, &[draw("rn2", &[3], 0)]);
    assert_eq!((obj, objs), (None, vec![]));
    let (_, objs, _) = remains(&mut w, M::PAPER_GOLEM, false, &[draw("rnd", &[4], 3)]);
    assert_eq!(objs.iter().map(|&(_, n)| n).sum::<u32>(), 3);
    // the clay golem's rocks weigh as many
    let (obj, _, _) = remains(&mut w, M::CLAY_GOLEM, false, &[]);
    let rocks = &w.arena.items[obj.expect("its rocks")];
    assert_eq!(rocks.weight, rocks.quantity * 10);
}

// C: mon.c:650-731, 920-921 make_corpse: a golem's or a pudding's name goes, but a stone
// golem's statue keeps it
#[test]
fn only_a_stone_golem_keeps_its_name() {
    let mut w = room();
    for (golem, kept) in [
        (M::STONE_GOLEM, true),
        (M::PAPER_GOLEM, false),
        (M::GRAY_OOZE, false),
        (M::LONG_WORM, true),
    ] {
        w.arena
            .items
            .retain(|_, i| i.location != ItemLocation::Floor(at(10, 10)));
        let id = spawn(&mut w, golem, at(10, 10));
        w.arena.actors[id].mon.mgivenname = Some("Rocky".into());
        let obj = w.make_corpse(id, &mut Vec::new()).expect("what it leaves");
        // free_mgivenname
        let named = w.arena.actors[id].mon.mgivenname.is_some();
        assert_eq!(named, kept, "{golem:?}");
        w.arena.actors.remove(id);
        let name = w.arena.items[obj].obj.oname.as_deref();
        assert_eq!(name == Some("Rocky"), kept, "{golem:?}");
    }
}

// C: mon.c:716-731 make_corpse, the puddings; mkobj.c:3643-3849 obj_nexto,
// obj_meld, obj_absorb, pudding_merge_message
#[test]
fn a_pudding_leaves_a_glob_that_runs_into_the_one_beside_it() {
    let puddings = [
        M::GRAY_OOZE,
        M::BROWN_PUDDING,
        M::GREEN_SLIME,
        M::BLACK_PUDDING,
    ];
    let globs = [
        K::GLOB_OF_GRAY_OOZE,
        K::GLOB_OF_BROWN_PUDDING,
        K::GLOB_OF_GREEN_SLIME,
        K::GLOB_OF_BLACK_PUDDING,
    ];
    for (pudding, glob) in puddings.into_iter().zip(globs) {
        let mut w = room();
        let (obj, objs, said) = remains(&mut w, pudding, false, &[]);
        assert_eq!(objs, [(glob, 1)], "{pudding:?}");
        assert!(said.is_empty());
        let alone = w.arena.items[obj.expect("its glob")].weight;
        // another glob beside it: the two become one, as heavy as both
        let mut w = room();
        let other = drop_at(&mut w, at(11, 10), glob);
        let both = alone + w.arena.items[other].weight;
        let (obj, _, said) = remains(&mut w, pudding, false, &[]);
        let obj = obj.expect("the glob");
        let left: Vec<_> = [at(10, 10), at(11, 10)]
            .iter()
            .flat_map(|&c| floor(&w, c))
            .collect();
        assert_eq!(left, [(glob, 1)], "{pudding:?}");
        assert_eq!(w.arena.items[obj].weight, both);
        let name = w
            .ruleset
            .monsters
            .iter()
            .find(|d| d.id == Some(pudding))
            .unwrap()
            .name
            .clone();
        assert_eq!(said, [format!("The adjacent globs of {name} coalesce.")]);
    }
}

// C: pager.c:433-437 look_at_monster, the tail's "tail of a " (F118)
#[test]
fn a_look_at_the_tail_names_it() {
    let mut w = room();
    worm(&mut w, at(16, 10), &[at(15, 10)]);
    let look = |w: &mut SimulationWorld, c| w.lookat_creature(c).expect("a creature's square").0;
    assert_eq!(look(&mut w, at(15, 10)), "tail of a long worm");
    assert_eq!(look(&mut w, at(16, 10)), "long worm");
}

// C: worm.c:440-441, 473-474 cutworm in a monster's turn (context.mon_moving)
#[test]
fn a_cut_in_a_monster_s_turn_is_told_of_the_worm() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 10), at(13, 10)]);
    w.arena.actors[id].level = 2;
    w.attack.mon_moving = true;
    w.attach_open_tape(vec![draw("rnd", &[20], 7)]);
    let mut events = Vec::new();
    w.cutworm(id, at(12, 10), true, &mut events);
    assert_eq!(
        lines(&events),
        ["Part of the long worm's tail has been cut off."]
    );
    let id = worm(&mut w, at(10, 12), &[at(11, 12), at(12, 12), at(13, 12)]);
    w.arena.actors[id].level = 6;
    w.attach_open_tape(vec![draw("rnd", &[20], 7), draw("rn2", &[3], 0)]);
    let mut events = Vec::new();
    w.cutworm(id, at(12, 12), true, &mut events);
    assert_eq!(lines(&events), ["The long worm is cut in half."]);
}

// C: worm.c:96-106 get_wormno, worm.c:117-135 initworm, worm.c:944-965 wseg_at
#[test]
fn the_slots_and_the_segments_are_numbered_as_in_c() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 10), at(12, 10)]);
    let seg = |w: &SimulationWorld, x| w.wseg_at(id, x, 10);
    assert_eq!([10, 11, 12, 13].map(|x| seg(&w, x)), [1, 2, 3, 0]);
    // no tail: the head's segment alone
    w.initworm(id, 0);
    assert_eq!(
        w.worms.segments[usize::from(w.arena.actors[id].mon.wormno)],
        [at(10, 10)]
    );
    assert_eq!(w.count_wsegs(id), 0);
    // a level full of worms has no slot left
    for n in 1..w.worms.segments.len() {
        w.worms.segments[n] = vec![at(10, 10)];
    }
    assert_eq!(w.get_wormno(), 0);
}

// C: worm.c:967-987 flip_worm_segs_vertical, flip_worm_segs_horizontal
#[test]
fn a_flipped_level_flips_the_tail() {
    let mut w = room();
    let id = worm(&mut w, at(10, 10), &[at(11, 8), at(12, 7)]);
    let n = usize::from(w.arena.actors[id].mon.wormno);
    w.flip_worm_segs_vertical(id, 5, 15);
    assert_eq!(w.worms.segments[n], [at(10, 10), at(11, 12), at(12, 13)]);
    w.flip_worm_segs_horizontal(id, 5, 30);
    assert_eq!(w.worms.segments[n], [at(25, 10), at(24, 12), at(23, 13)]);
}

// C: uhitm.c:462-500 do_attack: a pet with a tail does not change places
#[test]
fn a_pet_with_a_tail_does_not_change_places() {
    for _ in 0..10 {
        let mut w = room();
        let id = worm(&mut w, at(11, 10), &[at(12, 10)]);
        assert!(w.tamedog(id, None, false, &mut Vec::new()));
        put_hero(&mut w, at(10, 10));
        let said = lines(&w.step_player_action(ActionAst::Move(Direction::East)));
        assert!(
            said.iter()
                .any(|l| l.starts_with("You stop.") && l.ends_with("is in the way!")),
            "{said:?}"
        );
        assert_eq!(w.hero_coord(), at(10, 10));
        assert_eq!(w.arena.actors[id].coord, at(11, 10));
    }
}
