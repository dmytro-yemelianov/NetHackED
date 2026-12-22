//! A world written back as a block of state lines: the level, the squares
//! with something on them, the monsters in `fmon` order, the hero and the
//! births and deaths. The fields the engine cannot hold are left out.

use nethacked_types::{Coord, COLNO, ROWNO};
use serde_json::{json, Value};

use super::hero::hero_fields;
use super::level::{level_lines, sq_fields};
use super::monsters::mon_fields;
use super::state::Fields;
use crate::world::SimulationWorld;

/// `tag`, the words, then each field as `key=value` (strings in JSON).
pub(super) fn line_text(tag: &str, words: &[String], fields: &Fields) -> String {
    let mut out = tag.to_string();
    for w in words {
        out += &format!(" {w}");
    }
    for (k, v) in fields {
        out += &format!(" {k}={v}");
    }
    out
}

fn is_empty(v: &Value) -> bool {
    v.as_array().is_some_and(Vec::is_empty) || v.as_object().is_some_and(|o| o.is_empty())
}

fn sq_lines(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let mut f = sq_fields(w, Coord::new_unchecked(x, y));
            f.retain(|k, v| matches!(k.as_str(), "trap" | "engr" | "pile") && !is_empty(v));
            if !f.is_empty() {
                let at = [x.to_string(), y.to_string()];
                let mut all = sq_fields(w, Coord::new_unchecked(x, y));
                all.retain(|k, v| matches!(k.as_str(), "typ" | "flags" | "lit") || !is_empty(v));
                out.push(line_text("sq", &at, &all));
            }
        }
    }
    out
}

/// The block of state lines of the world: `level begin`, the rows, the `sq`
/// lines, a `mon` line for each monster in C's order, `hero` and `vitals`.
pub fn block_of(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    let mut begin = Fields::new();
    begin.insert("depth".into(), w.depth.into());
    begin.insert("cols".into(), COLNO.into());
    begin.insert("rows".into(), ROWNO.into());
    begin.insert("nroom".into(), w.level.rooms.len().into());
    let nt = w.level.no_teleport as i64;
    let short = w.level.shortsighted as i64;
    let lf = &w.level.flags;
    let flags = json!({ "noteleport": nt, "shortsighted": short,
        "has_temple": i64::from(lf.has_temple), "has_shop": i64::from(lf.has_shop),
        "has_vault": i64::from(lf.has_vault), "has_zoo": i64::from(lf.has_zoo),
        "has_court": i64::from(lf.has_court), "has_morgue": i64::from(lf.has_morgue),
        "has_beehive": i64::from(lf.has_beehive), "has_barracks": i64::from(lf.has_barracks),
        "has_swamp": i64::from(lf.has_swamp), "has_town": i64::from(lf.has_town) });
    begin.insert("flags".into(), flags);
    out.push(line_text("level", &["begin".into()], &begin));
    out.push(super::looks::looks_line(w));
    out.extend(level_lines(w));
    out.extend(super::rooms::room_lines(w));
    out.push(super::shop_state::doors_line(w));
    out.extend(sq_lines(w));
    for id in w.fmon() {
        let id_word = w.arena.actors[id].mon.m_id.to_string();
        out.push(line_text("mon", &[id_word], &mon_fields(w, id)));
    }
    out.push(line_text("hero", &[], &hero_fields(w)));
    for (m, born) in &w.births {
        let died = w.ending.died.get(m).copied().unwrap_or(0);
        let f: Fields = [("born", *born as i64), ("died", died as i64)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.into()))
            .collect();
        out.push(line_text("vitals", &[m.0.to_string()], &f));
    }
    out
}
