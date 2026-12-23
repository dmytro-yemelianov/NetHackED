//! `level` and `sq` lines: the terrain, the light grid, traps, engravings and
//! floor objects of a level.

use nethacked_arena::ItemLocation;
use nethacked_dungeon::level::DungeonLevel;
use nethacked_types::{Alignment, Coord, DoorState, Tile, WallType};
use nethacked_types::{COLNO, ROWNO};
use serde_json::Value;

use super::loader::{int, merge, Loader};
use super::objects::{chain_fields, compare_chain, spawn_chain};
use super::shop_state::{dest_of, doors_of};
use super::sq_things::{engr_json, trap_diff, trap_json};
use super::state::{plane, write_plane, Fields, StateLine};
use super::terrain::{level_flags, room_diff, sq_room_of, wall_bits};
use crate::world::SimulationWorld;
use nethacked_dungeon::level::SqRoom;

const SQ_KEYS: [&str; 10] = [
    "typ",
    "flags",
    "lit",
    "trap",
    "engr",
    "pile",
    "region",
    "doormask",
    "edge",
    "horizontal",
];

fn mask_align(m: i64) -> Alignment {
    match m & 7 {
        1 => Alignment::Chaotic,
        2 => Alignment::Neutral,
        4 => Alignment::Lawful,
        _ => Alignment::Unaligned,
    }
}

/// The `Tile` of C's `typ` and `flags` (rm.h:51-90, `doormask`, `altarmask`,
/// `drawbridgemask`).
/// `up` says which way a staircase goes.
pub(super) fn tile_of(typ: i64, flags: i64, horizontal: bool, up: bool) -> Tile {
    match typ {
        1..=11 => Tile::Wall {
            typ: WallType::from_typ(typ as u8).expect("a wall's typ"),
        },
        12 => Tile::DrawbridgeWall,
        14 => Tile::SecretDoor {
            locked: flags & 0x8 != 0,
            trapped: flags & 0x10 != 0,
        },
        13 => Tile::Tree {
            looted: flags & 0x1 != 0,
            swarm: flags & 0x2 != 0,
        },
        15 => Tile::SecretCorr,
        16 => Tile::Pool,
        17 => Tile::Moat,
        18 => Tile::Water,
        19 => Tile::drawbridge_of(false, flags as u8),
        20 => Tile::Lava,
        21 => Tile::LavaWall,
        22 => Tile::IronBars,
        23 => Tile::Door {
            state: match flags & 0xf {
                1 => DoorState::Broken,
                2 => DoorState::Open,
                4 => DoorState::Closed,
                8 => DoorState::Locked,
                _ => DoorState::NoDoor,
            },
            trapped: flags & 0x10 != 0,
        },
        24 => Tile::Corr,
        25 => Tile::Room,
        26 => Tile::Stairs { up },
        27 => Tile::Ladder { up },
        28..=31 => furniture_of(typ, flags, horizontal),
        32 => Tile::Altar {
            align: mask_align(flags),
            shrine: flags & 0x8 != 0,
            sanctum: flags & 0x10 != 0,
        },
        33 => Tile::Ice {
            was_moat: flags != 0x8, // not ICED_POOL: it melts to a moat (zap.c:5051)
        },
        34 => Tile::drawbridge_of(true, flags as u8),
        35 => Tile::Air,
        36 => Tile::Cloud,
        _ => Tile::Stone,
    }
}

/// A fountain, throne, sink or grave of C's `flags`; `blessedftn` and
/// `disturbed` are C's `horizontal`.
// C: rm.h:404-405 blessedftn, disturbed
fn furniture_of(typ: i64, flags: i64, horizontal: bool) -> Tile {
    let on = |bit: i64| flags & bit != 0;
    match typ {
        28 => Tile::Fountain {
            looted: on(1),
            warned: on(2),
            blessed: horizontal,
        },
        29 => Tile::Throne { looted: on(1) },
        30 => Tile::Sink {
            pudding: on(1),
            dishwasher: on(2),
            ring: on(4),
        },
        _ => Tile::Grave {
            disturbed: horizontal,
            empty: on(1),
        },
    }
}

/// [`tile_of`] of a square's model.
fn tile_of_model(model: &Fields, up: bool) -> Tile {
    let horizontal = int(model, "horizontal") != 0;
    tile_of(int(model, "typ"), int(model, "flags"), horizontal, up)
}

/// C's `horizontal` of a square: a fountain's and a grave's is in the tile,
/// any other's in the [`SqRoom`].
pub(super) fn horizontal_of(t: &Tile, r: &SqRoom) -> bool {
    match t {
        Tile::Fountain { blessed, .. } => *blessed,
        Tile::Grave { disturbed, .. } => *disturbed,
        _ => r.horizontal,
    }
}

/// C's `typ` and `flags` of a `Tile` (the inverse of [`tile_of`], for the
/// tiles that have one).
pub(super) fn typ_of(t: &Tile) -> (i64, i64) {
    (i64::from(t.typ()), i64::from(t.flags()))
}

/// The keys of a `sq` line that [`SqRoom`] is made of (`flags`: a wall's `wall_info`).
const SQ_ROOM_KEYS: [&str; 4] = ["typ", "flags", "edge", "horizontal"];

fn coord(x: i64, y: i64) -> Coord {
    Coord::new_unchecked(x as usize, y as usize)
}

impl Loader {
    /// A `level begin|row|room|stair` line.
    pub(super) fn level_line(&mut self, line: &StateLine) {
        let n = |i| line.word_int(i).unwrap_or(0);
        match line.words.first().map(String::as_str) {
            Some("begin") => self.level_begin(line),
            Some("row") => self.level_row(n(1) as usize, line),
            Some("room") => self.level_room(line),
            Some("stair") => self.level_stair(line),
            Some("looks") => self.level_looks(line),
            // O7 (F135): the floor in fobj's order, applied when the block ends
            Some("floor") => {
                let ids = line.words.iter().skip(1);
                self.floor = ids.filter_map(|w| w.parse().ok()).collect();
            }
            // C: mklev.c add_door; svd.doors
            Some("doors") => self.world.level.doors = doors_of(&line.words),
            // C: decl.h updest, dndest; absent from a trace older than Y2
            Some("dest") => {
                let level = &mut self.world.level;
                level.updest = dest_of(line.fields.get("updest"));
                level.dndest = dest_of(line.fields.get("dndest"));
            }
            Some("regions") => self.level_regions(line),
            Some("timers") => self.level_timers_line(line),
            // M6b: a level trace's other lines, compared from the line itself (oracle/levels)
            Some(
                "mark" | "drawhash" | "dgn" | "flags2" | "exclusion" | "roomx" | "subroom"
                | "bridge" | "buried",
            ) => {}
            other => panic!("unknown level line {other:?}"),
        }
    }

    fn level_begin(&mut self, line: &StateLine) {
        self.leave_level(int(&line.fields, "depth") as usize);
        let pid = self.world.player_id;
        let mut keep = self.world.arena.items_carried_by(pid);
        let mut at = 0;
        while at < keep.len() {
            keep.extend(self.world.arena.items_in_container(keep[at]));
            at += 1;
        }
        self.world.arena.actors.retain(|id, _| id == pid);
        self.world.arena.items.retain(|id, _| keep.contains(&id));
        let mut level = DungeonLevel::new_solid(Tile::Stone);
        level.lit = Some(vec![vec![false; ROWNO]; COLNO]);
        let flag = |k: &str| {
            let flags = line.fields.get("flags").and_then(|f| f.get(k));
            flags.and_then(Value::as_i64) == Some(1)
        };
        level.no_teleport = flag("noteleport");
        level.shortsighted = flag("shortsighted");
        level.flags = level_flags(line);
        self.world.level = level;
        self.world.depth = int(&line.fields, "depth") as usize;
        (self.sq, self.mons, self.rows) = Default::default();
        self.off.clear();
        self.world.migrating.clear();
        self.residents.clear();
        (self.fresh, self.block) = (Vec::new(), true);
        assert_eq!(
            (int(&line.fields, "cols"), int(&line.fields, "rows")),
            (COLNO as i64, ROWNO as i64),
            "the engine's level is {COLNO} by {ROWNO}"
        );
        // `nroom` is the count of the `room` lines. The rest has no place in the engine:
        // ledger: save keys (M6b); special: which special level (C1 C3 N1 must add it,
        // do_name.c:988, makemon.c:168); flags: rndmongen (C1 makemon.c:1168) and the other
        // switches of levelflags that LevelFlags has no field for; dnum, dlevel: as the
        // hero's (M6b).
        for k in [
            "ledger",
            "flags (nommap, is_maze_lev, rndmongen, deathdrops, noautosearch, fumaroles, stormy, debug_mongen)",
            "special",
            "dnum",
            "dlevel",
        ] {
            self.skip("level", k);
        }
    }

    fn level_row(&mut self, y: usize, line: &StateLine) {
        let mut planes = std::collections::HashMap::new();
        for (k, v) in &line.fields {
            let text = v
                .as_str()
                .unwrap_or_else(|| panic!("level row {k} is not a plane"));
            planes.insert(
                k.clone(),
                plane(text, 2).unwrap_or_else(|e| panic!("level row {y} {k}: {e}")),
            );
        }
        // seenv: vision_recalc vision.c:514,530,651 (S1 must add it)
        self.skip("level", "row.seenv");
        let get =
            |k: &str, x: usize| planes.get(k).and_then(|p| p.get(x)).copied().unwrap_or(0) as i64;
        for x in 1..COLNO {
            let typ = get("typ", x) - 128;
            let horizontal = get("bits", x) & 1 == 1;
            let tile = tile_of(typ, get("flags", x), horizontal, false);
            self.world.level.set_tile(coord(x as i64, y as i64), tile);
            let lit = get("bits", x) >> 1 & 1 == 1;
            self.world.level.lit.as_mut().expect("light grid")[x][y] = lit;
        }
        self.rows.insert(y, planes);
        for x in 1..COLNO {
            self.set_sq_room(x, y);
        }
    }

    /// The square's `roomno`, `edge` and `horizontal` from its model.
    // C: rm.h struct rm roomno, edge, horizontal
    pub(super) fn set_sq_room(&mut self, x: usize, y: usize) {
        let room = sq_room_of(&self.sq_model(x, y));
        let c = coord(x as i64, y as i64);
        if room == SqRoom::default() {
            self.world.level.sq.remove(&c);
        } else {
            self.world.level.sq.insert(c, room);
        }
    }

    fn level_stair(&mut self, line: &StateLine) {
        let at = line
            .words
            .get(1)
            .and_then(|w| w.split_once(','))
            .expect("level stair x,y");
        let (x, y): (i64, i64) = (at.0.parse().unwrap_or(0), at.1.parse().unwrap_or(0));
        let up = int(&line.fields, "up") != 0;
        let c = coord(x, y);
        // a scenario may have filled the square of the stairs with water
        if matches!(self.world.level.get_tile(c), Tile::Stairs { .. }) {
            self.world.level.set_tile(c, Tile::Stairs { up });
        }
        if up {
            self.world.level.stairs_up = c;
        } else {
            self.world.level.stairs_down = c;
        }
        // a staircase has no destination in the engine: mon_arrive dog.c:512-524 (P),
        // makemon_rnd_goodpos makemon.c:1119 (C1); ladders and `traversed`: M6b
        for k in ["to", "traversed", "ladder"] {
            self.skip("level", &format!("stair.{k}"));
        }
    }

    /// The model of a square: the planes of its row under the fields of its
    /// `sq` lines.
    pub(super) fn sq_model(&self, x: usize, y: usize) -> Fields {
        let mut f = Fields::new();
        if let Some(rows) = self.rows.get(&y) {
            let get = |k: &str| rows.get(k).and_then(|p| p.get(x)).copied().unwrap_or(0) as i64;
            f.insert("typ".into(), (get("typ") - 128).into());
            f.insert("flags".into(), get("flags").into());
            f.insert("lit".into(), (get("bits") >> 1 & 1).into());
            f.insert("horizontal".into(), (get("bits") & 1).into());
            f.insert("edge".into(), (get("bits") >> 3 & 1).into());
            f.insert("roomno".into(), get("roomno").into());
            f.insert("candig".into(), (get("bits") >> 4 & 1).into());
        }
        if let Some(own) = self.sq.get(&(x, y)) {
            merge(&mut f, own);
        }
        f
    }

    /// A `sq <x> <y> ...` line.
    pub(super) fn sq_line(&mut self, line: &StateLine) {
        let (x, y) = (
            line.word_int(0).unwrap_or(0) as usize,
            line.word_int(1).unwrap_or(0) as usize,
        );
        for key in line.fields.keys() {
            assert!(SQ_KEYS.contains(&key.as_str()), "unknown sq field {key}");
        }
        let model = self.sq.entry((x, y)).or_default();
        merge(model, &line.fields);
        let f = &line.fields;
        let c = coord(x as i64, y as i64);
        if SQ_ROOM_KEYS.iter().any(|k| f.contains_key(*k)) {
            self.set_sq_room(x, y);
        }
        if ["typ", "flags", "horizontal"]
            .iter()
            .any(|k| f.contains_key(*k))
        {
            let all = self.sq_model(x, y);
            let up = c == self.world.level.stairs_up;
            let tile = tile_of_model(&all, up);
            self.world.level.set_tile(c, tile);
        }
        if let Some(v) = f.get("lit") {
            self.world.level.lit.as_mut().expect("light grid")[x][y] = v.as_i64() != Some(0);
        }
        if let Some(t) = f.get("trap") {
            self.set_trap(c, t);
        }
        if let Some(e) = f.get("engr") {
            self.set_engraving(c, e);
        }
        if let Some(list) = f.get("pile").and_then(Value::as_array) {
            for old in self.world.arena.items_at_floor(c) {
                self.destroy_with_contents(old);
            }
            spawn_chain(
                &mut self.world,
                list,
                &ItemLocation::Floor(c),
                &mut self.skipped,
            );
        }
        if let Some(region) = f.get("region") {
            self.sq_region(c, region);
        }
    }
}

/// The square as a `sq` line writes the fields the engine holds.
pub fn sq_fields(w: &SimulationWorld, c: Coord) -> Fields {
    let (typ, flags) = typ_of(w.level.get_tile(c));
    let mut f = Fields::new();
    f.insert("typ".into(), typ.into());
    let tile = w.level.get_tile(c);
    let wall = w.level.sq.get(&c).map_or(0, |r| wall_bits(tile, r));
    f.insert("flags".into(), (flags | wall).into());
    if matches!(tile, Tile::Fountain { .. } | Tile::Grave { .. })
        && horizontal_of(tile, &SqRoom::default())
    {
        f.insert("horizontal".into(), 1.into());
    }
    f.insert("lit".into(), (w.level.lit_at(c) as i64).into());
    f.insert("trap".into(), trap_json(w, c));
    f.insert("engr".into(), engr_json(w, c));
    f.insert(
        "pile".into(),
        chain_fields(w, &ItemLocation::Floor(c)).into(),
    );
    f
}

/// The names of the fields of a square that differ from its model: the
/// terrain by `Tile` (not by C's number), the trap and engraving by what the
/// engine holds of them.
pub fn sq_diff(w: &SimulationWorld, c: Coord, model: &Fields) -> Vec<String> {
    let got = sq_fields(w, c);
    let mut out = Vec::new();
    let up = c == w.level.stairs_up;
    let want = tile_of_model(model, up);
    if &want != w.level.get_tile(c) {
        out.push("typ".into());
    }
    if int(&got, "lit") != int(model, "lit") {
        out.push("lit".into());
    }
    out.extend(room_diff(w, c, model));
    let same = |k: &str| {
        let (g, m) = (got.get(k), model.get(k));
        let zero = |v: Option<&Value>| v.is_none_or(|v| v.as_object().is_none_or(|o| o.is_empty()));
        if zero(g) && zero(m) {
            return true;
        }
        let (g, m) = (g.unwrap_or(&Value::Null), m.unwrap_or(&Value::Null));
        let of = |v: &Value, f: &str| v.get(f).cloned().unwrap_or(0.into());
        let held = |v: &Value| {
            of(v, "type")
                .as_i64()
                .map_or(1, |t| if t == 5 { 1 } else { t })
        };
        of(g, "text") == of(m, "text") && held(g) == held(m)
    };
    let none = Value::Null;
    out.extend(trap_diff(
        got.get("trap").unwrap_or(&none),
        model.get("trap").unwrap_or(&none),
    ));
    if !same("engr") {
        out.push("engr".into());
    }
    let list = |f: &Fields| {
        f.get("pile")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    out.extend(compare_chain(&list(&got), &list(model), "pile"));
    out
}

/// The `level` rows and the `sq` lines of the squares with something on
/// them, written from the world (what [`super::block_of`] puts after `level begin`).
pub(super) fn level_lines(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    for y in 0..ROWNO {
        let at = |x: usize| typ_of(w.level.get_tile(coord(x as i64, y as i64)));
        let typ: Vec<u32> = (0..COLNO).map(|x| (at(x).0 + 128) as u32).collect();
        let lit = |x: usize| w.level.lit_at(coord(x as i64, y as i64));
        let room = |x: usize| {
            w.level
                .sq
                .get(&coord(x as i64, y as i64))
                .copied()
                .unwrap_or_default()
        };
        let flags: Vec<u32> = (0..COLNO)
            .map(|x| {
                let tile = w.level.get_tile(coord(x as i64, y as i64));
                (at(x).1 | wall_bits(tile, &room(x))) as u32
            })
            .collect();
        let bits: Vec<u32> = (0..COLNO)
            .map(|x| {
                let r = room(x);
                let tile = w.level.get_tile(coord(x as i64, y as i64));
                let edge = u32::from(r.edge) << 3 | u32::from(r.candig) << 4;
                u32::from(horizontal_of(tile, &r)) | (lit(x) as u32) << 1 | edge
            })
            .collect();
        let roomno: Vec<u32> = (0..COLNO).map(|x| u32::from(room(x).roomno)).collect();
        out.push(format!(
            "level row {y} typ={} flags={} bits={} roomno={}",
            write_plane(&typ),
            write_plane(&flags),
            write_plane(&bits),
            write_plane(&roomno)
        ));
    }
    out
}
