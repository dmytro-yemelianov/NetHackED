//! The level's lists compared with the lines themselves: rooms and subrooms, stairs, doors,
//! arrival areas, exclusion zones, flags and the buried objects.

use std::collections::BTreeSet;

use nethacked_arena::ItemLocation;
use nethacked_dungeon::room::{DestArea, Room};
use serde_json::Value;

use super::super::objects::{chain_fields, compare_chain};
use super::super::shop_state::{dest_of, doors_of};
use super::super::terrain::level_flags_json;
use super::super::StateLine;
use super::compare::drop_unheld;
use super::trace::Mark;
use super::world::lines;
use crate::world::SimulationWorld;

pub(super) struct Found {
    pub diffs: Vec<String>,
    pub skipped: BTreeSet<String>,
}

impl Found {
    pub fn check<T: PartialEq + std::fmt::Debug>(&mut self, what: &str, got: T, want: T) {
        if got != want {
            self.diffs.push(format!("{what}: Rust {got:?}, C {want:?}"));
        }
    }

    /// Two lists in order: a difference is told by its first place, not by both lists.
    pub fn list<T: PartialEq + std::fmt::Debug>(&mut self, what: &str, got: &[T], want: &[T]) {
        if got == want {
            return;
        }
        let at = got.iter().zip(want).take_while(|(a, b)| a == b).count();
        let (g, w) = (got.get(at), want.get(at));
        let (n, m) = (got.len(), want.len());
        self.diffs.push(format!(
            "{what}: at {at} Rust {g:?}, C {w:?} ({n} and {m} long)"
        ));
    }
}

const ROOM_KEYS: [&str; 12] = [
    "rtype",
    "orig_rtype",
    "rlit",
    "irregular",
    "doorct",
    "fdoor",
    "nsubrooms",
    "needfill",
    "needjoining",
    "roomnoidx",
    "lx",
    "resident",
];

/// The number of a room's field; C's `lx` stands for the four bounds.
fn room_value(w: &SimulationWorld, r: &Room, key: &str) -> Vec<i64> {
    let one = |v: i64| vec![v];
    match key {
        "rtype" => one(r.rtype.into()),
        "orig_rtype" => one(r.orig_rtype.into()),
        "rlit" => one(i64::from(!r.is_dark)),
        "irregular" => one(r.irregular.into()),
        "doorct" => one(r.doorct.into()),
        "fdoor" => one(r.fdoor.into()),
        "nsubrooms" => one(r.nsubrooms.into()),
        "needfill" => one(r.needfill.into()),
        "needjoining" => one(r.needjoining.into()),
        "roomnoidx" => one(r.roomnoidx.into()),
        // C's room is the floor, the engine's has its walls too
        "lx" => {
            let q = r.rect;
            [q.x1 + 1, q.x2 - 1, q.y1 + 1, q.y2 - 1]
                .map(|n| n as i64)
                .to_vec()
        }
        _ => one(r
            .resident
            .and_then(|id| w.arena.actors.get(id))
            .map_or(0, |a| a.mon.m_id.into())),
    }
}

/// One room against the fields of its `level room` (and `roomx`) or `level subroom` lines.
fn room(f: &mut Found, w: &SimulationWorld, what: &str, r: &Room, want: &[&StateLine]) {
    for key in ROOM_KEYS {
        let Some(line) = want.iter().find(|l| l.fields.contains_key(key)) else {
            continue;
        };
        let c = match key {
            "lx" => ["lx", "hx", "ly", "hy"].map(|k| line.int(k)).to_vec(),
            _ => vec![line.int(key)],
        };
        f.check(&format!("{what} {key}"), room_value(w, r, key), c);
    }
}

/// `svr.rooms`, then `gs.subrooms` with the room that holds each.
pub(super) fn rooms(f: &mut Found, w: &SimulationWorld, mark: &Mark) {
    let (base, extra) = (lines(mark, "level", "room"), lines(mark, "level", "roomx"));
    f.check("rooms", w.level.rooms.len(), base.len());
    for (i, (r, line)) in w.level.rooms.iter().zip(&base).enumerate() {
        let x = extra.iter().find(|x| x.word_int(1) == Ok(i as i64));
        let want: Vec<&StateLine> = [Some(line), x].into_iter().flatten().collect();
        room(f, w, &format!("room {i}"), r, &want);
    }
    let subs = lines(mark, "level", "subroom");
    f.check("subrooms", w.level.subrooms.len(), subs.len());
    for (i, (r, line)) in w.level.subrooms.iter().zip(&subs).enumerate() {
        room(f, w, &format!("subroom {i}"), r, &[line]);
        let parent = line.fields.get("parent").and_then(Value::as_str);
        let holds = |list: &[Room], tag: &str| {
            let at = list
                .iter()
                .position(|p| p.sbrooms[..p.nsubrooms.max(0) as usize].contains(&(i as i8)));
            at.map(|n| format!("{tag}{n}"))
        };
        let got = holds(&w.level.rooms, "r").or_else(|| holds(&w.level.subrooms, "s"));
        f.check(&format!("subroom {i} parent"), got.as_deref(), parent);
    }
}

fn stairs(f: &mut Found, w: &SimulationWorld, mark: &Mark) {
    let want: Vec<String> = lines(mark, "level", "stair")
        .iter()
        .map(|l| {
            let to = l.words.get(1).cloned().unwrap_or_default();
            let tolev = l.fields.get("to").map_or_else(String::new, |v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            });
            let (up, ladder) = (l.int("up"), l.int("ladder"));
            let seen = l.int("traversed");
            format!("{to} up={up} ladder={ladder} to={tolev} traversed={seen}")
        })
        .collect();
    let got: Vec<String> = (w.level.stairs.iter())
        .map(|s| {
            format!(
                "{},{} up={} ladder={} to={},{} traversed={}",
                s.sx,
                s.sy,
                i32::from(s.up),
                i32::from(s.isladder),
                s.tolev.0,
                s.tolev.1,
                i32::from(s.u_traversed)
            )
        })
        .collect();
    // the order of `gs.stairs`: C's lookups take the first that matches (stairs.c)
    f.list("stairs", &got, &want);
}

fn areas(f: &mut Found, w: &SimulationWorld, mark: &Mark) {
    let dest = lines(mark, "level", "dest");
    let want =
        |k: &str| -> Option<DestArea> { dest_of(dest.first().and_then(|l| l.fields.get(k))) };
    f.check("updest", w.level.updest, want("updest"));
    f.check("dndest", w.level.dndest, want("dndest"));
    let zones: Vec<Vec<i64>> = (w.level.exclusion_zones.iter())
        .map(|z| {
            [
                z.zonetype as i64,
                z.lx.into(),
                z.ly.into(),
                z.hx.into(),
                z.hy.into(),
            ]
            .to_vec()
        })
        .collect();
    let line = lines(mark, "level", "exclusion");
    let list = line.first().and_then(|l| l.fields.get("list"));
    let row = |v: &Value| -> Vec<i64> {
        let cells = v.as_array().into_iter().flatten();
        cells.filter_map(Value::as_i64).collect()
    };
    let c: Vec<Vec<i64>> = list
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(row)
        .collect();
    f.check("exclusion zones", zones, c);
}

/// What the engine holds of the flag `key` of `level begin flags=` or `level flags2`.
fn engine_flag(w: &SimulationWorld, key: &str) -> Option<i64> {
    let l = &w.level.flags;
    let held = level_flags_json(w).get(key).and_then(Value::as_i64);
    held.or_else(|| {
        let b = match key {
            "nommap" => l.nommap,
            "is_maze_lev" => l.is_maze_lev,
            "corrmaze" => l.corrmaze,
            "rndmongen" => l.rndmongen,
            "deathdrops" => l.deathdrops,
            "noautosearch" => l.noautosearch,
            "fumaroles" => l.fumaroles,
            "stormy" => l.stormy,
            "premapped" => l.premapped,
            "wizard_bones" => l.wizard_bones,
            "hero_memory" => l.hero_memory,
            _ => return None,
        };
        Some(b.into())
    })
}

fn flags(f: &mut Found, w: &SimulationWorld, mark: &Mark) {
    let begin = lines(mark, "level", "begin");
    let flags2 = lines(mark, "level", "flags2");
    let first = begin.first().and_then(|l| l.fields.get("flags"));
    let first = first
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let second = flags2.first().map(|l| l.fields.clone()).unwrap_or_default();
    for (key, v) in first.iter().chain(second.iter()) {
        match engine_flag(w, key) {
            Some(got) => f.check(&format!("flags.{key}"), got, v.as_i64().unwrap_or(0)),
            None => {
                f.skipped.insert(format!("level.flags.{key}"));
            }
        }
    }
}

/// `buriedobjlist`, by `o_id`: the block does not say where each lies.
fn buried(f: &mut Found, w: &SimulationWorld, mark: &Mark) {
    let places: BTreeSet<(usize, usize)> = (w.arena.items.iter())
        .filter_map(|(_, i)| match i.location {
            ItemLocation::Buried(c) => Some((c.x, c.y)),
            _ => None,
        })
        .collect();
    let by_id = |list: &mut Vec<Value>| list.sort_by_key(|o| o["o_id"].as_i64().unwrap_or(0));
    let mut got: Vec<Value> = (places.iter())
        .flat_map(|&(x, y)| {
            let c = nethacked_types::Coord::new_unchecked(x, y);
            chain_fields(w, &ItemLocation::Buried(c))
        })
        .collect();
    let line = lines(mark, "level", "buried");
    let list = line.first().and_then(|l| l.fields.get("list"));
    let mut want = list.and_then(Value::as_array).cloned().unwrap_or_default();
    want.iter_mut().for_each(|v| drop_unheld(v, &mut f.skipped));
    by_id(&mut got);
    by_id(&mut want);
    f.diffs.extend(compare_chain(&got, &want, "buried"));
}

/// Every list of the block that is not a square or a monster.
pub(super) fn all(f: &mut Found, w: &SimulationWorld, mark: &Mark) {
    rooms(f, w, mark);
    stairs(f, w, mark);
    let doors = lines(mark, "level", "doors");
    let want = doors
        .first()
        .map(|l| doors_of(&l.words))
        .unwrap_or_default();
    f.check("doors", w.level.doors.clone(), want);
    areas(f, w, mark);
    flags(f, w, mark);
    buried(f, w, mark);
}
