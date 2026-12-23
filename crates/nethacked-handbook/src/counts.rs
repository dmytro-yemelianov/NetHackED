//! `counts.json`: what turns up on the ordinary levels of the Dungeons of
//! Doom, as `mklev` makes them, over a run of games.

use std::collections::{BTreeMap, BTreeSet};

use nethacked_arena::{DLevel, ItemLocation};
use nethacked_sim::SimulationWorld;
use nethacked_types::{BranchId, Coord};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde_json::{json, Value};

use crate::census::{census, Names, KINDS};
use crate::ways::{game, roles};
use crate::SCHEMA;

/// The deepest level looked at; a dungeon is shallower, so the rows end
/// where the games do.
const DEPTHS: usize = 32;

/// C's `MAXULEV` (global.h), the highest level of a hero.
const MAXULEV: usize = 30;

/// Fewer levels than this with a thing, and it has no rate.
const RARE: u32 = 10;

/// The normal deviate of a margin of 95 in 100.
const Z: f64 = 1.96;

/// The kinds counted, of [`KINDS`]: monsters, items and artifacts.
const COUNTED: usize = 3;

#[derive(Default)]
struct Depth {
    levels: u32,
    /// The levels that had each thing.
    seen: [BTreeMap<String, u32>; COUNTED],
}

/// The hero's level on the levels of `depth`: the depth itself, so that
/// `rndmonst`'s strongest monster, the mean of the two, is of the depth.
// C: makemon.c rndmonst_adj, monmax_difficulty
fn hero_level(depth: usize) -> usize {
    depth.min(MAXULEV)
}

/// Whether `world`'s dungeon has a level of rooms or a plain maze at `depth`
/// of the Dungeons of Doom: none that `dungeon.lua` names.
fn ordinary(world: &SimulationWorld, depth: usize) -> bool {
    let at = DLevel {
        dnum: 0,
        dlevel: depth as i16,
    };
    let deep = world.dungeon.dungeons[0].num_dunlevs as usize;
    depth <= deep && world.dungeon.sp_levchn.iter().all(|l| l.dlevel != at)
}

/// The level of `depth` in the game of `seed`, whose world is `base`.
fn level(base: &SimulationWorld, seed: u64, depth: usize) -> SimulationWorld {
    let mut world = base.clone();
    // each level has draws of its own, or those of one game would go together
    world.rng = ChaCha8Rng::seed_from_u64(seed.wrapping_mul(DEPTHS as u64) + depth as u64);
    let hero = world.player_id;
    world.arena.actors[hero].coord = Coord::new_unchecked(0, 0);
    world.arena.actors[hero].level = hero_level(depth) as u32;
    world.current_branch = BranchId::ALL[0];
    world.depth = depth;
    world.mklev(&mut Vec::new());
    world
}

impl Depth {
    fn add(&mut self, world: &SimulationWorld, names: &Names) {
        // what is buried in the rock is not found without digging for it
        let found = census(world, names, |at| {
            matches!(
                at,
                ItemLocation::Floor(_) | ItemLocation::InContainer(_) | ItemLocation::CarriedBy(_)
            )
        });
        for (seen, count) in self.seen.iter_mut().zip(&found) {
            for id in count.keys() {
                *seen.entry(id.clone()).or_default() += 1;
            }
        }
        self.levels += 1;
    }
}

fn places(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

/// The ids of each kind that any depth had; a row names a thing by its place
/// here, which keeps the file small.
struct Ids([Vec<String>; COUNTED]);

impl Ids {
    fn of(depths: &[Depth]) -> Self {
        Ids(std::array::from_fn(|kind| {
            let all = depths.iter().flat_map(|d| d.seen[kind].keys().cloned());
            all.collect::<BTreeSet<_>>().into_iter().collect()
        }))
    }

    fn at(&self, kind: usize, id: &str) -> usize {
        let found = self.0[kind].binary_search_by(|x| x.as_str().cmp(id));
        found.expect("every id is listed")
    }

    fn value(&self) -> Value {
        let mut value = json!({});
        for (name, ids) in KINDS.iter().zip(&self.0) {
            value[*name] = json!(ids);
        }
        value
    }
}

/// `[id, rate, margin]`: the share of the levels that had the thing, and the
/// half width of Wilson's score interval.
fn rated(id: usize, with: u32, levels: u32) -> Value {
    let (p, n) = (f64::from(with) / f64::from(levels), f64::from(levels));
    let spread = (p * (1.0 - p) / n + Z * Z / (4.0 * n * n)).sqrt();
    let margin = Z * spread / (1.0 + Z * Z / n);
    json!([id, places(p), places(margin)])
}

fn depth_line(depth: usize, found: &Depth, ids: &Ids) -> String {
    let mut line = json!({
        "depth": depth,
        "hero_level": hero_level(depth),
        "levels": found.levels,
    });
    for (kind, (name, seen)) in KINDS.iter().zip(&found.seen).enumerate() {
        let (rare, rates): (Vec<_>, Vec<_>) = seen.iter().partition(|s| *s.1 < RARE);
        let rates = rates
            .into_iter()
            .map(|(id, with)| rated(ids.at(kind, id), *with, found.levels));
        let rare = rare.into_iter().map(|(id, _)| ids.at(kind, id));
        line[*name] = json!({
            "rates": rates.collect::<Vec<_>>(),
            "rare": rare.collect::<Vec<_>>(),
        });
    }
    line.to_string()
}

/// The levels of each depth, from the games `first` on, until every depth that
/// a game has had has `levels` of them; and the last seed used.
fn count(first: u64, levels: u32) -> (Vec<Depth>, u64) {
    let names = Names::new();
    let mut depths: Vec<Depth> = (0..DEPTHS).map(|_| Depth::default()).collect();
    let mut seed = first;
    loop {
        let base = game(seed);
        for (depth, found) in depths.iter_mut().enumerate().skip(1) {
            if found.levels < levels && ordinary(&base, depth) {
                found.add(&level(&base, seed, depth), &names);
            }
        }
        let full = |d: &Depth| d.levels == 0 || d.levels == levels;
        // a depth that no game has had in `levels` games is not waited for
        if seed - first + 1 >= u64::from(levels) && depths.iter().all(full) {
            return (depths, seed);
        }
        seed += 1;
    }
}

/// `counts.json` of `levels` levels at each depth, from the games `first` on.
pub fn counts_file(first: u64, levels: u32) -> String {
    let world = SimulationWorld::new_with_seed(first);
    let role = roles().into_iter().find(|r| r.name == world.role_name);
    let role = role.expect("the new game's role").id;
    let branch = world.dungeon.dungeons[0].dname.clone();
    let (depths, last) = count(first, levels);
    let ids = Ids::of(&depths);
    let lines: Vec<String> = depths
        .iter()
        .enumerate()
        .filter(|(_, d)| d.levels > 0)
        .map(|(depth, found)| depth_line(depth, found, &ids))
        .collect();
    let head = json!({
        "schema": SCHEMA,
        "role": role,
        "branch": branch,
        "seeds": { "first": first, "last": last },
        "levels": levels,
        "rare_below": RARE,
    });
    let head = head.to_string();
    let head = head.strip_suffix('}').expect("an object");
    format!(
        "{head},\n\"ids\":{},\n\"depths\":[\n{}\n]}}\n",
        ids.value(),
        lines.join(",\n")
    )
}
