//! The terrain of M6a in the state lines: the level's flags, the walls'
//! bits, the regions and timers, a second level, and the hero's pending
//! level change and dig (`tests/oracle/README.md`, *Terrain*).

use nethacked_dungeon::level::{LevelFlags, SqRoom};
use nethacked_dungeon::region::{NhRect, NhRegion};
use nethacked_dungeon::{WM_MASK, W_NONDIGGABLE, W_NONPASSWALL};
use nethacked_types::{Coord, Tile};
use serde_json::{json, Value};

use super::loader::{int, Loader};
use super::state::{Fields, StateLine};
use crate::carry_over::DigInfo;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::vault::typ::{DBWALL, TREE};
use crate::walls::SDOOR;
use crate::world::SimulationWorld;

/// C rm.h `IRONBARS`, which with `TREE` and `IS_STWALL` (`typ <= DBWALL`) are
/// the squares whose `flags` are `wall_info` (sp_lev.c sel_set_wall_property).
const IRONBARS: i64 = 22;

/// The [`SqRoom`] of a square's model.
// C: rm.h struct rm roomno, edge, horizontal, wall_info, candig
pub(super) fn sq_room_of(model: &Fields) -> SqRoom {
    let typ = int(model, "typ");
    let wall = typ <= i64::from(DBWALL) || typ == i64::from(TREE) || typ == IRONBARS;
    let bit = |b: i64| wall && int(model, "flags") & b != 0;
    let has_mode = typ <= i64::from(DBWALL) || typ == i64::from(SDOOR); // beside the door's mask
    let mode = int(model, "flags") as u8 & WM_MASK;
    SqRoom {
        roomno: int(model, "roomno") as u8,
        edge: int(model, "edge") != 0,
        horizontal: int(model, "horizontal") != 0,
        nondiggable: bit(i64::from(W_NONDIGGABLE)),
        nonpasswall: bit(i64::from(W_NONPASSWALL)),
        candig: int(model, "candig") != 0,
        wall_mode: if has_mode { mode } else { 0 },
        ..SqRoom::default()
    }
}

/// Whether the low bits of a square's `wall_info` are a wall mode (display.c
/// set_wall_state): a door keeps its mask there.
fn walled(t: &Tile) -> bool {
    matches!(
        t,
        Tile::Wall { .. } | Tile::SecretDoor { .. } | Tile::DrawbridgeWall
    )
}

/// The `wall_info` bits of a square, to go with its tile's `flags`.
pub(super) fn wall_bits(t: &Tile, r: &SqRoom) -> i64 {
    let mode = if walled(t) { r.wall_mode } else { 0 };
    i64::from(r.nondiggable) * i64::from(W_NONDIGGABLE)
        + i64::from(r.nonpasswall) * i64::from(W_NONPASSWALL)
        + i64::from(mode)
}

/// The names of the fields of [`SqRoom`] that differ from the model. `candig`
/// is not compared: hack.c sets it in play, and no `sq` line writes it.
/// `horizontal` of a fountain or a grave is the tile's (`blessed`,
/// `disturbed`), compared as `typ`.
pub(super) fn room_diff(w: &SimulationWorld, c: Coord, model: &Fields) -> Vec<String> {
    let got = w.level.sq.get(&c).copied().unwrap_or_default();
    let want = sq_room_of(model);
    let mode_held = walled(w.level.get_tile(c));
    let in_tile = matches!(
        w.level.get_tile(c),
        Tile::Fountain { .. } | Tile::Grave { .. }
    );
    [
        ("roomno", got.roomno == want.roomno),
        ("edge", got.edge == want.edge),
        ("horizontal", in_tile || got.horizontal == want.horizontal),
        ("nondiggable", got.nondiggable == want.nondiggable),
        ("nonpasswall", got.nonpasswall == want.nonpasswall),
        ("wall_mode", !mode_held || got.wall_mode == want.wall_mode),
    ]
    .into_iter()
    .filter(|(_, same)| !same)
    .map(|(name, _)| name.to_string())
    .collect()
}

/// `flags=` of `level begin`: what [`LevelFlags`] has of C's `levelflags`.
pub(super) fn level_flags(line: &StateLine) -> LevelFlags {
    let n = |k: &str| {
        let flags = line.fields.get("flags").and_then(|f| f.get(k));
        flags.and_then(Value::as_i64).unwrap_or(0)
    };
    let on = |k: &str| n(k) != 0;
    LevelFlags {
        has_shop: on("has_shop"),
        has_vault: on("has_vault"),
        has_zoo: on("has_zoo"),
        has_court: on("has_court"),
        has_morgue: on("has_morgue"),
        has_beehive: on("has_beehive"),
        has_barracks: on("has_barracks"),
        has_temple: on("has_temple"),
        has_swamp: on("has_swamp"),
        has_town: on("has_town"),
        sokoban_rules: on("sokoban_rules"),
        hardfloor: on("hardfloor"),
        is_cavernous_lev: on("is_cavernous_lev"),
        arboreal: on("arboreal"),
        graveyard: on("graveyard"),
        temperature: n("temperature") as i8,
        nfountains: n("nfountains") as u8,
        nsinks: n("nsinks") as u8,
        is_maze_lev: on("is_maze_lev"),
        nommap: on("nommap"),
        rndmongen: on("rndmongen"),
        deathdrops: on("deathdrops"),
        noautosearch: on("noautosearch"),
        fumaroles: on("fumaroles"),
        stormy: on("stormy"),
        premapped: on("premapped"),
        ..LevelFlags::default()
    }
}

/// The `flags=` of the world's level.
pub(super) fn level_flags_json(w: &SimulationWorld) -> Value {
    let (l, f) = (&w.level, &w.level.flags);
    let b = i64::from;
    json!({ "noteleport": b(l.no_teleport), "shortsighted": b(l.shortsighted),
        "has_temple": b(f.has_temple), "has_shop": b(f.has_shop), "has_vault": b(f.has_vault),
        "has_zoo": b(f.has_zoo), "has_court": b(f.has_court), "has_morgue": b(f.has_morgue),
        "has_beehive": b(f.has_beehive), "has_barracks": b(f.has_barracks),
        "has_swamp": b(f.has_swamp), "has_town": b(f.has_town),
        "sokoban_rules": b(f.sokoban_rules), "hardfloor": b(f.hardfloor), "is_cavernous_lev": b(f.is_cavernous_lev),
        "arboreal": b(f.arboreal), "graveyard": b(f.graveyard),
        "temperature": f.temperature, "nfountains": f.nfountains, "nsinks": f.nsinks })
}

/// One region of `level regions`, by C's field names.
fn region_of(v: &Value) -> NhRegion {
    let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let rect = |r: &Value| {
        let at = |i: usize| r.get(i).and_then(Value::as_i64).unwrap_or(0) as i16;
        NhRect {
            lx: at(0),
            ly: at(1),
            hx: at(2),
            hy: at(3),
        }
    };
    let list = |k: &str| v.get(k).and_then(Value::as_array).into_iter().flatten();
    NhRegion {
        bounding_box: v.get("box").map(rect).unwrap_or_default(),
        rects: list("rects").map(rect).collect(),
        attach_2_u: n("attach_2_u") != 0,
        attach_2_m: n("attach_2_m") as u32,
        enter_msg: text("enter_msg"),
        leave_msg: text("leave_msg"),
        ttl: n("ttl"),
        expire_f: n("expire_f") as i16,
        can_enter_f: n("can_enter_f") as i16,
        enter_f: n("enter_f") as i16,
        can_leave_f: n("can_leave_f") as i16,
        leave_f: n("leave_f") as i16,
        inside_f: n("inside_f") as i16,
        player_flags: n("player_flags") as u32,
        monsters: list("monsters")
            .filter_map(Value::as_u64)
            .map(|m| m as u32)
            .collect(),
        visible: n("visible") != 0,
        glyph: n("glyph") as i32,
        arg: n("arg") as i32,
    }
}

fn region_json(r: &NhRegion) -> Value {
    let rect = |r: &NhRect| json!([r.lx, r.ly, r.hx, r.hy]);
    let mut v = json!({ "box": rect(&r.bounding_box),
        "rects": r.rects.iter().map(rect).collect::<Vec<_>>(),
        "attach_2_u": i64::from(r.attach_2_u), "attach_2_m": r.attach_2_m, "ttl": r.ttl,
        "expire_f": r.expire_f, "can_enter_f": r.can_enter_f, "enter_f": r.enter_f,
        "can_leave_f": r.can_leave_f, "leave_f": r.leave_f, "inside_f": r.inside_f,
        "player_flags": r.player_flags, "visible": i64::from(r.visible), "glyph": r.glyph,
        "arg": r.arg, "monsters": r.monsters });
    if let Some(m) = &r.enter_msg {
        v["enter_msg"] = json!(m);
    }
    if let Some(m) = &r.leave_msg {
        v["leave_msg"] = json!(m);
    }
    v
}

/// C timeout.h `TIMER_LEVEL` (a square's timer) and `TIMER_OBJECT`.
const TIMER_LEVEL: i64 = 1;
const TIMER_OBJECT: i64 = 3;
/// C timeout.h `enum timeout_types`: `ROT_ORGANIC`, `ROT_CORPSE`,
/// `REVIVE_MON`, `ZOMBIFY_MON` and `HATCH_EGG` of an object, `MELT_ICE_AWAY` of a square.
const OBJECT_FUNCTIONS: [i64; 5] = [0, 1, 2, 3, super::attack_fields::HATCH_EGG];
const MELT_ICE_AWAY: i64 = 8;

/// What a timer the engine can hold is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum On {
    Object(u32),
    Spot(i64, i64),
}

/// `(on, func, when)` of an entry of `level timers`.
type Held = (On, i64, i64);

/// The entry of `level timers` the engine can hold.
fn held_timer(t: &Value) -> Option<Held> {
    let n = |k: &str| t.get(k).and_then(Value::as_i64);
    let func = n("func")?;
    let on = match n("kind")? {
        TIMER_OBJECT if OBJECT_FUNCTIONS.contains(&func) => On::Object(n("o_id")? as u32),
        TIMER_LEVEL if func == MELT_ICE_AWAY => On::Spot(n("x")?, n("y")?),
        _ => return None,
    };
    Some((on, func, n("when")?))
}

/// The engine's timers of the current level's squares and objects and the pack.
fn timers_of(w: &SimulationWorld) -> Vec<Held> {
    let entries = w.object_timers.entries().iter();
    let mut out: Vec<_> = entries
        // the engine keeps a lamp's timer but no light begins one yet
        // not modelled: begin_burn's timer (timeout.c, M7b)
        .filter(|t| t.kind != ObjectTimerKind::BurnObject)
        .filter_map(|t| {
            let on = match t.target {
                ObjectTimerTarget::Active(id) => On::Object(w.arena.items.get(id)?.obj.o_id),
                ObjectTimerTarget::Spot(at) => On::Spot(at.x as i64, at.y as i64),
                _ => return None,
            };
            let func = super::attack_fields::function_of_kind(t.kind);
            Some((on, func, t.due as i64))
        })
        .collect();
    out.sort();
    out
}

/// An entry of `level timers`, in C's form.
fn timer_json((on, func, when): Held) -> Value {
    match on {
        On::Object(o) => json!({"kind": TIMER_OBJECT, "func": func, "when": when, "o_id": o}),
        On::Spot(x, y) => {
            json!({"kind": TIMER_LEVEL, "func": func, "when": when, "x": x, "y": y})
        }
    }
}

/// The `level regions` and `level timers` lines of the world.
pub(super) fn list_lines(w: &SimulationWorld) -> [String; 2] {
    let regions: Vec<Value> = w.level.regions.iter().map(region_json).collect();
    let timers: Vec<Value> = timers_of(w).into_iter().map(timer_json).collect();
    let line = |word: &str, list: Vec<Value>| {
        format!(
            "level {word} n={} list={}",
            list.len(),
            Value::from(list.clone())
        )
    };
    [line("regions", regions), line("timers", timers)]
}

/// Cancels the squares' timers that `gone` picks.
fn cancel_spot_timers(w: &mut SimulationWorld, gone: impl Fn(ObjectTimerTarget) -> bool) {
    let entries = w.object_timers.entries().iter();
    let targets: Vec<_> = entries.map(|t| t.target).filter(|t| gone(*t)).collect();
    for target in targets {
        w.cancel_object_timers(target);
    }
}

impl Loader {
    /// `level regions`: C's `gr.regions`, whole each time.
    pub(super) fn level_regions(&mut self, line: &StateLine) {
        let list = line.fields.get("list").and_then(Value::as_array);
        self.world.level.regions = list.into_iter().flatten().map(region_of).collect();
    }

    /// A `sq` line's `region`, the cloud over one square. A trace older than the
    /// `level regions` lines (none has `level timers` either) holds the clouds
    /// nowhere else, so each such square is a region of its own; `{}` takes it
    /// away. A newer trace's `level regions` lines hold them whole.
    ///
    /// A square newly clouded waits for the next `ret`: C has not looked round
    /// since it made the cloud (`vision_full_recalc` waits for `vision_recalc`,
    /// which the trace does not record), so the call runs with what she saw
    /// before. `engulf-mm` and `death-vampire` need both halves.
    // C: region.c add_region; mon.c movemon_singlemon
    pub(super) fn sq_region(&mut self, at: Coord, cloud: &Value) {
        if self.level_timers.is_some() {
            return;
        }
        let rect = json!([at.x, at.y, at.x, at.y]);
        let here = region_of(&json!({ "box": rect })).bounding_box;
        let regions = &mut self.world.level.regions;
        let seen = regions.iter().any(|r| r.bounding_box == here);
        regions.retain(|r| r.bounding_box != here);
        self.new_clouds.retain(|r| r.bounding_box != here);
        if cloud.get("glyph").is_none() {
            return;
        }
        let region = region_of(&json!({ "box": rect, "rects": [rect], "visible": 1,
            "glyph": cloud["glyph"], "ttl": cloud["ttl"], "arg": cloud["gas"],
            "expire_f": -1, "can_enter_f": -1, "enter_f": -1, "can_leave_f": -1,
            "leave_f": -1, "inside_f": -1 }));
        match seen {
            true => regions.push(region),
            false => self.new_clouds.push(region),
        }
    }

    /// `level timers`: the squares' timers are started (an object's own
    /// `timers` starts its timer) and the list is kept for
    /// [`Self::timers_diff`]; what the engine cannot hold is skipped.
    pub(super) fn level_timers_line(&mut self, line: &StateLine) {
        let list = line.fields.get("list").cloned().unwrap_or_default();
        cancel_spot_timers(&mut self.world, |t| matches!(t, ObjectTimerTarget::Spot(_)));
        // C's queue order: each insertion goes before its ties
        for t in list.as_array().into_iter().flatten().rev() {
            match held_timer(t) {
                Some((On::Spot(x, y), _, when)) => self.start_melt(x, y, when),
                Some(_) => {}
                None => {
                    let (kind, func) = (&t["kind"], &t["func"]);
                    self.skip("level", &format!("timers (kind {kind}, function {func})"));
                }
            }
        }
        self.level_timers = Some(list);
    }

    fn start_melt(&mut self, x: i64, y: i64, when: i64) {
        let at = Coord::new_unchecked(x as usize, y as usize);
        let target = ObjectTimerTarget::Spot(at);
        let kind = ObjectTimerKind::MeltIceAway;
        self.world
            .start_object_timer_at(target, kind, u64::try_from(when).ok())
            .unwrap_or_else(|e| panic!("melt timer at {x},{y}: {e:?}"));
    }

    /// The timers of `got` against the last `level timers` line, for the
    /// squares and the objects the lines made (a buried one is in none);
    /// empty without a line.
    pub fn timers_diff(&self, got: &SimulationWorld) -> Vec<String> {
        let Some(list) = &self.level_timers else {
            return Vec::new();
        };
        let items = self.world.arena.items.iter();
        let known: std::collections::HashSet<u32> = items.map(|(_, i)| i.obj.o_id).collect();
        let made = |t: &Held| match t.0 {
            On::Object(o) => known.contains(&o),
            On::Spot(..) => true,
        };
        let entries = list.as_array().into_iter().flatten();
        let mut want: Vec<_> = entries.filter_map(held_timer).filter(made).collect();
        want.sort();
        let have: Vec<_> = timers_of(got).into_iter().filter(made).collect();
        if want == have {
            return Vec::new();
        }
        vec![format!("timers: C {want:?}, Rust {have:?}")]
    }

    /// Before a `level begin`: a level at another depth is left behind as a
    /// visited one (`stored_levels`), so that the engine can go back to it,
    /// and the lines replace what was stored of the one that comes.
    pub(super) fn leave_level(&mut self, next: usize) {
        if std::mem::replace(&mut self.level_loaded, true) && next != self.world.depth {
            self.end_group();
            self.half_told = true;
            self.world.pack_current_level(&[]);
            let key = (self.world.current_branch, next);
            self.world.stored_levels.retain(|(k, _)| *k != key);
            cancel_spot_timers(&mut self.world, |t| {
                matches!(t, ObjectTimerTarget::CachedSpot { branch, depth, .. }
                    if (branch, depth) == key)
            });
        }
        self.level_timers = None;
    }
}

/// The keys of a `hero` line that are the world's `carry` and `plight`.
pub(super) fn hero_fields_of(w: &SimulationWorld) -> Fields {
    let d = &w.carry.digging;
    let pos = d.pos.map_or((0, 0), |c| (c.x, c.y));
    let b = i64::from;
    let digging = json!({ "effort": d.effort, "level": [d.level.0, d.level.1],
        "pos": [pos.0, pos.1], "lastdigtime": d.lastdigtime, "down": b(d.down),
        "chew": b(d.chew), "warned": b(d.warned), "quiet": b(d.quiet) });
    [
        ("utotype", w.carry.goto.utotype.into()),
        ("uinwater", b(w.plight.uinwater).into()),
        ("digging", digging),
    ]
    .into_iter()
    .map(|(k, v): (&str, Value)| (k.to_string(), v))
    .collect()
}

/// `context.digging` (context.h `struct dig_info`); a `pos` of 0,0 is none.
fn digging_of(v: &Value) -> DigInfo {
    let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    let at = |k: &str, i: usize| v.get(k).and_then(|p| p.get(i)).and_then(Value::as_i64);
    let pair = |k: &str| (at(k, 0).unwrap_or(0), at(k, 1).unwrap_or(0));
    let ((dnum, dlevel), (x, y)) = (pair("level"), pair("pos"));
    DigInfo {
        effort: n("effort") as i32,
        level: (dnum as i16, dlevel as i16),
        pos: (x > 0).then(|| Coord::new_unchecked(x as usize, y as usize)),
        lastdigtime: n("lastdigtime"),
        down: n("down") != 0,
        chew: n("chew") != 0,
        warned: n("warned") != 0,
        quiet: n("quiet") != 0,
    }
}

/// Sets `utotype`, `uinwater` and `digging` from a `hero` line.
pub(super) fn apply_hero(w: &mut SimulationWorld, f: &Fields) {
    if let Some(v) = f.get("utotype").and_then(Value::as_i64) {
        w.carry.goto.utotype = v as u32;
    }
    if let Some(v) = f.get("uinwater").and_then(Value::as_i64) {
        w.plight.uinwater = v != 0;
    }
    if let Some(v) = f.get("digging") {
        w.carry.digging = digging_of(v);
    }
}
