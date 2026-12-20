//! `level` and `sq` lines: the terrain, the light grid, traps, engravings and
//! floor objects of a level. The engine's `Tile` is coarser than C's
//! `levl[x][y].typ`: corners, tees, trees, iron bars, fountains and the like
//! become the nearest `Tile`, and the report says so.

use nethacked_arena::ItemLocation;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_dungeon::level::DungeonLevel;
use nethacked_types::{Alignment, Coord, DoorState, Tile, TrapRecord, TrapState, TrapType};
use nethacked_types::{COLNO, ROWNO};
use serde_json::{json, Value};

use super::loader::{int, merge, Loader};
use super::objects::{chain_fields, compare_chain, spawn_chain};
use super::state::{plane, write_plane, Fields, StateLine};
use crate::world::SimulationWorld;

const SQ_KEYS: [&str; 7] = ["typ", "flags", "lit", "trap", "engr", "pile", "region"];

/// C `ttyp` and the engine's trap type (trap.h:60-81).
const TRAPS: [(i64, TrapType); 13] = [
    (1, TrapType::Arrow),
    (2, TrapType::Dart),
    (3, TrapType::RockFall),
    (8, TrapType::SleepingGas),
    (9, TrapType::Rust),
    (10, TrapType::Fire),
    (11, TrapType::Pit),
    (12, TrapType::SpikedPit),
    (15, TrapType::Teleport),
    (16, TrapType::LevelTeleport),
    (18, TrapType::Web),
    (21, TrapType::AntiMagic),
    (22, TrapType::Polymorph),
];

fn align_mask(a: Alignment) -> i64 {
    match a {
        Alignment::Chaotic => 1,
        Alignment::Neutral => 2,
        Alignment::Lawful => 4,
        Alignment::Unaligned => 0,
    }
}

fn mask_align(m: i64) -> Alignment {
    match m & 7 {
        1 => Alignment::Chaotic,
        2 => Alignment::Neutral,
        4 => Alignment::Lawful,
        _ => Alignment::Unaligned,
    }
}

/// The `Tile` of C's `typ` and `flags` (rm.h:51-90, `doormask`, `altarmask`).
/// `up` says which way a staircase goes.
pub(super) fn tile_of(typ: i64, flags: i64, up: bool) -> Tile {
    match typ {
        1 | 3..=13 | 22 => Tile::Wall { horizontal: false },
        2 => Tile::Wall { horizontal: true },
        14 => Tile::SecretDoor { locked: false },
        16 => Tile::Pool { frozen: false },
        17 | 18 => Tile::Moat,
        19 => Tile::Drawbridge { open: false },
        20 | 21 => Tile::Lava,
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
        26 | 27 => Tile::Stairs { up },
        28..=31 | 25 | 35 | 36 => Tile::Room,
        32 => Tile::Altar {
            align: mask_align(flags),
        },
        33 => Tile::Pool { frozen: true },
        34 => Tile::Drawbridge { open: true },
        _ => Tile::Stone,
    }
}

/// C's `typ` and `flags` of a `Tile` (the inverse of [`tile_of`], for the
/// tiles that have one).
pub(super) fn typ_of(t: &Tile) -> (i64, i64) {
    match t {
        Tile::Stone => (0, 0),
        Tile::Wall { horizontal } => (if *horizontal { 2 } else { 1 }, 0),
        Tile::Corr => (24, 0),
        Tile::Door { state, trapped } => {
            let m = match state {
                DoorState::Broken => 1,
                DoorState::Open => 2,
                DoorState::Closed => 4,
                DoorState::Locked => 8,
                DoorState::NoDoor => 0,
            };
            (23, m | if *trapped { 0x10 } else { 0 })
        }
        Tile::SecretDoor { .. } => (14, 0),
        Tile::Stairs { .. } | Tile::BranchStairs { .. } => (26, 0),
        Tile::Altar { align } | Tile::HighAltar { align } => (32, align_mask(*align)),
        Tile::Drawbridge { open } => (if *open { 34 } else { 19 }, 0),
        Tile::Moat => (17, 0),
        Tile::Pool { frozen } => (if *frozen { 33 } else { 16 }, 0),
        Tile::Lava => (20, 0),
        Tile::Room | Tile::Pit { .. } => (25, 0),
    }
}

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
            // O1: the doors table (svd.doors); X2 compares it
            Some("doors") => {}
            other => panic!("unknown level line {other:?}"),
        }
    }

    fn level_begin(&mut self, line: &StateLine) {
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
        self.world.level = level;
        self.world.depth = int(&line.fields, "depth") as usize;
        (self.sq, self.mons, self.rows) = Default::default();
        self.off.clear();
        self.world.migrating.clear();
        (self.fresh, self.block) = (Vec::new(), true);
        assert_eq!(
            (int(&line.fields, "cols"), int(&line.fields, "rows")),
            (COLNO as i64, ROWNO as i64),
            "the engine's level is {COLNO} by {ROWNO}"
        );
        // `nroom` is the count of the `room` lines. The rest has no place in the engine:
        // ledger: save keys (M6); special: which special level (C1 C3 N1 must add it,
        // do_name.c:988, makemon.c:168); flags: rndmongen (C1 makemon.c:1168), temperature (C1 makemon.c:1641); has_temple is
        // the rooms; dnum, dlevel: as the hero's (M6).
        for k in [
            "ledger",
            "flags (but noteleport, shortsighted)",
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
        // seenv: vision_recalc vision.c:514,530,651 (S1 must add it);
        // roomno: follows from the `level room` lines (`in_rooms`), but for an
        // irregular room (M6)
        for k in ["seenv", "roomno"] {
            self.skip("level", &format!("row.{k}"));
        }
        let get =
            |k: &str, x: usize| planes.get(k).and_then(|p| p.get(x)).copied().unwrap_or(0) as i64;
        let mut lossy = false;
        for x in 1..COLNO {
            let typ = get("typ", x) - 128;
            lossy |= matches!(typ, 3..=13 | 15 | 21 | 22 | 28..=31 | 35 | 36);
            let tile = tile_of(typ, get("flags", x), false);
            self.world.level.set_tile(coord(x as i64, y as i64), tile);
            let lit = get("bits", x) >> 1 & 1 == 1;
            self.world.level.lit.as_mut().expect("light grid")[x][y] = lit;
        }
        if lossy {
            // no Tile for a tree, iron bars, a sink or a fountain: mfndpos mon.c:2214
            // (W1), holds_up_web monmove.c:1235, set_mimic_sym makemon.c:2420 (C2)
            self.skip(
                "level",
                "typ (corners, tees, trees, bars, sinks, fountains: the nearest Tile)",
            );
        }
        self.rows.insert(y, planes);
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
        // makemon_rnd_goodpos makemon.c:1119 (C1); ladders and `traversed`: M6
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
        if f.contains_key("typ") || f.contains_key("flags") {
            let all = self.sq_model(x, y);
            let up = c == self.world.level.stairs_up;
            self.world
                .level
                .set_tile(c, tile_of(int(&all, "typ"), int(&all, "flags"), up));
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
        if f.contains_key("region") {
            self.skip("sq", "region");
        }
    }

    fn set_trap(&mut self, c: Coord, t: &Value) {
        self.world.level.traps.remove(&c);
        let n = |k: &str| t.get(k).and_then(Value::as_i64).unwrap_or(0);
        if t.as_object().is_none_or(|o| o.is_empty()) {
            return;
        }
        let Some((_, trap_type)) = TRAPS.iter().find(|(c, _)| *c == n("ttyp")) else {
            self.skip(
                "sq",
                "trap (a type the engine has no TrapType for is not placed)",
            );
            return;
        };
        let state = if n("seen") != 0 {
            TrapState::Revealed
        } else {
            TrapState::Hidden
        };
        let rec = TrapRecord {
            id: c.x * 100 + c.y,
            trap_type: *trap_type,
            state,
            coord: c,
        };
        self.world.level.traps.insert(c, rec);
        for k in ["once", "madeby_u", "dnum", "dlevel", "launch"] {
            self.skip("sq", &format!("trap.{k}"));
        }
    }

    fn set_engraving(&mut self, c: Coord, e: &Value) {
        self.world.level.engravings.remove(&c);
        if e.as_object().is_none_or(|o| o.is_empty()) {
            return;
        }
        let text = e
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let kind = e.get("type").and_then(Value::as_i64).unwrap_or(1);
        if kind > 4 {
            // C's ENGR_BLOOD and HEADSTONE: the engine has dust, carved, burned and marked
            self.skip("sq", "engr.type (blood and headstone are held as dust)");
        }
        let medium = match kind {
            2 => EngravingMedium::Carved(0),
            3 => EngravingMedium::Burned,
            4 => EngravingMedium::Marked(0),
            _ => EngravingMedium::Dust(0),
        };
        self.world
            .level
            .engravings
            .insert(c, Engraving { text, medium });
        for k in ["guardobjects", "nowipeout", "time"] {
            self.skip("sq", &format!("engr.{k}"));
        }
    }
}

/// The trap and the engraving of a square as the `sq` line writes them.
fn trap_json(w: &SimulationWorld, c: Coord) -> Value {
    let Some(t) = w.level.traps.get(&c) else {
        return json!({});
    };
    let ttyp = TRAPS
        .iter()
        .find(|(_, tt)| *tt == t.trap_type)
        .map_or(0, |(n, _)| *n);
    json!({"ttyp": ttyp, "seen": (t.state == TrapState::Revealed) as i64})
}

fn engr_json(w: &SimulationWorld, c: Coord) -> Value {
    let Some(e) = w.level.engravings.get(&c) else {
        return json!({});
    };
    let ty = match e.medium {
        EngravingMedium::Dust(_) => 1,
        EngravingMedium::Carved(_) => 2,
        EngravingMedium::Burned => 3,
        EngravingMedium::Marked(_) => 4,
    };
    json!({"text": e.text, "type": ty})
}

/// The square as a `sq` line writes the fields the engine holds.
pub fn sq_fields(w: &SimulationWorld, c: Coord) -> Fields {
    let (typ, flags) = typ_of(w.level.get_tile(c));
    let mut f = Fields::new();
    f.insert("typ".into(), typ.into());
    f.insert("flags".into(), flags.into());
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
    let want = tile_of(int(model, "typ"), int(model, "flags"), up);
    if &want != w.level.get_tile(c) {
        out.push("typ".into());
    }
    if int(&got, "lit") != int(model, "lit") {
        out.push("lit".into());
    }
    let same = |k: &str| {
        let (g, m) = (got.get(k), model.get(k));
        let zero = |v: Option<&Value>| v.is_none_or(|v| v.as_object().is_none_or(|o| o.is_empty()));
        if zero(g) && zero(m) {
            return true;
        }
        let (g, m) = (g.unwrap_or(&Value::Null), m.unwrap_or(&Value::Null));
        let of = |v: &Value, f: &str| v.get(f).cloned().unwrap_or(0.into());
        match k {
            "trap" => ["ttyp", "seen"].iter().all(|f| of(g, f) == of(m, f)),
            _ => {
                let held = |v: &Value| {
                    of(v, "type")
                        .as_i64()
                        .map_or(1, |t| if t > 4 { 1 } else { t })
                };
                of(g, "text") == of(m, "text") && held(g) == held(m)
            }
        }
    };
    out.extend(
        ["trap", "engr"]
            .into_iter()
            .filter(|k| !same(k))
            .map(String::from),
    );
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
        let flags: Vec<u32> = (0..COLNO).map(|x| at(x).1 as u32).collect();
        let lit = |x: usize| w.level.lit_at(coord(x as i64, y as i64));
        let bits: Vec<u32> = (0..COLNO).map(|x| (lit(x) as u32) << 1).collect();
        out.push(format!(
            "level row {y} typ={} flags={} bits={}",
            write_plane(&typ),
            write_plane(&flags),
            write_plane(&bits)
        ));
    }
    out
}
