//! What the trace loader leaves out of a block and a level trace compares: the stairs'
//! destinations, the rooms' numbers, the subrooms, the exclusion zones and the buried objects.

use nethacked_arena::ItemLocation;
use nethacked_dungeon::level::Stairway;
use nethacked_dungeon::ExclusionZone;
use nethacked_types::LevelRegionType;
use nethacked_types::Tile;
use nethacked_types::{Coord, COLNO, ROWNO};
use serde_json::Value;

use super::super::objects::spawn_chain;
use super::super::{Loader, StateLine};
use super::trace::Mark;
use super::world::lines;

fn stair(line: &StateLine) -> Stairway {
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let pair = |s: String| {
        let (a, b) = s.split_once(',').unwrap_or(("0", "0"));
        let n = |s: &str| s.trim_matches(['[', ']']).parse::<i16>().unwrap_or(0);
        (n(a), n(b))
    };
    let at = pair(line.words.get(1).cloned().unwrap_or_default());
    Stairway {
        sx: at.0,
        sy: at.1,
        tolev: line.fields.get("to").map_or((0, 0), |v| pair(text(v))),
        up: line.int("up") != 0,
        isladder: line.int("ladder") != 0,
        u_traversed: line.int("traversed") != 0,
    }
}

/// `needfill`, `needjoining` and `roomnoidx` of the `level roomx` lines.
fn room_numbers(c: &mut Loader, mark: &Mark) {
    for line in lines(mark, "level", "roomx") {
        let i = line.word_int(1).unwrap_or(0) as usize;
        if let Some(r) = c.world.level.rooms.get_mut(i) {
            r.needfill = line.int("needfill") as _;
            r.needjoining = line.int("needjoining") != 0;
            r.roomnoidx = line.int("roomnoidx") as _;
        }
    }
}

/// Each `level subroom` is read as a room, then moved under the room that holds it.
fn subrooms(c: &mut Loader, mark: &Mark) {
    let subs = lines(mark, "level", "subroom");
    for line in &subs {
        c.level_room(line);
        c.residents.pop();
        let mut r = c.world.level.rooms.pop().expect("the room just read");
        r.needfill = line.int("needfill") as _;
        r.needjoining = line.int("needjoining") != 0;
        r.roomnoidx = line.int("roomnoidx") as _;
        r.resident = super::super::mon_by_id(&c.world, line.int("resident") as u32);
        c.world.level.subrooms.push(r);
    }
    for (i, line) in subs.iter().enumerate() {
        let parent = line.fields.get("parent").and_then(Value::as_str);
        let Some((kind, n)) = parent.and_then(|p| p.split_at_checked(1)) else {
            continue;
        };
        let level = &mut c.world.level;
        let list = if kind == "r" {
            &mut level.rooms
        } else {
            &mut level.subrooms
        };
        let Some(holder) = n.parse().ok().and_then(|n: usize| list.get_mut(n)) else {
            continue;
        };
        // the subrooms of one holder are in the order they were made
        let same = |l: &&StateLine| l.fields.get("parent").and_then(Value::as_str) == parent;
        let used = subs[..i].iter().filter(same).count();
        if let Some(slot) = holder.sbrooms.get_mut(used) {
            *slot = i as i8;
        }
    }
}

// svx.exclusion_zones
fn zones(c: &mut Loader, mark: &Mark) {
    use LevelRegionType as T;
    let kinds = [
        T::DownStair,
        T::UpStair,
        T::Portal,
        T::Branch,
        T::Tele,
        T::UpTele,
        T::DownTele,
        T::MonGen,
    ];
    let line = lines(mark, "level", "exclusion");
    let list = line.first().and_then(|l| l.fields.get("list"));
    for row in list.and_then(Value::as_array).into_iter().flatten() {
        let n = |i: usize| row.get(i).and_then(Value::as_i64).unwrap_or(0);
        c.world.level.exclusion_zones.push(ExclusionZone {
            zonetype: kinds[n(0) as usize],
            lx: n(1) as _,
            ly: n(2) as _,
            hx: n(3) as _,
            hy: n(4) as _,
        });
    }
}

/// The tiles of the stairs and ladders, each with the way its `flags` say (rm.h `LA_UP`):
/// the loader knows one staircase up and one down.
fn ways(c: &mut Loader) {
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let at = Coord::new_unchecked(x, y);
            let model = c.sq_model(x, y);
            let up = model.get("flags").and_then(Value::as_i64).unwrap_or(0) & 1 != 0;
            let tile = match c.world.level.get_tile(at) {
                Tile::Stairs { .. } => Tile::Stairs { up },
                Tile::Ladder { .. } => Tile::Ladder { up },
                _ => continue,
            };
            c.world.level.set_tile(at, tile);
        }
    }
}

/// Completes the world a mark's block made.
pub(super) fn rest(c: &mut Loader, mark: &Mark) {
    let stairs = lines(mark, "level", "stair");
    c.world.level.stairs = stairs.iter().map(stair).collect();
    ways(c);
    room_numbers(c, mark);
    subrooms(c, mark);
    zones(c, mark);
    for line in lines(mark, "level", "begin") {
        let on = |k: &str| {
            let v = line.fields.get("flags").and_then(|f| f.get(k));
            v.and_then(Value::as_i64).unwrap_or(0) != 0
        };
        let flags = &mut c.world.level.flags;
        flags.is_maze_lev = on("is_maze_lev");
        flags.nommap = on("nommap");
        flags.rndmongen = on("rndmongen");
        flags.deathdrops = on("deathdrops");
        flags.noautosearch = on("noautosearch");
        flags.fumaroles = on("fumaroles");
        flags.stormy = on("stormy");
        flags.premapped = on("premapped");
    }
    for line in lines(mark, "level", "flags2") {
        c.world.level.flags.corrmaze = line.int("corrmaze") != 0;
        c.world.level.flags.wizard_bones = line.int("wizard_bones") != 0;
        c.world.level.flags.hero_memory = line.int("hero_memory") != 0;
    }
    for line in lines(mark, "level", "buried") {
        let list = line.fields.get("list").and_then(Value::as_array);
        let list = list.cloned().unwrap_or_default();
        // the block does not say where each lies
        let at = ItemLocation::Buried(Coord::new_unchecked(1, 0));
        spawn_chain(&mut c.world, &list, &at, &mut c.skipped);
    }
}
