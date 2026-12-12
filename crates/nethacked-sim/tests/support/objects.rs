//! The object traces (`mksobj-all-*`, `mkobj-random-*`, `mkbox-contents`,
//! `startup-*`): each object's draws and its `probe` line, and the engine's
//! object checked against the line field by field.
#![allow(dead_code)]

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation, ItemRecord};
use nethacked_data::{item_archetype_by_name, objclass, ItemKindId, MonsterSpeciesId, ObjIdx};
use nethacked_data::{CharacterConfig, RaceId, RoleId};
use nethacked_sim::oracle::{self, probe_field, Draw, Trace, TraceEvent};
use nethacked_sim::SimulationWorld;
use nethacked_types::{generated::grammar::SIR_TERRY_NOVELS, Buc};

/// C's `objects[]` starts with 18 rows that are no item (`strange object`
/// and the generic ones): a probe's `otyp` minus this is an [`ObjIdx`].
const FIRST_OBJECT: i64 = 18;

/// One object C made: its draws, its line and its contents' lines.
pub struct Made {
    pub draws: Vec<Draw>,
    pub line: String,
    pub contents: Vec<String>,
}

/// A line's number, 0 where the kit printed none.
pub fn num(line: &str, key: &str) -> i64 {
    probe_field(line, key).map_or(0, |v| v.parse().expect("a number in a probe line"))
}

/// The type of a line's object.
pub fn kind(line: &str) -> ItemKindId {
    let idx = ObjIdx((num(line, "otyp") - FIRST_OBJECT) as u16);
    idx.kind().expect("C names the type")
}

/// The trace's hero, level and turn, with C's number for the next object.
pub fn world(t: &Trace) -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    oracle::hero_from_header(&mut w, t);
    w.depth = t.header["dlvl"].parse().expect("dlvl");
    w
}

/// Gives the type at `idx` the look `look`, and its own to the type that had it.
pub fn show_at(w: &mut SimulationWorld, idx: ObjIdx, look: &str) {
    let class = objclass(idx).class;
    let has = |i: &ObjIdx| objclass(*i).class == class && w.oc_descr_at(*i) == Some(look);
    let other = ObjIdx::all().find(has).expect("a look of the class");
    let (mine, theirs) = (w.oc_descr_idx_at(idx), w.oc_descr_idx_at(other));
    w.set_oc_descr_idx_at(idx, theirs);
    w.set_oc_descr_idx_at(other, mine);
}

/// Every object of the trace, in order. The Lua's own draws are no part of
/// any of them.
pub fn objects(t: &Trace) -> Vec<Made> {
    let mut made: Vec<Made> = Vec::new();
    let mut draws = Vec::new();
    for event in &t.events {
        match event {
            TraceEvent::Rng(d) if d.file() != "nhlua.c" => draws.push(d.clone()),
            TraceEvent::Probe(p) if p.starts_with("obj ") || p.starts_with("box ") => {
                made.push(Made {
                    draws: std::mem::take(&mut draws),
                    line: p.clone(),
                    contents: Vec::new(),
                })
            }
            TraceEvent::Probe(p) if p.trim_start().starts_with("in ") => {
                let last = made.last_mut().expect("contents follow their box");
                last.contents.push(p.clone());
            }
            _ => {}
        }
    }
    assert!(!made.is_empty(), "the trace has no object");
    made
}

/// C `corpsenm` as the probe prints it, for the types that have a species.
fn corpsenm(item: &ItemRecord) -> i64 {
    match item.corpse_species.as_ref().or(item.obj.corpsenm.as_ref()) {
        Some(CorpseSpecies::Vanilla(key)) => {
            let id = MonsterSpeciesId::from_c_name(key).expect("a C species");
            id.index() as i64
        }
        _ => -1,
    }
}

/// The engine's object against C's line: every field the kit prints.
pub fn check(w: &SimulationWorld, id: ItemId, line: &str) {
    use ItemKindId as K;
    let item = &w.arena.items[id];
    let kind = kind(line);
    let name = w.ruleset.item_by_id(kind).expect("a vanilla type");
    assert_eq!(item.name, name.name, "{line}");
    assert_eq!(
        item.class,
        item_archetype_by_name(&name.name).unwrap().class
    );
    let globby = kind.c_name().starts_with("GLOB_OF");
    let got: [(&str, i64); 16] = [
        ("o_id", item.obj.o_id.into()),
        ("owt", w.weight(id).into()),
        ("quan", item.quantity.into()),
        ("spe", item.enchantment.into()),
        ("blessed", (item.buc == Buc::Blessed).into()),
        ("cursed", (item.buc == Buc::Cursed).into()),
        ("oerodeproof", item.proofed.into()),
        ("oeroded", item.erosion.into()),
        ("oeroded2", item.obj.oeroded2.into()),
        ("opoisoned", item.poisoned.into()),
        ("greased", item.obj.greased.into()),
        ("known", item.obj.known.into()),
        ("dknown", item.obj.dknown.into()),
        ("olocked", item.locked.into()),
        ("age", item.obj.age),
        ("globby", globby.into()),
    ];
    // C's message line cuts the middle out of a long one ("recharge...s=0")
    let cut = |key: &str| line.contains("...") && probe_field(line, key).is_none();
    for (key, value) in got.into_iter().filter(|&(key, _)| !cut(key)) {
        assert_eq!(value, num(line, key), "{key} of {line}");
    }
    match kind {
        _ if cut("corpsenm") => {}
        K::SPE_NOVEL => {
            let title = SIR_TERRY_NOVELS[num(line, "corpsenm") as usize];
            assert_eq!(item.obj.oname.as_deref(), Some(title), "{line}");
        }
        // what shares corpsenm with a species in C (fromsink, leashmon, ...)
        _ if item.corpse_species.is_none() && item.obj.corpsenm.is_none() => {
            assert!(num(line, "corpsenm") <= 0, "{line}");
        }
        _ => assert_eq!(corpsenm(item), num(line, "corpsenm"), "{line}"),
    }
}

/// The objects in `id` by number, as [`numbered`] sorts C's lines: the
/// record keeps no order inside a container, which C's `cobj` chain has.
pub fn contents(w: &SimulationWorld, id: ItemId) -> Vec<ItemId> {
    let inside = |(_, i): &(ItemId, &ItemRecord)| i.location == ItemLocation::InContainer(id);
    let mut found: Vec<(u32, ItemId)> = (w.arena.items.iter().filter(inside))
        .map(|(child, i)| (i.obj.o_id, child))
        .collect();
    found.sort_unstable_by_key(|&(o_id, _)| o_id);
    found.into_iter().map(|(_, child)| child).collect()
}

/// C's lines of a container's contents, by number.
pub fn numbered(lines: &[String]) -> Vec<String> {
    let mut lines = lines.to_vec();
    lines.sort_unstable_by_key(|line| num(line, "o_id"));
    lines
}

/// The object's line, and the line of each object in it.
pub fn check_with_contents(w: &SimulationWorld, id: ItemId, object: &Made) {
    check(w, id, &object.line);
    let (inside, lines) = (contents(w, id), numbered(&object.contents));
    assert_eq!(inside.len(), lines.len(), "{}", object.line);
    for (child, line) in inside.into_iter().zip(&lines) {
        check(w, child, line);
    }
}
