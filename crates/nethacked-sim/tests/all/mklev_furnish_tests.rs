//! M6a M1: the traps, furniture, minerals and bounds of a new level, and the
//! hidden corridor a search finds; the expected values are C's lines.

use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::room::rtype::{OROOM, ZOO};
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Tile, TrapType};

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;
use walk::{at, drop_at, grant, room, set_trap};

const SEEN: u32 = 0x1;
const NOSPIDER: u32 = 0x4;
const NOVICTIM: u32 = 0x8;

/// `room` with C's room 0 over its floor, on level `depth`.
fn furnished(depth: usize) -> SimulationWorld {
    let mut w = room();
    let mut r = Room::new(Rect::new(4, 4, 27, 12), RoomType::Normal);
    (r.rtype, r.rlit) = (OROOM, 1);
    w.level.rooms = vec![r];
    w.level.nroom = 1;
    w.depth = depth;
    w
}

fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |&(func, x, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![x],
        result,
        site: String::new(),
    };
    w.attach_soft_tape(draws.iter().map(draw).collect());
}

/// An open tape: what follows `draws` is the world's own.
fn first(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |&(func, x, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![x],
        result,
        site: String::new(),
    };
    w.attach_open_tape(draws.iter().map(draw).collect());
}

// C: mklev.c traptype_rnd
#[test]
fn a_trap_type_waits_for_its_level() {
    for (typ, depth) in [
        (TrapType::RollingBoulder, 2),
        (TrapType::SleepingGas, 2),
        (TrapType::LevelTeleport, 5),
        (TrapType::SpikedPit, 5),
        (TrapType::Landmine, 6),
        (TrapType::Web, 7),
        (TrapType::Statue, 8),
        (TrapType::Polymorph, 8),
    ] {
        for (d, some) in [(depth - 1, false), (depth, true)] {
            let mut w = furnished(d);
            tape(&mut w, &[("rnd", 25, typ.ttyp().into())]);
            assert_eq!(w.traptype_rnd(0), some.then_some(typ), "{typ:?} on {d}");
        }
    }
    let mut w = furnished(1);
    for (ttyp, flags, some) in [
        (24, 0, false),
        (25, 0, false),
        (17, 0, false),
        (23, 0, false),
        (10, 0, false),
        (18, NOSPIDER, true),
    ] {
        tape(&mut w, &[("rnd", 25, ttyp)]);
        assert_eq!(w.traptype_rnd(flags).is_some(), some, "type {ttyp}");
    }
    for (n, some) in [(0, true), (1, false)] {
        tape(
            &mut w,
            &[("rnd", 25, TrapType::Hole.ttyp().into()), ("rn2", 7, n)],
        );
        assert_eq!(w.traptype_rnd(0).is_some(), some);
    }
    w.level.no_teleport = true;
    w.depth = 9;
    for typ in [TrapType::Teleport, TrapType::LevelTeleport] {
        tape(&mut w, &[("rnd", 25, typ.ttyp().into())]);
        assert_eq!(w.traptype_rnd(0), None, "{typ:?} on a noteleport level");
    }
}

// C: mklev.c mktrap
#[test]
fn a_trap_is_put_where_c_puts_it() {
    let e = &mut Vec::new();
    let mut w = furnished(1);
    tape(&mut w, &[]);
    w.mktrap(1, 0, None, None, e); // C's paniclog: nowhere to put it
    w.level.set_tile(at(8, 8), Tile::Pool);
    w.mktrap(1, 0, None, Some(at(8, 8)), e); // no traps in pools
    assert!(w.level.traps.is_empty());
    // a hole on the undiggable floor of a level is a falling rock trap
    w.level.flags.hardfloor = true;
    w.mktrap(14, SEEN, None, Some(at(9, 9)), e);
    let t = &w.level.traps[&at(9, 9)];
    assert_eq!((t.trap_type, t.tseen), (TrapType::RockFall, true));
    // the web's spider, unless the caller forbids it
    w.mktrap(18, NOSPIDER, None, Some(at(12, 8)), e);
    assert_eq!(w.arena.actors.len(), 1);
    first(&mut w, &[]);
    w.mktrap(18, 0, None, Some(at(13, 8)), e);
    let spider = w.arena.actors.values().find(|a| a.coord == at(13, 8));
    let kind = w.ruleset.monster_for_actor(spider.unwrap()).unwrap().id;
    assert_eq!(kind, Some(M::GIANT_SPIDER));
}

// C: mklev.c mktrap: a pit is not put under a boulder, another trap may be
#[test]
fn a_pit_avoids_a_boulder() {
    for (typ, there) in [(TrapType::Pit, at(7, 8)), (TrapType::Dart, at(6, 8))] {
        let mut w = furnished(9);
        drop_at(&mut w, at(6, 8), K::BOULDER);
        let mut draws = vec![("rn2", 26, 1), ("rn2", 11, 3)];
        if typ == TrapType::Pit {
            draws.extend([("rn2", 26, 2), ("rn2", 11, 3)]);
        }
        tape(&mut w, &draws);
        w.mktrap(typ.ttyp(), 0, Some(0), None, &mut Vec::new());
        assert_eq!(w.level.traps.keys().collect::<Vec<_>>(), [&there]);
        assert_eq!(w.tape_left(), 0);
    }
}

// C: mklev.c mktrap: in Gehennom every fifth trap is of fire
#[test]
fn gehennom_has_fire_traps() {
    let mut w = furnished(1);
    w.current_branch = BranchId::Gehennom;
    tape(&mut w, &[("rn2", 5, 0)]);
    w.mktrap(0, 0, None, Some(at(8, 8)), &mut Vec::new());
    assert_eq!(w.level.traps[&at(8, 8)].trap_type, TrapType::Fire);
}

// C: mklev.c mktrap, mktrap_victim: an exploded land mine is a seen pit
#[test]
fn the_dead_lie_in_the_first_traps() {
    let mut w = furnished(1);
    w.in_mklev = true;
    first(&mut w, &[("rnd", 4, 1), ("rn2", 4, 1)]);
    w.mktrap(
        TrapType::Landmine.ttyp(),
        0,
        None,
        Some(at(8, 8)),
        &mut Vec::new(),
    );
    let t = &w.level.traps[&at(8, 8)];
    assert_eq!((t.trap_type, t.tseen), (TrapType::Pit, true));
    let here = w.arena.items_at_floor(at(8, 8));
    let corpse = here.iter().find(|i| w.otyp(**i) == Some(K::CORPSE));
    let age = w.arena.items[*corpse.unwrap()].obj.age;
    assert_eq!(
        age,
        w.scheduler.turn as i64 - 51,
        "INEDIBLE_AGE + 1 turns old"
    );
    // no body with MKTRAP_NOVICTIM, nor by a board, a rust trap or a pit
    let harmless = [
        TrapType::SqueakyBoard,
        TrapType::Rust,
        TrapType::Pit,
        TrapType::Web,
    ];
    let cases = harmless.map(|t| (t, NOSPIDER));
    for (typ, flags) in cases.into_iter().chain([(TrapType::Dart, NOVICTIM)]) {
        first(&mut w, &[]);
        w.mktrap(typ.ttyp(), flags, None, Some(at(9, 9)), &mut Vec::new());
        assert!(w.arena.items_at_floor(at(9, 9)).is_empty(), "{typ:?}");
        w.deltrap(at(9, 9), &mut Vec::new());
    }
}

// C: mklev.c mktrap_victim: the gnome's candle is lit in the dark
#[test]
fn a_dead_gnome_may_have_a_candle() {
    // find a seed's own draws in which a gnome with a candle has died
    let mut lit = None;
    for seed in 0..600 {
        let mut w = furnished(1);
        w.level.lit = Some(vec![vec![false; 21]; 80]);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        set_trap(&mut w, at(8, 8), TrapType::SleepingGas);
        w.mktrap_victim(at(8, 8));
        let here = w.arena.items_at_floor(at(8, 8));
        let candle = |i: &nethacked_arena::ItemId| {
            matches!(w.otyp(*i), Some(K::TALLOW_CANDLE | K::WAX_CANDLE))
                && w.arena.items[*i].obj.lamplit
        };
        if let Some(c) = here.iter().find(|i| candle(i)) {
            lit = Some(w.arena.items[*c].quantity);
            break;
        }
    }
    assert_eq!(lit, Some(1));
}

// C: mklev.c mkfount, mksink, mkaltar, mkgrave, find_okay_roompos
#[test]
fn furniture_is_for_a_room_with_a_free_square() {
    let place = [("rn2", 26, 1), ("rn2", 11, 3)];
    let on = |more: &[(&'static str, i64, i64)]| [&place[..], more].concat();
    let mut w = furnished(3);
    tape(&mut w, &on(&[("rn2", 7, 0)]));
    w.mkfount(Some(0));
    let blessed = matches!(
        w.level.get_tile(at(6, 8)),
        Tile::Fountain { blessed: true, .. }
    );
    assert!(blessed);
    // the next one does not go where the first is
    tape(
        &mut w,
        &[
            ("rn2", 26, 1),
            ("rn2", 11, 3),
            ("rn2", 26, 2),
            ("rn2", 11, 3),
        ],
    );
    w.mksink(0);
    assert!(matches!(w.level.get_tile(at(7, 8)), Tile::Sink { .. }));
    for (al, align) in [
        (0, Alignment::Chaotic),
        (1, Alignment::Neutral),
        (2, Alignment::Lawful),
    ] {
        let mut w = furnished(3);
        tape(&mut w, &on(&[("rn2", 3, al)]));
        w.mkaltar(0);
        assert_eq!(*w.level.get_tile(at(6, 8)), Tile::altar(align));
    }
    // an altar and a grave need an ordinary room; the grave has drawn its bell
    w.level.rooms[0].rtype = ZOO;
    tape(&mut w, &[("rn2", 10, 0)]);
    w.mkaltar(0);
    w.mkgrave(Some(0));
    assert_eq!(w.tape_left(), 0);
    // no square is free: 200 tries, and nothing
    let mut w = furnished(3);
    w.level.rooms[0] = Room {
        rtype: OROOM,
        ..Room::new(Rect::new(7, 7, 2, 2), RoomType::Normal)
    };
    w.level.set_tile(at(8, 8), Tile::Throne { looted: false });
    first(&mut w, &[]);
    w.mkfount(Some(0));
    w.mksink(0);
    w.mkaltar(0);
    w.mkgrave(Some(0));
    assert_eq!(*w.level.get_tile(at(8, 8)), Tile::Throne { looted: false });
}

// C: mklev.c mkgrave
#[test]
fn a_grave_may_hold_gold_things_and_a_bell() {
    let mut w = furnished(3);
    let bell = [("rn2", 10, 0), ("rn2", 26, 1), ("rn2", 11, 3)];
    first(&mut w, &bell);
    w.mkgrave(Some(0));
    assert!(matches!(w.level.get_tile(at(6, 8)), Tile::Grave { .. }));
    let words = &w.level.engravings[&at(6, 8)];
    assert_eq!(words.text, "Saved by the bell!");
    let here = w.arena.items_at_floor(at(6, 8));
    assert!(here.iter().any(|i| w.otyp(*i) == Some(K::BELL)));
    let mut w = furnished(3);
    first(
        &mut w,
        &[
            ("rn2", 10, 0),
            ("rn2", 26, 1),
            ("rn2", 11, 3),
            ("rn2", 3, 0),
        ],
    );
    w.mkgrave(Some(0));
    let mut buried = w
        .arena
        .items
        .values()
        .filter(|i| i.location == ItemLocation::Buried(at(6, 8)));
    let gold = buried
        .find(|i| w.otyp_of(i) == Some(K::GOLD_PIECE))
        .unwrap();
    // rnd(20) + 3 * rnd(5)
    assert!((4..=35).contains(&gold.quantity), "{}", gold.quantity);
}

// C: mklev.c mineralize, water_has_kelp
#[test]
fn the_rock_holds_gold_and_the_water_kelp() {
    let count = |w: &SimulationWorld, k: K| {
        w.arena
            .items
            .values()
            .filter(|i| w.otyp_of(i) == Some(k))
            .count()
    };
    // every pool and moat, no gold: one draw for each
    let mut w = furnished(1);
    w.level.set_tile(at(8, 8), Tile::Pool);
    w.level.set_tile(at(9, 9), Tile::Moat);
    w.mineralize(1, 1, 0, 0, true);
    assert_eq!(count(&w, K::KELP_FROND), 2);
    w.mineralize(0, 0, 0, 0, true);
    assert_eq!(count(&w, K::KELP_FROND), 2, "0 is never");
    // always gold: in rock with rock all round, not in what nobody digs
    let mut w = furnished(1);
    let hard = at(50, 10);
    w.level.sq.entry(hard).or_default().nondiggable = true;
    w.mineralize(0, 0, 1000, 0, true);
    let gold = |w: &SimulationWorld, c| {
        let at = |i: &nethacked_arena::ItemRecord| {
            [ItemLocation::Floor(c), ItemLocation::Buried(c)].contains(&i.location)
        };
        w.arena.items.values().any(at)
    };
    assert!(gold(&w, at(50, 11)) && !gold(&w, hard));
    assert!(
        !gold(&w, at(4, 8)) && gold(&w, at(3, 8)),
        "the floor is at 5"
    );
    // no level of these has any, unless its script asks
    for (branch, some) in [
        (BranchId::Gehennom, false),
        (BranchId::VladsTower, false),
        (BranchId::ElementalPlanes, false),
        (BranchId::GnomishMines, true),
        (BranchId::Quest, true),
    ] {
        let mut w = furnished(2);
        // the second level of each: C's minetown, the third of the Mines, has no gold
        support_made::stand_on(&mut w, branch, 2);
        w.mineralize(0, 0, 1000, 0, false);
        assert_eq!(count(&w, K::GOLD_PIECE) > 0, some, "{branch:?}");
    }
    let mut w = furnished(3);
    w.level.flags.arboreal = true;
    w.mineralize(-1, -1, -1, -1, false);
    assert!(w.arena.items.is_empty());
}

// C: mkmaze.c get_level_extends, bound_digging
#[test]
fn the_edges_of_a_level_cannot_be_dug() {
    let mut w = room(); // floor in columns 5-30, rows 5-15, no walls
    w.bound_digging();
    let sq = |w: &SimulationWorld, x, y| {
        let sq = w.level.sq(at(x, y));
        (sq.nondiggable, sq.nonpasswall)
    };
    // the square beside the floor is the edge (mkmaze.c:1370: xmin is 6 after
    // the loop, then 6 - 2); what is further cannot be passed either
    assert_eq!(sq(&w, 5, 10), (false, false));
    assert_eq!(
        (sq(&w, 4, 10), sq(&w, 3, 10)),
        ((true, false), (true, true))
    );
    assert_eq!(
        (sq(&w, 31, 10), sq(&w, 32, 10)),
        ((true, false), (true, true))
    );
    assert_eq!(
        (sq(&w, 10, 4), sq(&w, 10, 3)),
        ((true, false), (true, true))
    );
    assert_eq!(
        (sq(&w, 10, 16), sq(&w, 10, 17)),
        ((true, false), (true, true))
    );
    // floor to the edges of the map: C keeps the columns on it
    let e = w.get_level_extends();
    assert_eq!((e.left, e.top, e.right, e.bottom), (4, 4, 31, 16));
    w.level.set_tile(at(0, 5), Tile::Room);
    w.level.set_tile(at(79, 5), Tile::Room);
    let e = w.get_level_extends();
    assert_eq!((e.left, e.right), (0, 79));
}

/// The hero blind on (20, 10).
fn blind_hero() -> SimulationWorld {
    let mut w = furnished(1);
    grant(&mut w, Prop::Blinded);
    assert!(w.blind());
    w
}

// C: detect.c dosearch0: a hidden passage on !rnl(7), and what a blind hero
// feels round her
#[test]
fn a_search_finds_a_hidden_passage() {
    for blind in [false, true] {
        let mut w = if blind { blind_hero() } else { furnished(1) };
        let hidden = at(21, 10);
        w.level.set_tile(hidden, Tile::SecretCorr);
        first(&mut w, &[("rnl", 7, 1)]);
        w.step_player_action(ActionAst::Search);
        assert_eq!(*w.level.get_tile(hidden), Tile::SecretCorr);
        first(&mut w, &[("rnl", 7, 0)]);
        let events = w.step_player_action(ActionAst::Search);
        assert_eq!(*w.level.get_tile(hidden), Tile::Corr);
        assert!(format!("{events:?}").contains("You find a hidden passage."));
        assert!(w.level.memory.contains_key(&hidden) || !blind);
    }
}

// C: display.c feel_location
#[test]
fn a_blind_hero_feels_what_is_beside_her() {
    let sym = |w: &SimulationWorld, c| w.level.memory.get(&c).map(|m| m.0);
    let c = at(21, 10);
    let mut w = blind_hero();
    let e = &mut Vec::new();
    drop_at(&mut w, c, K::DAGGER);
    w.feel_location(c, e);
    assert!(w.level.last_seen[&c].object.is_some(), "the thing on top");
    set_trap(&mut w, at(21, 11), TrapType::Web);
    w.level.traps.get_mut(&at(21, 11)).unwrap().tseen = true;
    w.feel_location(at(21, 11), e);
    assert!(w.level.last_seen[&at(21, 11)].trap.is_some());
    // from the air the floor is not felt, but a boulder is, and its going
    grant(&mut w, Prop::Levitation);
    assert!(!w.can_reach_floor(false));
    let (rock, wall) = (at(19, 10), at(19, 11));
    let boulder = drop_at(&mut w, rock, K::BOULDER);
    w.feel_location(rock, e);
    assert!(w.level.last_seen[&rock].object.is_some());
    w.arena.items.remove(boulder);
    w.feel_location(rock, e);
    assert!(w.level.last_seen[&rock].object.is_none());
    w.level.set_tile(wall, Tile::HWALL);
    w.feel_location(wall, e);
    assert_eq!(sym(&w, wall), Some('-'));
    // the thing below her she remembers, and no new one she feels
    w.feel_location(c, e);
    assert!(w.level.last_seen[&c].object.is_some());
    drop_at(&mut w, at(20, 11), K::DAGGER);
    w.feel_location(at(20, 11), e);
    assert!(w.level.last_seen[&at(20, 11)].object.is_none());
    // the 'I' of a monster that is still there stays
    walk::spawn(&mut w, M::JACKAL, at(20, 9));
    w.level.remembered_unseen.insert(at(20, 9));
    w.feel_location(at(20, 9), e);
    assert!(w.level.remembered_unseen.contains(&at(20, 9)));
}
