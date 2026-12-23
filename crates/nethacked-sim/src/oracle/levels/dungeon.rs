//! The `level dgn` lines: the dungeon of one game, and the replay of `init_dungeons`.

use std::panic::{catch_unwind, AssertUnwindSafe};

use nethacked_arena::DLevel;
use serde_json::Value;

use super::super::{parse_draw, probe_field, Draw, TapeMiss};
use super::run::LevelReport;
use crate::dungeon::{Branch, BranchType, DFlags, DgnTopology, Dungeon, DungeonDef, SLevel};
use crate::world::SimulationWorld;

/// The `level dgn` lines of one game.
#[derive(Debug, Clone, Default)]
pub struct DungeonGame {
    pub seed: u64,
    /// `init_dungeons`' core draws, in order.
    pub draws: Vec<Draw>,
    tune: String,
    defs: Vec<DungeonDef>,
    branches: Vec<Vec<i64>>,
    levels: Vec<(String, DLevel, u8, u32)>,
}

fn list(text: &str) -> Vec<Value> {
    let json = text.split_once("list=").map_or("[]", |(_, l)| l);
    let v: Value = serde_json::from_str(json).unwrap_or_else(|e| panic!("dgn list: {e}"));
    v.as_array().cloned().unwrap_or_default()
}

// dungeon.h d_flags, as oraclestate.h writes it
fn dflags(n: u32) -> DFlags {
    DFlags {
        town: n & 1 != 0,
        hellish: n & 2 != 0,
        maze_like: n & 4 != 0,
        rogue_like: n & 8 != 0,
        align: (n >> 4 & 7) as u8,
        unconnected: n & 0x80 != 0,
    }
}

fn def_of(text: &str) -> DungeonDef {
    let line = format!(" {text}");
    let s = |k: &str| probe_field(&line, k).unwrap_or("").to_string();
    let n = |k: &str| {
        s(k).parse::<i32>()
            .unwrap_or_else(|e| panic!("dgn {k}: {e}"))
    };
    DungeonDef {
        dname: s("name"),
        proto: s("proto"),
        fill_lvl: s("fill"),
        themerms: s("themes"),
        flags: dflags(n("flags") as u32),
        entry_lev: n("entry") as i16,
        num_dunlevs: n("num") as i16,
        ledger_start: n("ledger"),
        depth_start: n("depth"),
        ..DungeonDef::default()
    }
}

fn level_of(v: &Value) -> (String, DLevel, u8, u32) {
    let n = |i: usize| v[i].as_i64().unwrap_or(0);
    let at = DLevel {
        dnum: n(1) as i16,
        dlevel: n(2) as i16,
    };
    let name = v[0].as_str().unwrap_or("").to_string();
    (name, at, n(3) as u8, n(4) as u32)
}

/// dungeon.c `level_map`: the field of the topology each special level's name names.
/// `fixup_level_locations` sets them; a replay without D1 needs them. The names are C's.
fn spec_of<'a>(t: &'a mut DgnTopology, name: &str) -> Option<&'a mut DLevel> {
    let quest = name.split_once('-').map(|(_, rest)| rest);
    // typed: dungeon.c:707-736 level_map, C matches these names
    Some(match name {
        "air" => &mut t.air_level,
        "asmodeus" => &mut t.asmodeus_level,
        "astral" => &mut t.astral_level,
        "baalz" => &mut t.baalzebub_level,
        "bigrm" => &mut t.bigroom_level,
        "castle" => &mut t.stronghold_level,
        "earth" => &mut t.earth_level,
        "fakewiz1" => &mut t.portal_level,
        "fire" => &mut t.fire_level,
        "juiblex" => &mut t.juiblex_level,
        "knox" => &mut t.knox_level,
        "medusa" => &mut t.medusa_level,
        "oracle" => &mut t.oracle_level,
        "orcus" => &mut t.orcus_level,
        "rogue" => &mut t.rogue_level,
        "sanctum" => &mut t.sanctum_level,
        "valley" => &mut t.valley_level,
        "water" => &mut t.water_level,
        "wizard1" => &mut t.wiz1_level,
        "wizard2" => &mut t.wiz2_level,
        "wizard3" => &mut t.wiz3_level,
        "minend" => &mut t.mineend_level,
        "soko1" => &mut t.sokoend_level,
        _ if quest == Some("strt") => &mut t.qstart_level,
        _ if quest == Some("loca") => &mut t.qlocate_level,
        _ if quest == Some("goal") => &mut t.nemesis_level,
        _ => return None,
    })
}

impl DungeonGame {
    /// One `level dgn <text>` line; `seed` and the first `draws` begin a game.
    pub(super) fn line(games: &mut Vec<Self>, text: &str) {
        let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
        let begins =
            word == "seed" || (word == "draws" && games.last().is_none_or(|g| !g.draws.is_empty()));
        if begins {
            games.push(DungeonGame::default());
        }
        let game = games.last_mut().expect("a dgn line before its game");
        match word {
            "seed" => game.seed = rest.parse().unwrap_or_else(|e| panic!("dgn seed: {e}")),
            "draws" => {
                let draw = |w: &str| parse_draw(&format!("{w} @init_dungeons dungeon.c:0"));
                game.draws = rest
                    .split(' ')
                    .map(|w| draw(w).unwrap_or_else(|| panic!("dgn draw {w}")))
                    .collect();
            }
            "begin" => {
                game.tune = probe_field(&format!(" {rest}"), "tune")
                    .unwrap_or("")
                    .into()
            }
            "dungeon" => game.defs.push(def_of(rest)),
            "branches" => {
                let row = |v: Value| {
                    let cells = v.as_array().cloned().unwrap_or_default();
                    cells.iter().map(|n| n.as_i64().unwrap_or(0)).collect()
                };
                game.branches = list(rest).into_iter().map(row).collect();
            }
            "levels" => game.levels = list(rest).iter().map(level_of).collect(),
            other => panic!("unknown level dgn line {other}"),
        }
    }

    fn branch(row: &[i64]) -> Branch {
        let at = |d: usize, l: usize| DLevel {
            dnum: row[d] as i16,
            dlevel: row[l] as i16,
        };
        let typ = [
            BranchType::Stair,
            BranchType::NoEnd1,
            BranchType::NoEnd2,
            BranchType::Portal,
        ][row[1] as usize];
        Branch {
            id: row[0] as i32,
            typ,
            end1: at(2, 3),
            end2: at(4, 5),
            end1_up: row[6] != 0,
        }
    }

    /// C's dungeon of this game. `boneid` and what play changes are not in the trace.
    pub fn dungeon(&self) -> Dungeon {
        let mut d = Dungeon {
            dungeons: self.defs.clone(),
            branches: self.branches.iter().map(|r| Self::branch(r)).collect(),
            tune: self.tune.clone(),
            ..Dungeon::default()
        };
        // the trace has no such field; C: dungeon.c:1081,1086 init_dungeons
        for (i, def) in d.dungeons.iter_mut().enumerate() {
            def.dunlev_ureached = i16::from(i == 0);
        }
        for (name, at, rndlevs, flags) in &self.levels {
            d.sp_levchn.push(SLevel {
                dlevel: *at,
                proto: name.clone(),
                boneid: 0,
                rndlevs: *rndlevs,
                flags: dflags(*flags),
            });
            if let Some(spec) = spec_of(&mut d.topology, name) {
                *spec = *at;
            }
        }
        // dungeon.c fixup_level_locations, the dungeons by name
        for (i, def) in d.dungeons.iter().enumerate() {
            let t = &mut d.topology;
            // typed: dungeon.c:1164-1168
            match def.dname.as_str() {
                "The Quest" => t.quest_dnum = i as i16,
                "Sokoban" => t.sokoban_dnum = i as i16,
                "The Gnomish Mines" => t.mines_dnum = i as i16,
                "Vlad's Tower" => t.tower_dnum = i as i16,
                "The Tutorial" => t.tutorial_dnum = i as i16,
                _ => {}
            }
        }
        d
    }
}

/// What the engine's dungeon has that is not C's, by what the trace writes.
fn dungeon_diffs(got: &Dungeon, want: &Dungeon) -> Vec<String> {
    let mut out = Vec::new();
    let mut same = |what: &str, ok: bool| {
        if !ok {
            out.push(format!("dungeon.{what}"));
        }
    };
    same("n_dgns", got.dungeons.len() == want.dungeons.len());
    for (i, (g, w)) in got.dungeons.iter().zip(&want.dungeons).enumerate() {
        let held = DungeonDef {
            boneid: 0,
            ..g.clone()
        };
        same(&format!("dungeons[{i}]"), held == *w);
    }
    same("branches", got.branches == want.branches);
    let levels = |d: &Dungeon| {
        let row = |l: &SLevel| (l.proto.clone(), l.dlevel, l.rndlevs, l.flags);
        d.sp_levchn.iter().map(row).collect::<Vec<_>>()
    };
    same("sp_levchn", levels(got) == levels(want));
    same("tune", got.tune == want.tune);
    same("topology", got.topology == want.topology);
    out
}

/// Runs `init_dungeons` on a new world with C's draws of the game and compares the dungeon.
pub fn replay_dungeon(game: &DungeonGame) -> LevelReport {
    replay_dungeon_with(game, &mut SimulationWorld::init_dungeons)
}

/// [`replay_dungeon`] with `engine` in place of `init_dungeons`.
pub fn replay_dungeon_with(
    game: &DungeonGame,
    engine: &mut dyn FnMut(&mut SimulationWorld),
) -> LevelReport {
    let mut w = SimulationWorld::new_with_seed(1);
    w.dungeon = Dungeon::default();
    w.attach_soft_tape(game.draws.clone());
    w.begin_replay_stubs();
    let run = catch_unwind(AssertUnwindSafe(|| engine(&mut w)));
    let mut report = LevelReport::new(game.draws.len());
    report.compared = w.tape_taken();
    report.stubs = w.take_replay_stubs();
    if let Err(p) = run {
        match p.downcast_ref::<TapeMiss>() {
            Some(m) => {
                let c = m.c.as_ref().map(|d| format!("{d:?}"));
                report.parted = Some(format!(
                    "draw {}: Rust {}; C {c:?}",
                    report.compared, m.rust
                ));
            }
            None => report.panic = Some(super::run::panic_text(p.as_ref())),
        }
    } else if w.tape_left() > 0 {
        report.parted = Some(format!("C made {} draws Rust did not", w.tape_left()));
    }
    report.diffs = dungeon_diffs(&w.dungeon, &game.dungeon());
    report.skipped.insert("dungeon.boneid".into());
    report
}
