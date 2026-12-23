//! Card R1: the rooms full of monsters and the swamps of C's `zoo-*` levels. Each level is
//! C's own with its special rooms emptied; the engine fills them again from C's draws, and
//! the whole level must be C's.

use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_dungeon::room::rtype::*;
use nethacked_dungeon::Room;
use nethacked_sim::object_timers::ObjectTimerTarget;
use nethacked_sim::oracle::{level_diffs, Draw, LevelMode, LevelTrace, Mark, Seg, TapeMiss};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile};

use super::oracle_levels::{raws, replay, trace};

type Step<'a> = &'a dyn Fn(&mut SimulationWorld);

/// C's level at the end of `t`, with the dungeon it lies in.
fn c_level(t: &LevelTrace) -> (SimulationWorld, &Mark) {
    let mark = t.levels[0].mark("end").expect("an end mark");
    let (mut w, _) = t.c_world(mark);
    w.dungeon = t.dungeons[0].dungeon();
    w.level.nroom = w.level.rooms.len();
    w.in_mklev = true;
    (w, mark)
}

fn with_contents(w: &SimulationWorld, id: ItemId, out: &mut Vec<ItemId>) {
    out.push(id);
    for held in w.arena.items_in_container(id) {
        with_contents(w, held, out);
    }
}

/// `room` as it was before anything was put in it. The next number of an object is the
/// least of those gone.
fn empty(w: &mut SimulationWorld, room: Room) {
    let xs = room.x1 + 1..room.x2;
    let floor = xs.flat_map(|x| (room.y1 + 1..room.y2).map(move |y| Coord::new_unchecked(x, y)));
    for at in floor {
        let here = |id: &ActorId| w.arena.actors[*id].coord == at && *id != w.player_id;
        let mons: Vec<_> = w.fmon().into_iter().filter(here).collect();
        let mut things = w.arena.items_at_floor(at);
        for &mon in &mons {
            let its = |i: &(ItemId, &_)| -> bool {
                let i: &nethacked_arena::ItemRecord = i.1;
                i.location == ItemLocation::CarriedBy(mon)
            };
            things.extend(w.arena.items.iter().filter(its).map(|i| i.0));
        }
        let mut gone = Vec::new();
        things.iter().for_each(|&i| with_contents(w, i, &mut gone));
        for mon in mons {
            let mon = w.arena.destroy_actor(mon).expect("a monster");
            w.ident = w.ident.min(mon.mon.m_id);
        }
        for id in gone {
            w.cancel_object_timers(ObjectTimerTarget::Active(id));
            let item = w.arena.destroy_item(id).expect("an object");
            w.ident = w.ident.min(item.obj.o_id);
        }
        w.level.remove_engraving(at);
        if matches!(
            w.level.get_tile(at),
            Tile::Throne { .. } | Tile::Grave { .. } | Tile::Pool
        ) {
            w.level.set_tile(at, Tile::Room);
        }
    }
}

/// The level's draws, where the trace names them all.
fn draws(t: &LevelTrace) -> Option<Vec<Draw>> {
    let one = |s: &Seg| match s {
        Seg::Draw(d) => Some(d.clone()),
        Seg::Hash { .. } => None,
    };
    t.levels[0].segs.iter().map(one).collect()
}

/// `step` on `w` from C's draws, wherever in the level it takes them without a miss: how
/// many it took, and the world after it. The last place with the most draws is the one.
fn from_the_draws(w: &SimulationWorld, all: &[Draw], step: Step) -> (usize, SimulationWorld) {
    let mut best: Option<(usize, SimulationWorld)> = None;
    let mut far = (0, None);
    for from in (0..all.len()).rev() {
        let mut w = w.clone();
        w.attach_soft_tape(all[from..].to_vec());
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| step(&mut w))) {
            if w.tape_taken() > far.0 {
                far = (w.tape_taken(), e.downcast::<TapeMiss>().ok());
            }
            continue;
        }
        if best.as_ref().is_none_or(|b| b.0 < w.tape_taken()) {
            best = Some((w.tape_taken(), w));
        }
    }
    best.unwrap_or_else(|| panic!("the draws part: {far:?}"))
}

/// No difference between `w` and C's level, once what C made after the step (numbered from
/// `w.ident` on) stands before it in C's chains.
fn assert_c_s(name: &str, t: &LevelTrace, mut w: SimulationWorld) {
    let ident = w.ident;
    let (c, mark) = c_level(t);
    for (_, item) in w.arena.items.iter_mut() {
        if item.obj.o_id >= ident {
            item.link += 1 << 20;
        }
    }
    for (_, mon) in w.arena.actors.iter_mut() {
        if mon.mon.m_id >= ident {
            mon.mon.birth += 1 << 20;
        }
    }
    assert_eq!(w.fmon().len(), c.fmon().len(), "{name}");
    let (diffs, _) = level_diffs(t, mark, &w);
    assert!(diffs.is_empty(), "{name}: {diffs:#?}");
}

/// C's level with its room of `kind` emptied, and the room's index.
fn emptied(t: &LevelTrace, kind: i8) -> (SimulationWorld, usize) {
    let (mut w, _) = c_level(t);
    let idx = w.level.rooms.iter().position(|r| r.rtype == kind);
    let idx = idx.expect("the special room");
    w.ident = u32::MAX;
    let room = w.level.rooms[idx];
    empty(&mut w, room);
    (w, idx)
}

/// The traces that name their draws, the kind of the room, and the draws that fill it.
const FILLED: [(&str, i8, usize); 6] = [
    ("zoo-court", COURT, 208),
    ("zoo-beehive", BEEHIVE, 70),
    ("zoo-morgue", MORGUE, 266),
    ("zoo-barracks", BARRACKS, 811),
    ("zoo-leprehall", LEPREHALL, 63),
    ("zoo-anthole", ANTHOLE, 465),
];

#[test]
fn fill_zoo_makes_c_s_rooms_from_c_s_draws() {
    for (name, kind, least) in FILLED {
        let t = trace(name);
        let (w, idx) = emptied(&t, kind);
        let all = draws(&t).expect("an uncompacted trace");
        let step = |w: &mut SimulationWorld| w.fill_special_room(idx, &mut Vec::new());
        let (n, w) = from_the_draws(&w, &all, &step);
        assert_eq!(n, least, "{name}");
        assert_c_s(name, &t, w);
    }
}

/// The compacted traces, from C's raw numbers: the place of the first was found by trying
/// all of the level's, and no other makes C's level.
#[test]
fn fill_zoo_makes_the_zoo_and_the_nest_from_c_s_raw_numbers() {
    for (name, kind, first) in [("zoo-cocknest", COCKNEST, 2136), ("zoo-zoo", ZOO, 1308)] {
        let t = trace(name);
        let (mut w, idx) = emptied(&t, kind);
        w.attach_raw(raws(&t, 0)[first..].to_vec());
        w.fill_special_room(idx, &mut Vec::new());
        assert_c_s(name, &t, w);
    }
}

#[test]
fn mkzoo_picks_c_s_room() {
    for (name, kind, _) in FILLED {
        let t = trace(name);
        let (mut w, idx) = emptied(&t, kind);
        let c = w.level.rooms[idx];
        let room = &mut w.level.rooms[idx];
        (room.rtype, room.needfill) = (OROOM, 0);
        // the stairs of a branch, out of dungeon 0, come after the special room
        w.level.stairs.retain(|s| s.tolev.0 == 0);
        let mut all = draws(&t).expect("an uncompacted trace");
        all.retain(|d| d.site.starts_with("pick_room"));
        let n = all.len();
        w.attach_tape(all);
        w.do_mkroom(kind.into(), &mut Vec::new());
        assert_eq!((w.tape_taken(), w.level.rooms[idx]), (n, c), "{name}");
    }
}

#[test]
fn mkswamp_makes_c_s_swamps_from_c_s_draws() {
    let t = trace("zoo-swamp");
    let (mut w, _) = c_level(&t);
    w.ident = u32::MAX;
    for i in 0..w.level.rooms.len() {
        let room = w.level.rooms[i];
        if room.rtype == SWAMP {
            empty(&mut w, room);
            w.level.rooms[i].rtype = OROOM;
        }
    }
    w.level.flags.has_swamp = false;
    let all = draws(&t).expect("an uncompacted trace");
    let first = |d: &Draw| d.site.starts_with("mkswamp");
    let from = all.iter().position(first).expect("a swamp");
    w.attach_soft_tape(all[from..].to_vec());
    w.do_mkroom(SWAMP.into(), &mut Vec::new());
    assert_eq!(w.tape_taken(), 109);
    assert_c_s("zoo-swamp", &t, w);
}

/// `mklev` itself makes the level with the hive, draw for draw. What differs is the corners
/// of the ordinary rooms, which the old maker draws as upright walls (card C2).
#[test]
fn mklev_makes_the_level_with_the_beehive() {
    for r in replay("zoo-beehive", LevelMode::Mklev) {
        assert_eq!((r.compared, r.c_draws), (2135, 2135));
        assert!(r.parted.is_none() && r.panic.is_none(), "{r:?}");
        // a corner's wall_mode differs with its type
        let corner = |d: &&String| {
            let upright = d.contains("Rust typ=1 flags=0, C typ=");
            !(upright && (d.contains(" typ: ") || d.contains(" typ,wall_mode: ")))
        };
        assert_eq!(r.diffs.iter().find(corner), None);
        assert_eq!(r.diffs.len(), 28);
    }
}
