//! Objects of the state lines (`pile`, `minvent`, `pack`, `contents`): JSON
//! objects of C's `struct obj`, made into arena items and written back.

use std::collections::BTreeSet;

use nethacked_arena::{ItemId, ItemLocation, ItemRecord, ObjState};
use nethacked_data::{ItemKindId as K, ObjIdx, WornMask};
use nethacked_types::{Buc, ItemClass};
use serde_json::{Map, Value};

use super::state::Fields;
use super::{Trace, TraceEvent};
use crate::mkobj::kinds::is_pudding;
use crate::world::SimulationWorld;

/// Whether the trace comes from the kit of O7, which writes `timers` for every
/// object that has one (oraclestate.h `orc_obj`, under `o->timed`): its hero
/// line has `uhppeak`. There a missing `timers` means C has none. Older traces
/// (the 196 recorded before O7) keep the lax rule: a missing key is not compared.
pub fn timers_recorded(t: &Trace) -> bool {
    t.events.iter().any(|e| {
        matches!(e, TraceEvent::State { tag, text } if tag == "hero" && text.contains("uhppeak="))
    })
}

/// Makes the rule of `timers` part of the wanted lines of a trace of O7's kind
/// (GR9-19, F151): there a missing key means C has no timer, so each object of
/// a pack, a pile or a `minvent` that lacks the key gets the empty list, which
/// [`compare_object`] compares with the engine's timers. The rule belongs to the
/// loaded trace and to nothing else.
pub(super) fn mark_timers(fields: &mut Fields) {
    for key in ["pack", "minvent", "pile"] {
        mark_list(fields.get_mut(key));
    }
}

fn mark_list(list: Option<&mut Value>) {
    let Some(Value::Array(list)) = list else {
        return;
    };
    for o in list.iter_mut().filter_map(Value::as_object_mut) {
        o.entry("timers")
            .or_insert_with(|| Value::Array(Vec::new()));
        mark_list(o.get_mut("contents"));
    }
}

/// The fields of an object the engine cannot hold: they are neither applied
/// nor compared, and the report names them.
pub const SKIPPED_OBJ_FIELDS: [&str; 3] = [
    // C `globby` (a glob of pudding): no place; mon.c meatobj (G3), M7
    "globby",
    // C `usecount`: a spellbook's is loaded, not compared; no place for the rest, apply.c (M7)
    "usecount",
    // C `timed`: `object_timers` holds the timers, but the trace has no expiry to
    // start one with; mon.c meatcorpse (G3), revive timers (start_corpse_timeout's Riders, M7)
    "timed",
];

/// C's artifact number (`oartifact`, from 1) to the engine's `artifact_id`:
/// the artifacts of `artilist` are in the order of the engine's table.
fn artifact_id(n: i64) -> Option<String> {
    let all = nethacked_data::artifacts::vanilla_artifacts();
    usize::try_from(n - 1)
        .ok()
        .and_then(|i| all.get(i))
        .map(|a| a.id.clone())
}

fn artifact_number(id: Option<&str>) -> i64 {
    let all = nethacked_data::artifacts::vanilla_artifacts();
    id.and_then(|id| all.iter().position(|a| a.id == id))
        .map_or(0, |i| i as i64 + 1)
}

/// The flags of `struct obj` that are 0 or 1 and the field of the engine
/// that holds each: (name, get, set).
type Flag = (
    &'static str,
    fn(&ItemRecord) -> bool,
    fn(&mut ItemRecord, bool),
);

const FLAGS: [Flag; 19] = [
    // C: obj.h unpaid, no_charge (X1 holds them in `ObjState`)
    ("unpaid", |i| i.obj.unpaid, |i, v| i.obj.unpaid = v),
    ("no_charge", |i| i.obj.no_charge, |i, v| i.obj.no_charge = v),
    ("oerodeproof", |i| i.proofed, |i, v| i.proofed = v),
    ("greased", |i| i.obj.greased, |i, v| i.obj.greased = v),
    ("lamplit", |i| i.obj.lamplit, |i, v| i.obj.lamplit = v),
    ("known", |i| i.obj.known, |i, v| i.obj.known = v),
    ("dknown", |i| i.obj.dknown, |i, v| i.obj.dknown = v),
    ("bknown", |i| i.obj.bknown, |i, v| i.obj.bknown = v),
    ("rknown", |i| i.obj.rknown, |i, v| i.obj.rknown = v),
    ("cknown", |i| i.obj.cknown, |i, v| i.obj.cknown = v),
    ("lknown", |i| i.obj.lknown, |i, v| i.obj.lknown = v),
    ("tknown", |i| i.trap_known, |i, v| i.trap_known = v),
    ("olocked", |i| i.locked, |i, v| i.locked = v),
    ("obroken", |i| i.obj.obroken, |i, v| i.obj.obroken = v),
    // obj.h:139: `opoisoned` is the same bit
    (
        "otrapped",
        |i| i.trapped || i.poisoned,
        |i, v| i.trapped = v && i.class != ItemClass::Weapon,
    ),
    ("nomerge", |i| i.obj.nomerge, |i, v| i.obj.nomerge = v),
    (
        "opoisoned",
        |i| i.trapped || i.poisoned,
        |i, v| i.poisoned = v && i.class == ItemClass::Weapon,
    ),
    (
        "cursed",
        |i| i.buc == Buc::Cursed,
        |i, v| {
            if v {
                i.buc = Buc::Cursed
            }
        },
    ),
    (
        "blessed",
        |i| i.buc == Buc::Blessed,
        |i, v| {
            if v {
                i.buc = Buc::Blessed
            }
        },
    ),
];

/// The numbers of `struct obj`: (name, get, set).
type Num = (
    &'static str,
    fn(&ItemRecord) -> i64,
    fn(&mut ItemRecord, i64),
);

const NUMS: [Num; 8] = [
    ("quan", |i| i.quantity as i64, |i, v| i.quantity = v as u32),
    // obj.h:119: `odiluted` of a potion is the same bits
    (
        "oeroded",
        |i| i.erosion as i64 | i64::from(i.obj.odiluted),
        |i, v| match i.class {
            ItemClass::Potion => i.obj.odiluted = v != 0,
            _ => i.erosion = v as u8,
        },
    ),
    // obj.h: `norevive` of a corpse is the same bits
    (
        "oeroded2",
        |i| i.obj.oeroded2 as i64 | i64::from(i.corpse_no_revive),
        |i, v| i.obj.oeroded2 = v as u8,
    ),
    (
        "recharged",
        |i| i.recharged as i64,
        |i, v| i.recharged = v as u8,
    ),
    (
        "oeaten",
        |i| i.obj.oeaten as i64,
        |i, v| i.obj.oeaten = v as u32,
    ),
    ("age", |i| i.obj.age, |i, v| i.obj.age = v),
    (
        "owornmask",
        |i| i.obj.owornmask as i64,
        |i, v| i.obj.owornmask = v as u32,
    ),
    ("o_id", |i| i.obj.o_id as i64, |i, v| i.obj.o_id = v as u32),
];

/// The kind of C's `otyp`.
pub(super) fn kind_of(otyp: i64) -> K {
    let idx = u16::try_from(otyp).ok().and_then(ObjIdx::from_c_otyp);
    let kind = idx.and_then(ObjIdx::kind);
    kind.unwrap_or_else(|| panic!("otyp {otyp} is not an item kind of the engine"))
}

/// Whether `corpsenm` of this type is a species (C `obj->corpsenm` of a
/// corpse, egg, tin, statue, figurine or glob); other types are left out.
fn has_species(kind: K) -> bool {
    is_pudding(Some(kind)) || matches!(kind, K::CORPSE | K::EGG | K::TIN | K::STATUE | K::FIGURINE)
}

/// Whether `corpsenm` of this type is C's `leashmon`: the monster's number.
fn has_leashmon(kind: K) -> bool {
    matches!(kind, K::LEASH | K::SADDLE)
}

fn num(o: &Map<String, Value>, key: &str) -> i64 {
    o.get(key).and_then(Value::as_i64).unwrap_or(0)
}

/// Makes the objects of a list at `place`, the first of the list the newest
/// (the head of the chain). `skipped` gets the fields left out.
pub(super) fn spawn_chain(
    w: &mut SimulationWorld,
    list: &[Value],
    place: &ItemLocation,
    skipped: &mut BTreeSet<String>,
) -> Vec<ItemId> {
    let mut ids: Vec<ItemId> = (list.iter().rev())
        .map(|o| spawn_object(w, o, place.clone(), skipped))
        .collect();
    ids.reverse();
    ids
}

fn spawn_object(
    w: &mut SimulationWorld,
    v: &Value,
    place: ItemLocation,
    skipped: &mut BTreeSet<String>,
) -> ItemId {
    let o = v
        .as_object()
        .expect("an object of a state line is a JSON object");
    let kind = kind_of(num(o, "otyp"));
    for key in o.keys() {
        let known = |k: &str| k == *key;
        let ok = [
            "otyp", "spe", "corpsenm", "owt", "invlet", "oname", "contents",
        ]
        .iter()
        .any(|k| known(k))
            || NUMS.iter().any(|n| known(n.0))
            || FLAGS.iter().any(|f| known(f.0))
            || key == "oartifact"
            || key == "timers"
            // `#define leashmon corpsenm` (obj.h): the kit writes it twice
            || key == "leashmon"
            || SKIPPED_OBJ_FIELDS.contains(&key.as_str());
        assert!(ok, "unknown object field {key}");
        if SKIPPED_OBJ_FIELDS.contains(&key.as_str()) {
            skipped.insert(format!("obj.{key}"));
        }
    }
    let mut rec = w.plain_record(kind);
    rec.location = place;
    rec.obj = ObjState::default();
    for (_, _, set) in FLAGS {
        set(&mut rec, false);
    }
    rec.obj.known = false;
    (rec.obj.dknown, rec.obj.bknown, rec.obj.rknown) = (false, false, false);
    (rec.obj.cknown, rec.obj.lknown, rec.trap_known) = (false, false, false);
    for (name, _, set) in FLAGS {
        set(&mut rec, num(o, name) != 0);
    }
    for (name, _, set) in NUMS {
        set(&mut rec, num(o, name));
    }
    rec.buc = match (num(o, "cursed") != 0, num(o, "blessed") != 0) {
        (true, _) => Buc::Cursed,
        (_, true) => Buc::Blessed,
        _ => Buc::Uncursed,
    };
    rec.enchantment = i8::try_from(num(o, "spe")).expect("spe fits the engine's i8");
    rec.obj.invlet = char::from_u32(num(o, "invlet") as u32).unwrap_or('\0');
    rec.obj.oname = o.get("oname").and_then(Value::as_str).map(str::to_string);
    rec.artifact_id = artifact_id(num(o, "oartifact"));
    let id = w.arena.spawn_item(rec);
    if let Some(list) = o.get("timers") {
        super::attack_fields::start_timers(w, id, list, skipped);
    }
    finish_object(w, id, o, kind, skipped);
    id
}

/// The species, the contents and the weight, which need the item in the arena.
fn finish_object(
    w: &mut SimulationWorld,
    id: ItemId,
    o: &Map<String, Value>,
    kind: K,
    skipped: &mut BTreeSet<String>,
) {
    let species = num(o, "corpsenm");
    if has_species(kind) && species >= 0 {
        let mndx = w
            .ruleset
            .monsters
            .iter()
            .position(|d| d.id.is_some_and(|i| i.0 as i64 == species));
        w.put_corpsenm(id, Some(mndx.expect("corpsenm is a species")));
    } else if has_leashmon(kind) && species >= 0 {
        w.arena.items[id].obj.leashmon = species as u32;
    } else if species != -1 {
        // C leaves 0 or -1 in `corpsenm` of other types; only figurines, statues, tins,
        // eggs and corpses have a species, and the engine holds exactly those
        skipped.insert("obj.corpsenm (of a type that has no species)".into());
    }
    let item = &mut w.arena.items[id];
    if kind == K::CORPSE {
        item.corpse_no_revive = std::mem::take(&mut item.obj.oeroded2) != 0;
    }
    if item.class == ItemClass::Spellbook {
        item.obj.spestudied = num(o, "usecount") as u32;
    }
    let contents = o.get("contents").and_then(Value::as_array);
    if let Some(list) = contents {
        spawn_chain(w, list, &ItemLocation::InContainer(id), skipped);
    }
    w.set_own_weight(id);
    bind(w, id);
    let moves = w.scheduler.turn as i64;
    sync_corpse_age(&mut w.arena.items[id], moves);
}

/// C keeps the turn a corpse was made (`age`) and asks `moves - age`
/// (mkobj.c peek_at_iced_corpse_age); the engine keeps the turns it lay
/// (`corpse_age`), which each turn advances. The loader sets it from C's
/// `age` and `moves` whenever either comes.
// not modelled: a corpse in an ice box, whose C `age` is the turns it lay
// before it went in (no trace has one)
fn sync_corpse_age(item: &mut ItemRecord, moves: i64) {
    let boxed = matches!(item.location, ItemLocation::InContainer(_));
    if item.is_corpse() && !boxed {
        item.corpse_age = (moves - item.obj.age).max(0) as u32;
    }
}

/// [`sync_corpse_age`] of every corpse, when `moves` comes.
pub(super) fn sync_corpse_ages(w: &mut SimulationWorld) {
    let moves = w.scheduler.turn as i64;
    for (_, item) in w.arena.items.iter_mut() {
        sync_corpse_age(item, moves);
    }
}

/// The ball and the chain fill their slots of `worn[]` wherever they lie, and
/// keep no slot bit, as the pack in `rebuild_worn`.
fn bind(w: &mut SimulationWorld, id: ItemId) {
    let mask = &mut w.arena.items[id].obj.owornmask;
    if *mask & WornMask::W_BALL.0 != 0 {
        w.worn.uball = Some(id);
    }
    if *mask & WornMask::W_CHAIN.0 != 0 {
        w.worn.uchain = Some(id);
    }
    *mask &= !(WornMask::W_BALL.0 | WornMask::W_CHAIN.0);
}

/// C's `struct obj` of an item as a state line writes it: `o_id otyp quan
/// spe corpsenm owt` always, the other fields when not 0.
/// C's `corpsenm`, which is `leashmon` for a leash or a saddled leash.
fn corpsenm_field(w: &SimulationWorld, id: ItemId, kind: Option<K>) -> i64 {
    let species = match kind {
        Some(k) if has_species(k) => w.corpsenm(id).and_then(|m| w.ruleset.monsters[m].id),
        _ => None,
    };
    match (kind, w.arena.items[id].obj.leashmon) {
        (Some(K::LEASH), n) => i64::from(n),
        (Some(K::SADDLE), n) if n != 0 => i64::from(n),
        _ => species.map_or(-1, |s| s.0 as i64),
    }
}

pub(super) fn object_fields(w: &SimulationWorld, id: ItemId) -> Value {
    let item = &w.arena.items[id];
    let kind = w.otyp(id);
    let otyp = kind.map_or(-1, |k| k.obj_index().c_otyp() as i64);
    let mut o = Map::new();
    o.insert("o_id".into(), item.obj.o_id.into());
    o.insert("otyp".into(), otyp.into());
    o.insert("quan".into(), item.quantity.into());
    o.insert("spe".into(), item.enchantment.into());
    o.insert("corpsenm".into(), corpsenm_field(w, id, kind).into());
    o.insert("owt".into(), w.weight(id).into());
    let rest = NUMS.iter().filter(|n| !matches!(n.0, "o_id" | "quan"));
    for (name, get, _) in rest {
        if get(item) != 0 {
            o.insert((*name).into(), get(item).into());
        }
    }
    for (name, get, _) in FLAGS {
        if get(item) {
            o.insert(name.into(), 1.into());
        }
    }
    if item.location == ItemLocation::CarriedBy(w.player_id) {
        // the hero's masks are her slots (what setworn of worn.c keeps), not the object's
        let slots = WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0 | WornMask::W_WEAPONS.0;
        let mask = (item.obj.owornmask & !slots) | w.owornmask(id).0;
        o.remove("owornmask");
        if mask != 0 {
            o.insert("owornmask".into(), mask.into());
        }
    } else if [w.worn.uball, w.worn.uchain].contains(&Some(id)) {
        o.insert("owornmask".into(), w.owornmask(id).0.into());
    }
    let art = artifact_number(item.artifact_id.as_deref());
    if art != 0 {
        o.insert("oartifact".into(), art.into());
    }
    if item.obj.invlet != '\0' {
        o.insert("invlet".into(), (item.obj.invlet as u32).into());
    }
    // the engine's artifact is a kind of its own, with the name that C gives it
    let called = item.artifact_id.as_ref().map(|_| &item.name);
    if let Some(name) = item.obj.oname.as_ref().or(called) {
        o.insert("oname".into(), name.clone().into());
    }
    if let Some(t) = super::attack_fields::timers_json(w, id) {
        o.insert("timers".into(), t);
    }
    let inside = w.arena.items_in_container(id);
    if !inside.is_empty() {
        let list = inside.into_iter().map(|c| object_fields(w, c));
        o.insert("contents".into(), list.collect::<Vec<_>>().into());
    }
    Value::Object(o)
}

/// C's `fobj` and each pile are newest first: mkobj.c place_object puts an
/// object at the head of both. A trace writes the piles but not `fobj`, so
/// the floor gets the order its objects were made in (`o_id`), each pile
/// keeping its own.
pub(super) fn floor_in_age_order(w: &mut SimulationWorld) {
    let (mut seen, mut piles) = (Vec::new(), Vec::new());
    for (_, item) in w.arena.items.iter() {
        if let ItemLocation::Floor(c) = item.location {
            if !seen.contains(&c) {
                seen.push(c);
                piles.push(w.arena.items_at_floor(c));
            }
        }
    }
    let o_id =
        |w: &SimulationWorld, p: &Vec<ItemId>| p.last().map(|id| w.arena.items[*id].obj.o_id);
    // the oldest first: the last object of a pile is its oldest
    while let Some(p) = (0..piles.len())
        .filter(|&p| !piles[p].is_empty())
        .min_by_key(|&p| o_id(w, &piles[p]))
    {
        let id = piles[p].pop().expect("a pile left");
        let at = w.arena.items[id].location.clone();
        w.arena.set_location(id, at);
    }
}

/// The objects at `place` in chain order, as state lines write them.
pub(super) fn chain_fields(w: &SimulationWorld, place: &ItemLocation) -> Vec<Value> {
    let ids = nethacked_arena::chain(&w.arena.items, place);
    ids.into_iter().map(|id| object_fields(w, id)).collect()
}

/// The names of what differs between the world's objects and the expected
/// list, as `path[n].field`; the fields the engine cannot hold are not looked at.
pub(super) fn compare_chain(got: &[Value], want: &[Value], path: &str) -> Vec<String> {
    let mut out = Vec::new();
    if got.len() != want.len() {
        out.push(format!("{path}.len"));
    }
    for (n, (g, w)) in got.iter().zip(want).enumerate() {
        out.extend(compare_object(g, w, &format!("{path}[{n}]")));
    }
    out
}

fn compare_object(got: &Value, want: &Value, path: &str) -> Vec<String> {
    let (g, w) = (got.as_object().unwrap(), want.as_object().unwrap());
    let kind = kind_of(num(w, "otyp"));
    let mut out = Vec::new();
    let mut keys: BTreeSet<&String> = g.keys().chain(w.keys()).collect();
    // `timers` only where the trace has them: a trace of O7's kind has the key on
    // every object ([`mark_timers`]), so a timer the engine alone has is reported.
    // An older trace lacks the key always.
    let timers = w.contains_key("timers");
    keys.retain(|k| !SKIPPED_OBJ_FIELDS.contains(&k.as_str()) && k.as_str() != "contents");
    keys.retain(|k| timers || k.as_str() != "timers");
    keys.retain(|k| k.as_str() != "leashmon"); // `corpsenm`
    for k in keys {
        let skip = k.as_str() == "corpsenm" && !has_species(kind) && !has_leashmon(kind);
        let none = |o: &Map<String, Value>| match o.get(k) {
            Some(Value::Array(a)) if a.is_empty() => Value::from(0),
            other => other.cloned().unwrap_or(Value::from(0)),
        };
        if !skip && none(g) != none(w) {
            out.push(format!("{path}.{k}"));
        }
    }
    let empty = Vec::new();
    let list = |o: &Map<String, Value>| {
        o.get("contents")
            .and_then(Value::as_array)
            .unwrap_or(&empty)
            .clone()
    };
    out.extend(compare_chain(
        &list(g),
        &list(w),
        &format!("{path}.contents"),
    ));
    out
}
