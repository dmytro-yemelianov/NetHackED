//! `ways.json`: over a run of seeds, the depths `init_dungeons` gave each
//! branch and special level, and what `load_special` put on each level file
//! under every one of them.

use std::collections::BTreeMap;

use nethacked_arena::ItemLocation;
use nethacked_data::level_files::LEVEL_FILES;
use nethacked_sim::SimulationWorld;
use nethacked_types::BranchId;
use serde_json::{json, Map, Value};

use crate::census::{census, intersect, Count, Names, KINDS};
use crate::{rows, text, SCHEMA};

const ROLE_ROWS: &str = include_str!("../../../data/nethack-5.0/roles.toml");

/// The levels of the Quest, as `dungeon.lua` names them before the role's.
const QUEST: [&str; 3] = ["strt", "loca", "goal"];

/// A role: `roles.toml`'s `monster` (C's `PM_*` without its prefix, the code
/// of `artifacts.toml` and of the words), name and `filecode`.
pub(crate) struct Role {
    pub(crate) pm: String,
    pub(crate) name: String,
    file: String,
}

pub(crate) fn roles() -> Vec<Role> {
    let role = |row: Map<String, Value>| {
        let get = |key| text(&row, key).expect("a role's text").to_owned();
        Role {
            pm: get("monster"),
            name: get("name"),
            file: get("filecode"),
        }
    };
    rows(ROLE_ROWS, "role").into_iter().map(role).collect()
}

/// What one level file showed.
#[derive(Default)]
struct File {
    role: Option<String>,
    loads: u32,
    kept: [Count; 5],
}

impl File {
    fn saw(&mut self, role: Option<&Role>, seen: [Count; 5]) {
        self.role = role.map(|r| r.pm.clone());
        if self.loads == 0 {
            self.kept = seen;
        } else {
            for (kept, next) in self.kept.iter_mut().zip(&seen) {
                intersect(kept, next);
            }
        }
        self.loads += 1;
    }
}

#[derive(Default)]
struct Level {
    /// Depth, and the number of seeds that put the level there.
    depths: BTreeMap<i32, u32>,
    files: BTreeMap<String, File>,
}

#[derive(Default)]
struct Ways {
    /// By dungeon and level, in the order first seen.
    levels: Vec<((String, String), Level)>,
    /// By the dungeons of the two ends.
    branches: Vec<((String, String), BTreeMap<i32, u32>)>,
}

/// The entry of `list` under `key`, made at the end if it is new.
fn at<'a, V: Default>(list: &'a mut Vec<((String, String), V)>, key: (&str, &str)) -> &'a mut V {
    let found = list
        .iter()
        .position(|(k, _)| (k.0.as_str(), k.1.as_str()) == key);
    let i = found.unwrap_or_else(|| {
        list.push(((key.0.to_owned(), key.1.to_owned()), V::default()));
        list.len() - 1
    });
    &mut list[i].1
}

/// The world of a new game's dungeon, with nothing of its own on the level.
pub(crate) fn game(seed: u64) -> SimulationWorld {
    let mut world = SimulationWorld::new_with_seed(seed);
    world.init_dungeons();
    let hero = world.player_id;
    world.arena.items.clear();
    world.arena.actors.retain(|id, _| id == hero);
    world
}

/// `file` loaded at `(dnum, dlevel)` of `base`'s dungeon, and counted.
fn load(
    base: &SimulationWorld,
    file: &str,
    (dnum, dlevel): (i16, i16),
    role: Option<&Role>,
    names: &Names,
) -> [Count; 5] {
    let mut world = base.clone();
    if let Some(role) = role {
        world.role_name = role.name.clone();
        world.role_id = (nethacked_data::RoleId::ALL.into_iter())
            .find(|r| format!("{r:?}") == role.name.replace("Archeo", "Archaeo"));
        world.role_init(); // her nemesis, who brings the Bell
    }
    world.current_branch = BranchId::ALL[dnum as usize];
    world.depth = dlevel as usize;
    world.in_mklev = true;
    world.oinit();
    world.clear_level_structures();
    let mut events = Vec::new();
    let loaded = world.load_special(file, &mut events);
    assert!(loaded, "{file}: {events:?}");
    census(&world, names, |at| *at != ItemLocation::Limbo)
}

/// The level files of the special level `proto`: its own, one of `variants`,
/// or one for each role. A level with no file in the data has none: C makes the
/// rogue level in code, and the tutorial's files are not extracted.
// C: mkmaze.c makemaz
fn files<'a>(proto: &str, variants: u8, roles: &'a [Role]) -> Vec<(String, Option<&'a Role>)> {
    if let Some(part) = proto.strip_prefix("x-") {
        let file = |r: &'a Role| (format!("{}-{part}.lua", r.file), Some(r));
        return roles.iter().map(file).collect();
    }
    let names = match variants {
        0 => vec![format!("{proto}.lua")],
        _ => (1..=variants).map(|n| format!("{proto}-{n}.lua")).collect(),
    };
    let there = |name: &String| LEVEL_FILES.iter().any(|f| f.0 == name);
    names
        .into_iter()
        .filter(there)
        .map(|name| (name, None))
        .collect()
}

/// `x-strt` for the name a role's file code was put in.
fn generic(proto: &str) -> String {
    match proto.split_once('-') {
        Some((_, part)) if QUEST.contains(&part) => format!("x-{part}"),
        _ => proto.to_owned(),
    }
}

impl Ways {
    fn add_seed(&mut self, seed: u64, roles: &[Role], names: &Names) {
        let base = game(seed);
        let dungeon = &base.dungeon;
        let dname = |dnum: i16| dungeon.dungeons[dnum as usize].dname.as_str();
        for special in &dungeon.sp_levchn {
            // the dummy level only shifts the depths
            if special.proto == "dummy" {
                continue;
            }
            let lev = special.dlevel;
            let proto = generic(&special.proto);
            let level = at(&mut self.levels, (dname(lev.dnum), &proto));
            *level.depths.entry(dungeon.depth(lev)).or_default() += 1;
            for (file, role) in files(&proto, special.rndlevs, roles) {
                let seen = load(&base, &file, (lev.dnum, lev.dlevel), role, names);
                level.files.entry(file).or_default().saw(role, seen);
            }
        }
        for branch in &dungeon.branches {
            // Fort Ludios's branch starts nowhere until C puts its portal in
            // a vault of a level as it is made
            let from = usize::from(branch.end1.dnum as u16) < dungeon.dungeons.len();
            let name = if from { dname(branch.end1.dnum) } else { "" };
            let depths = at(&mut self.branches, (name, dname(branch.end2.dnum)));
            if from {
                *depths.entry(dungeon.depth(branch.end1)).or_default() += 1;
            }
        }
    }
}

fn depths(seen: &BTreeMap<i32, u32>) -> Value {
    let one = |(depth, seeds): (&i32, &u32)| json!({ "depth": depth, "seeds": seeds });
    seen.iter().map(one).collect()
}

fn file_value(name: &str, file: &File) -> Value {
    let mut value = json!({ "file": name, "role": file.role, "loads": file.loads });
    for (kind, kept) in KINDS.iter().zip(&file.kept) {
        let one = |(id, count): (&String, &u32)| json!({ "id": id, "count": count });
        value[*kind] = kept.iter().map(one).collect();
    }
    value
}

/// `ways.json` over the `count` seeds from `first`.
pub fn ways_file(first: u64, count: u32) -> String {
    let (roles, names) = (roles(), Names::new());
    let mut ways = Ways::default();
    for seed in first..first + u64::from(count) {
        ways.add_seed(seed, &roles, &names);
    }
    let level = |((dungeon, proto), level): &((String, String), Level)| {
        let files = level.files.iter().map(|(n, f)| file_value(n, f));
        json!({ "dungeon": dungeon, "level": proto, "depths": depths(&level.depths),
                "files": files.collect::<Vec<_>>() })
        .to_string()
    };
    let branch = |((from, to), seen): &((String, String), BTreeMap<i32, u32>)| {
        let from = Some(from).filter(|f| !f.is_empty());
        json!({ "from": from, "to": to, "depths": depths(seen) }).to_string()
    };
    format!(
        "{{\"schema\":{SCHEMA},\"seeds\":{{\"first\":{first},\"count\":{count}}},\n\"branches\":[\n{}\n],\n\"levels\":[\n{}\n]}}\n",
        ways.branches.iter().map(branch).collect::<Vec<_>>().join(",\n"),
        ways.levels.iter().map(level).collect::<Vec<_>>().join(",\n"),
    )
}
