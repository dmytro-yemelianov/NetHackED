//! `mon` lines: a monster of C's `struct monst` made in the world, written
//! back and compared field by field (README, *Monster state lines*).

use std::sync::Arc;

use nethacked_arena::{ActorId, ActorRecord, ActorSex, ActorSpecies, Edog, ItemLocation, MCoord};
use nethacked_data::MonsterSpeciesId;
use nethacked_types::Coord;
use serde_json::{json, Value};

use super::attack_fields::{apply_emin, apply_wtail, emin_json, wtail_json};
use super::loader::{int, merge, mon_by_id, Loader};
use super::mon_fields::{all_ints, known, SKIPPED_MON_FIELDS};
use super::objects::{chain_fields, compare_chain, spawn_chain};
use super::state::{Fields, StateLine};
use crate::mon_types::MigratingMon;
use crate::world::SimulationWorld;

/// C's species number of the record, -1 for a species of a pack.
pub(super) fn species_of(a: &ActorRecord) -> i64 {
    match &a.species {
        Some(ActorSpecies::Vanilla(n)) => {
            MonsterSpeciesId::from_c_name(n).map_or(-1, |m| m.0 as i64)
        }
        _ => -1,
    }
}

/// Gives the record the species `m`: the name and what a definition holds.
fn retype(a: &mut ActorRecord, rules: &nethacked_data::Ruleset, m: i64) {
    let def = rules.monster_by_id(MonsterSpeciesId(m as u16));
    let def = def.unwrap_or_else(|| panic!("no species {m}"));
    let base = def.create_record_with_hp(a.coord, a.hp, a.max_hp, a.level);
    a.name = base.name;
    a.species = base.species;
    (a.ac, a.speed, a.alignment) = (base.ac, base.speed, base.alignment);
    (a.intrinsics, a.is_unique, a.abilities) = (base.intrinsics, base.is_unique, base.abilities);
}

fn pair(v: Option<&Value>) -> (i64, i64) {
    let at = |i: usize| {
        v.and_then(|v| v.get(i))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    };
    (at(0), at(1))
}

fn coord(v: (i64, i64)) -> MCoord {
    MCoord {
        x: v.0 as i16,
        y: v.1 as i16,
    }
}

impl Loader {
    /// A `mon <m_id> ...` line.
    pub(super) fn mon_line(&mut self, line: &StateLine) {
        let id = line.word_int(0).unwrap_or_else(|e| panic!("mon line: {e}")) as u32;
        for key in line.fields.keys() {
            assert!(known(key), "unknown mon field {key}");
        }
        if int(&line.fields, "offlevel") != 0 {
            self.migrate(id, &line.fields);
            return;
        }
        if self.off.remove(&id).is_some() {
            // the kit's line after a call is whole (it has `species`): it replaces the line
            // off the level, a field it leaves out is 0 (dog.c:448 mon_arrive clears mstate)
            assert!(
                line.fields.contains_key("species"),
                "mon {id}: a line of changes off the level"
            );
            let mut whole = line.fields.clone();
            whole.remove("offlevel");
            self.world.migrating.retain(|m| m.actor.mon.m_id != id);
            self.spawn_mon(id, &whole);
        } else if let Some((_, f)) = self.fresh.iter_mut().find(|(i, _)| *i == id) {
            merge(f, &line.fields);
        } else if self.mons.contains_key(&id) && self.actor(id).is_some() {
            self.update_mon(id, &line.fields);
        } else if self.block {
            self.fresh.push((id, line.fields.clone()));
        } else {
            self.spawn_mon(id, &line.fields);
        }
    }

    /// A monster on no level (`offlevel=1`): it waits in `migrating_mons` with
    /// its pack, for the level in `mux`, `muy` (C `migrate_to_level`).
    fn migrate(&mut self, id: u32, fields: &Fields) {
        self.off.insert(id, fields.clone());
        self.spawn_mon(id, fields);
        self.mons.remove(&id);
        let aid = self.actor(id).expect("the monster just made");
        let mut pack = Vec::new();
        let mut todo = self.world.arena.items_carried_by(aid);
        while let Some(item) = todo.pop() {
            todo.extend(self.world.arena.items_in_container(item));
            pack.push((item, self.world.arena.items.remove(item).expect("an item")));
        }
        let actor = self.world.arena.destroy_actor(aid).expect("the actor");
        if int(fields, "mux") != 0 {
            self.skip("mon", "offlevel to a dungeon but the Dungeons of Doom");
        }
        // C overloads mux, muy and mtrack[] (dog.c:917); a follower of the
        // hero keeps its own track there
        let doom = nethacked_types::BranchId::DungeonsOfDoom;
        let track = actor.mon.mtrack;
        self.world.migrating.push(MigratingMon {
            mux: doom,
            muy: int(fields, "muy") as usize,
            mtrack2: (doom, track[2].y as usize),
            mtrack1: track[1],
            mtrack0: track[0],
            actor,
            pack,
            stays: None,
        });
    }

    /// A monster that left `fmon`.
    pub(super) fn mongone(&mut self, line: &StateLine) {
        let id = line.word_int(0).unwrap_or_else(|e| panic!("mongone: {e}")) as u32;
        if let Some(aid) = self.actor(id) {
            let carried = self.world.arena.items_carried_by(aid);
            carried
                .into_iter()
                .for_each(|i| self.destroy_with_contents(i));
            self.world.arena.destroy_actor(aid);
        }
        self.mons.remove(&id);
        self.fresh.retain(|(i, _)| *i != id);
    }

    pub(super) fn destroy_with_contents(&mut self, id: nethacked_arena::ItemId) {
        for c in self.world.arena.items_in_container(id) {
            self.destroy_with_contents(c);
        }
        self.world.arena.destroy_item(id);
    }

    /// Makes a monster from its first line (every field it lists; the rest is 0).
    pub(super) fn spawn_mon(&mut self, id: u32, fields: &Fields) {
        let m = int(fields, "species");
        let rules = Arc::clone(&self.world.ruleset);
        let def = rules.monster_by_id(MonsterSpeciesId(m as u16));
        let def = def.unwrap_or_else(|| panic!("mon {id}: no species {m}"));
        let at = Coord::new_unchecked(int(fields, "x") as usize, int(fields, "y") as usize);
        let mut rec = def.create_record_with_hp(at, 1, 1, 0);
        rec.mon.m_id = id;
        let aid = self.world.arena.spawn_actor(rec);
        self.mons.insert(id, fields.clone());
        self.apply_mon(aid, fields, true);
    }

    fn update_mon(&mut self, id: u32, part: &Fields) {
        let aid = self.actor(id).expect("monster in the world");
        merge(self.mons.get_mut(&id).expect("model"), part);
        self.apply_mon(aid, part, false);
    }

    /// Sets what `f` lists (all of it when `full`: an absent field is 0).
    fn apply_mon(&mut self, aid: ActorId, f: &Fields, full: bool) {
        let rules = Arc::clone(&self.world.ruleset);
        let a = &mut self.world.arena.actors[aid];
        if let Some(m) = f.get("species").and_then(Value::as_i64) {
            retype(a, &rules, m);
        }
        for (name, _, set) in all_ints() {
            if full || f.contains_key(*name) {
                set(a, int(f, name));
            }
        }
        // C mon_leaving_level takes a dead monster off the map: it has no square
        a.is_dead = a.hp == 0;
        let neuter = rules
            .monster_by_id(MonsterSpeciesId(species_of(a).max(0) as u16))
            .is_some_and(nethacked_data::mondata::is_neuter);
        // a neuter form keeps C's `female` of a shapeshifter (D2)
        if neuter && a.sex != Some(ActorSex::Female) {
            a.sex = Some(ActorSex::Neuter);
        }
        if full {
            a.mon.mcansee = f.get("mcansee").is_none_or(|v| v.as_i64() != Some(0));
        }
        self.apply_special(aid, f, full);
        for key in f
            .keys()
            .filter(|k| SKIPPED_MON_FIELDS.contains(&k.as_str()))
        {
            self.skip("mon", key);
        }
    }

    fn apply_special(&mut self, aid: ActorId, f: &Fields, full: bool) {
        let a = &mut self.world.arena.actors[aid];
        let has = |k: &str| full || f.contains_key(k);
        if has("x") || has("y") {
            let (x, y) = (int(f, "x") as usize, int(f, "y") as usize);
            let old = a.coord;
            a.coord = Coord::new_unchecked(
                if f.contains_key("x") || full {
                    x
                } else {
                    old.x
                },
                if f.contains_key("y") || full {
                    y
                } else {
                    old.y
                },
            );
        }
        if has("cham") {
            let c = f.get("cham").and_then(Value::as_i64).unwrap_or(0);
            let name = |m: i64| MonsterSpeciesId(m as u16).c_name().to_owned();
            a.mon.cham = (c >= 0).then(|| ActorSpecies::Vanilla(name(c)));
        }
        if has("mtrack") {
            let t = f.get("mtrack").and_then(Value::as_array);
            let t = t.map(|t| t.iter().map(|p| coord(pair(Some(p)))).collect::<Vec<_>>());
            (a.mon.mtrack)
                .iter_mut()
                .zip(t.unwrap_or_default())
                .for_each(|(d, s)| *d = s);
        }
        if has("mgoal") {
            a.mon.mgoal = coord(pair(f.get("mgoal")));
        }
        if has("mgivenname") {
            let n = f
                .get("mgivenname")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty());
            a.mon.mgivenname = n.map(str::to_string);
        }
        if has("mcorpsenm") {
            // C NON_PM (-1) is no value; has_mcorpsenm() is false
            a.mon.mcorpsenm = Some(int(f, "mcorpsenm") as i32).filter(|v| *v > 0);
        }
        if has("edog") {
            a.mon.edog = f.get("edog").and_then(edog);
        }
        apply_emin(a, f, full);
        super::shop_state::apply_exts(&mut a.mon, f, full);
        apply_wtail(&mut self.world, aid, f);
        self.apply_pack(aid, f, full);
    }

    /// `minvent` replaces the pack; `mw` names the weapon by `o_id`.
    fn apply_pack(&mut self, aid: ActorId, f: &Fields, full: bool) {
        // a line without `mw` leaves the weapon where it was (only a first line means 0)
        let old = self.world.arena.actors[aid].mon.mw;
        let old = old
            .and_then(|id| self.world.arena.items.get(id))
            .map(|i| i.obj.o_id as i64);
        if full || f.contains_key("minvent") {
            for old in self.world.arena.items_carried_by(aid) {
                self.destroy_with_contents(old);
            }
            let list = f
                .get("minvent")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let place = ItemLocation::CarriedBy(aid);
            spawn_chain(&mut self.world, &list, &place, &mut self.skipped);
        }
        if full || f.contains_key("mw") || f.contains_key("minvent") {
            let want = match (f.contains_key("mw"), full) {
                (true, _) => int(f, "mw"),
                (false, true) => 0,
                (false, false) => old.unwrap_or(0),
            };
            let items = &self.world.arena.items;
            let w = items
                .iter()
                .find(|(_, i)| want != 0 && i.obj.o_id as i64 == want);
            let w = w.filter(|(_, i)| i.location == ItemLocation::CarriedBy(aid));
            let mw = w.map(|(id, _)| id);
            self.world.arena.actors[aid].mon.mw = mw;
        }
    }
}

fn edog(v: &Value) -> Option<Edog> {
    let o = v.as_object().filter(|o| !o.is_empty())?;
    let n = |k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(0);
    let (gx, gy) = pair(o.get("ogoal"));
    Some(Edog {
        parentmid: 0,
        droptime: n("droptime"),
        dropdist: n("dropdist") as u32,
        apport: n("apport") as i32,
        whistletime: n("whistletime"),
        hungrytime: n("hungrytime"),
        ogoal: coord((gx, gy)),
        abuse: n("abuse") as i32,
        revivals: n("revivals") as i32,
        mhpmax_penalty: n("mhpmax_penalty") as i32,
        killed_by_u: n("killed_by_u") != 0,
    })
}

/// The monster as a `mon` line writes it: the always present fields, the
/// others when not 0.
pub fn mon_fields(w: &SimulationWorld, id: ActorId) -> Fields {
    let a = &w.arena.actors[id];
    let mut f = Fields::new();
    let species = species_of(a);
    let cham = a.mon.cham.as_ref();
    let cham = cham.map_or(-1, |c| match c {
        ActorSpecies::Vanilla(n) => MonsterSpeciesId::from_c_name(n).map_or(-1, |m| m.0 as i64),
        ActorSpecies::Custom(_) => -1,
    });
    f.insert("mnum".into(), species.into());
    f.insert("species".into(), species.into());
    f.insert("cham".into(), cham.into());
    f.insert("x".into(), a.coord.x.into());
    f.insert("y".into(), a.coord.y.into());
    for (key, get, _) in all_ints() {
        let always = matches!(
            *key,
            "mux"
                | "muy"
                | "mhp"
                | "mhpmax"
                | "m_lev"
                | "movement"
                | "mtame"
                | "mpeaceful"
                | "malign"
                | "mcansee"
                | "mcanmove"
        );
        if always || get(a) != 0 {
            f.insert((*key).into(), get(a).into());
        }
    }
    let t: Vec<Value> = a.mon.mtrack.iter().map(|c| json!([c.x, c.y])).collect();
    f.insert("mtrack".into(), t.into());
    write_rest(w, id, &mut f);
    f
}

fn write_rest(w: &SimulationWorld, id: ActorId, f: &mut Fields) {
    let a = &w.arena.actors[id];
    if a.mon.mgoal != MCoord::default() {
        f.insert("mgoal".into(), json!([a.mon.mgoal.x, a.mon.mgoal.y]));
    }
    if let Some(mw) = a.mon.mw.and_then(|i| w.arena.items.get(i)) {
        f.insert("mw".into(), mw.obj.o_id.into());
    }
    if let Some(n) = &a.mon.mgivenname {
        f.insert("mgivenname".into(), n.clone().into());
    }
    if let Some(c) = a.mon.mcorpsenm {
        f.insert("mcorpsenm".into(), c.into());
    }
    if let Some(e) = &a.mon.edog {
        let g = e.ogoal;
        f.insert(
            "edog".into(),
            json!({"droptime": e.droptime, "dropdist": e.dropdist,
            "apport": e.apport, "whistletime": e.whistletime, "hungrytime": e.hungrytime,
            "ogoal": [g.x, g.y], "abuse": e.abuse, "revivals": e.revivals,
            "mhpmax_penalty": e.mhpmax_penalty, "killed_by_u": e.killed_by_u as i64}),
        );
    }
    super::shop_state::ext_fields(&a.mon, f);
    if let Some(e) = emin_json(a) {
        f.insert("emin".into(), e);
    }
    if let Some(t) = wtail_json(w, id) {
        f.insert("wtail".into(), t);
    }
    let pack = chain_fields(w, &ItemLocation::CarriedBy(id));
    if !pack.is_empty() {
        f.insert("minvent".into(), pack.into());
    }
}

/// A trace line of a monster: its `m_id` and every field it has (the merge
/// of its lines, an absent field being 0).
#[derive(Debug, Clone, PartialEq)]
pub struct MonLine {
    pub m_id: u32,
    pub fields: Fields,
}

fn is_zero(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_i64() == Some(0),
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::Null => true,
        Value::Bool(b) => !b,
    }
}

/// Whether a line is of a neuter species. C `gender()` has no sex for it
/// (mondata.c:1182) and neither has the engine, but a special level sets
/// `mtmp->female` on any species (sp_lev.c:2125).
fn is_neuter_line(f: &Fields) -> bool {
    let species = f.get("species").and_then(Value::as_u64).unwrap_or(0) as usize;
    let bits = nethacked_data::mflags::SPECIES_BITS.get(species);
    bits.is_some_and(|b| b.flags2 & nethacked_data::mflags::M2_NEUTER != 0)
}

/// Whether `k` is the `wtail` of a worm whose trace has none: C's `wtails`
/// always hold the head's square, so a worm with a slot and no `wtail` comes
/// from a trace recorded before the kit wrote the field (shape-chameleon).
fn unrecorded_tail(k: &str, want: &Fields) -> bool {
    let wormno = want.get("wormno").and_then(Value::as_i64).unwrap_or(0);
    k == "wtail" && wormno != 0 && !want.contains_key("wtail")
}

/// The names of the fields on which two merged lines of a monster differ,
/// the fields the engine cannot hold left out; `mon_diff` and the replay of
/// calls use it.
pub(super) fn compare_mon(got: &Fields, want: &Fields) -> Vec<String> {
    let zero = Value::from(0);
    let mut keys: Vec<&String> = got.keys().chain(want.keys()).collect();
    keys.sort();
    keys.dedup();
    let sexless = is_neuter_line(want);
    let mut out = Vec::new();
    for k in keys {
        if k == "female" && sexless {
            continue;
        }
        if SKIPPED_MON_FIELDS.contains(&k.as_str()) || k == "minvent" || unrecorded_tail(k, want) {
            continue;
        }
        let (g, w) = (got.get(k).unwrap_or(&zero), want.get(k).unwrap_or(&zero));
        let masked = |v: &Value| match k.as_str() {
            // C's NON_PM (-1) is the same as no value
            "mcorpsenm" => Value::from(v.as_i64().unwrap_or(0).max(0)),
            _ => v.clone(),
        };
        let same = match (is_zero(&masked(g)) && is_zero(&masked(w)), k.as_str()) {
            (true, _) => true,
            (_, "edog") => g == w,
            // a trace older than the shops' milestone tells part of a shopkeeper
            (_, "eshk") => match (g.as_object(), w.as_object()) {
                (Some(g), Some(w)) => w.iter().all(|(k, v)| g.get(k) == Some(v)),
                _ => false,
            },
            _ => masked(g) == masked(w),
        };
        if !same {
            out.push(k.clone());
        }
    }
    let list = |f: &Fields| {
        f.get("minvent")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    if !compare_chain(&list(got), &list(want), "minvent").is_empty() {
        out.push("minvent".into());
    }
    out
}

/// The fields of the monster `line.m_id` of `world` that differ from `line`,
/// by name. A monster that is not in the world differs in `m_id`.
pub fn mon_diff(world: &SimulationWorld, line: &MonLine) -> Vec<String> {
    match mon_by_id(world, line.m_id) {
        Some(id) => compare_mon(&mon_fields(world, id), &line.fields),
        None => vec!["m_id".into()],
    }
}

impl MonLine {
    /// The merged line of monster `m_id` in the first block of a trace's lines.
    pub fn from_fields(m_id: u32, fields: Fields) -> Self {
        Self { m_id, fields }
    }
}
