//! `hero` and `vitals` lines: the hero's numbers, pack and track, and the
//! counts of births and deaths of each species.

use crate::mvitals::{G_EXTINCT, G_GENOD, G_NOCORPSE, MV_KNOWS_EGG};
use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId, MonsterSpeciesId};
use nethacked_types::Coord;
use serde_json::{json, Value};

use super::hero_magic;
use super::hero_state::{apply_held, compare_held, held_fields, rebuild_worn};
use super::loader::{int, merge, Loader};
use super::objects::{compare_chain, kind_of, object_fields, spawn_chain, sync_corpse_ages};
use super::state::{Fields, StateLine};
use crate::attributes::Attr;
use crate::progress::{A_CHA, A_CON, A_DEX, A_INT, A_STR, A_WIS};
use crate::world::SimulationWorld;

type Get = fn(&SimulationWorld) -> i64;
type Set = fn(&mut SimulationWorld, i64);

/// The numbers of the `hero` line that the engine holds: (name, get, set).
const NUMS: [(&str, Get, Set); 20] = [
    (
        "invoked",
        |w| w.plight.uevent.invoked.into(),
        |w, v| w.plight.uevent.invoked = v != 0,
    ),
    (
        "ublessed",
        |w| w.divine_protection.into(),
        |w, v| w.divine_protection = v as i32,
    ),
    (
        "x",
        |w| w.hero_coord().x as i64,
        |w, v| set_xy(w, Some(v), None),
    ),
    (
        "y",
        |w| w.hero_coord().y as i64,
        |w, v| set_xy(w, None, Some(v)),
    ),
    (
        "ux0",
        |w| w.plight.ux0.into(),
        |w, v| w.plight.ux0 = v as i16,
    ),
    (
        "uy0",
        |w| w.plight.uy0.into(),
        |w, v| w.plight.uy0 = v as i16,
    ),
    ("hp", |w| w.uhp().0.into(), |w, v| w.hero.base_hp = v as i32),
    (
        "hpmax",
        |w| w.uhp().1.into(),
        |w, v| w.hero.base_max_hp = v as i32,
    ),
    (
        "ulevel",
        |w| w.arena.actors[w.player_id].level as i64,
        |w, v| w.arena.actors[w.player_id].level = v as u32,
    ),
    (
        "str",
        |w| w.acurr(Attr::Str).into(), // the others are C's ABASE
        |w, v| w.progress.attr_base[A_STR] += v as i32 - w.acurr(Attr::Str),
    ),
    // before `luck`, which is the sum
    (
        "moreluck",
        |w| w.gods.moreluck.into(),
        |w, v| w.gods.moreluck = v as i32,
    ),
    (
        "luck",
        |w| w.luck().into(),
        |w, v| w.player_luck = v as i32 - w.gods.moreluck,
    ),
    (
        "alignrecord",
        |w| w.alignment_record as i64,
        |w, v| w.alignment_record = v as i32,
    ),
    (
        "moves",
        |w| w.scheduler.turn as i64,
        |w, v| w.scheduler.turn = v as u64,
    ),
    ("ident", |w| w.ident as i64, |w, v| w.ident = v as u32),
    (
        "umovement",
        |w| i64::from(w.scheduler.hero_energy),
        |w, v| w.scheduler.hero_energy = v as u32,
    ),
    (
        "uhunger",
        |w| w.player_nutrition as i64,
        |w, v| w.player_nutrition = v as i32,
    ),
    (
        "gold",
        |w| w.player_gold as i64,
        |w, v| w.player_gold = v as u32,
    ),
    // F197: the o_id of the hero's coins, 0 for none (C: the gold object in the pack)
    (
        "goldoid",
        |w| w.ending.gold_oid.map_or(0, i64::from),
        |w, v| w.ending.gold_oid = (v != 0).then_some(v as u32),
    ),
    (
        "uexp",
        |w| w.progress.exp as i64,
        |w, v| w.progress.exp = v as u64,
    ),
];

const NUMS2: [(&str, Get, Set); 17] = [
    // T25: the five attributes after `str`, base values (C's ABASE)
    (
        "int",
        |w| w.progress.attr_base[A_INT] as i64,
        |w, v| w.progress.attr_base[A_INT] = v as i32,
    ),
    (
        "wis",
        |w| w.progress.attr_base[A_WIS] as i64,
        |w, v| w.progress.attr_base[A_WIS] = v as i32,
    ),
    (
        "dex",
        |w| w.progress.attr_base[A_DEX] as i64,
        |w, v| w.progress.attr_base[A_DEX] = v as i32,
    ),
    (
        "con",
        |w| w.progress.attr_base[A_CON] as i64,
        |w, v| w.progress.attr_base[A_CON] = v as i32,
    ),
    (
        "cha",
        |w| w.progress.attr_base[A_CHA] as i64,
        |w, v| w.progress.attr_base[A_CHA] = v as i32,
    ),
    // X2: u.uswldtim, u.usick_type, u.uhppeak (you.h), the attack lanes' state
    (
        "uswldtim",
        |w| w.plight.uswldtim as i64,
        |w, v| w.plight.uswldtim = v as u32,
    ),
    (
        "usick_type",
        |w| w.plight.usick_type as i64,
        |w, v| w.plight.usick_type = v as u8,
    ),
    (
        "uhppeak",
        |w| w.plight.uhppeak as i64,
        |w, v| w.plight.uhppeak = v as i32,
    ),
    // svc.context.no_of_wizards (context.h:145): the Wizard's count, makemon.c:1371, muse.c:783
    (
        "no_of_wizards",
        |w| w.attack.no_of_wizards as i64,
        |w, v| w.attack.no_of_wizards = v as u32,
    ),
    // gm.multi (F171): below 0 the hero is helpless (the engine's
    // `helpless`), above it a count
    (
        "multi",
        |w| {
            let h = w.hero.afflictions.transient.helpless;
            if h > 0 {
                -i64::from(h)
            } else {
                i64::from(w.moveloop.multi)
            }
        },
        |w, v| {
            w.hero.afflictions.transient.helpless = (-v).max(0) as u32;
            w.moveloop.multi = v.max(0) as u32;
        },
    ),
    // svc.context.mon_moving (F178): set around movemon (mon.c)
    (
        "mon_moving",
        |w| i64::from(w.attack.mon_moving),
        |w, v| w.attack.mon_moving = v != 0,
    ),
    ("uen", |w| w.player_pw as i64, |w, v| w.player_pw = v as u32),
    (
        "uenmax",
        |w| w.player_max_pw as i64,
        |w, v| w.player_max_pw = v as u32,
    ),
    // svq.quest_status and u.uevent.qcompleted
    (
        "leader_m_id",
        |w| i64::from(w.quest_state.leader_m_id),
        |w, v| w.quest_state.leader_m_id = v as u32,
    ),
    (
        "leader_is_dead",
        |w| i64::from(w.quest_state.leader_is_dead),
        |w, v| w.quest_state.leader_is_dead = v != 0,
    ),
    (
        "got_thanks",
        |w| i64::from(w.quest_state.got_thanks),
        |w, v| w.quest_state.got_thanks = v != 0,
    ),
    (
        "qcompleted",
        |w| i64::from(w.quest_state.qcompleted),
        |w, v| w.quest_state.qcompleted = v != 0,
    ),
];

/// Fields of the `hero` line the engine cannot hold yet: neither applied nor
/// compared, and every report names them. Each has a note: who needs it
/// (the C reader) and what the engine lacks.
#[rustfmt::skip] // check-oracle-fields.py reads a key a line
pub const SKIPPED_HERO_FIELDS: [&str; 5] = [
    // u.uz: the engine has `depth` (applied from `level begin`) and a
    // `BranchId`, its number is the dungeon's; not compared yet (M7)
    "dnum",
    "dlevel",
    // u.uluck: Luck (`luck`) and `moreluck` are compared, and tell it;
    // clone_mon makemon.c:912 reads u.uluck; luck changes over time in nh_timeout
    // (timeout.c), compared once that is ported (M7)
    "uluck",
    // u.uhave: no flags; makemon.c:1332, :1389, peace_minded :2294, levl_follower
    // mondata.c:1225 (C1 `makemon`) need `amulet`; derivable from the pack (M7)
    "uhave",
    // u.uz0: the level before the last move; no state; mon_arrive dog.c:565
    // (P), goto_level (M7)
    "uz0",
];

/// More of them: C's flags that are not the hero's.
const SKIPPED_HERO_FLAGS: [&str; 2] = [
    // u.uevent.qexpelled, udemigod: the engine's QuestState is another shape
    // and udemigod is not loaded yet; mon_arrive dog.c:564 (P), M7 quest, M8
    "qexpelled",
    "udemigod",
];

fn set_xy(w: &mut SimulationWorld, x: Option<i64>, y: Option<i64>) {
    let p = &mut w.arena.actors[w.player_id].coord;
    *p = Coord::new_unchecked(x.map_or(p.x, |v| v as usize), y.map_or(p.y, |v| v as usize));
}

fn all_nums() -> impl Iterator<Item = &'static (&'static str, Get, Set)> {
    NUMS.iter()
        .chain(NUMS2.iter())
        .chain(super::shop_state::NUMS3.iter())
        .chain(hero_magic::NUMS4.iter())
        .chain(super::hero_forms::NUMS5.iter())
}

fn is_known(key: &str) -> bool {
    all_nums().any(|n| n.0 == key)
        || SKIPPED_HERO_FIELDS.contains(&key)
        || SKIPPED_HERO_FLAGS.contains(&key)
        || super::shop_state::ROOM_LISTS.contains(&key)
        || super::hero_state::HELD.contains(&key)
        || hero_magic::LISTS.contains(&key)
        || key == hero_magic::ADVANCED
        || key == super::hero_forms::TRAPINFO
        || ["track", "pack"].contains(&key)
}

impl Loader {
    /// A `hero` line.
    pub(super) fn hero_line(&mut self, line: &StateLine) {
        for key in line.fields.keys() {
            assert!(is_known(key), "unknown hero field {key}");
        }
        merge(&mut self.hero, &line.fields);
        for (name, _, set) in all_nums() {
            if let Some(v) = line.fields.get(*name).and_then(Value::as_i64) {
                set(&mut self.world, v);
            }
        }
        super::shop_state::apply_room_lists(&mut self.world, &line.fields);
        super::endgame::hero_in_bubble(&mut self.world);
        if int(&line.fields, "uhave") & 1 != 0 {
            self.world.attack.made_amulet = true; // C: mkobj.c mksobj made the one she has
        }
        if line.fields.contains_key("moves") {
            sync_corpse_ages(&mut self.world);
        }
        for key in line.fields.keys() {
            let flag = SKIPPED_HERO_FLAGS.contains(&key.as_str());
            if flag || SKIPPED_HERO_FIELDS.contains(&key.as_str()) {
                self.skip("hero", key);
            }
        }
        let mut left = apply_held(&mut self.world, &line.fields);
        left.extend(hero_magic::apply(&mut self.world, &line.fields));
        hero_magic::apply_hit_points(&mut self.world, &line.fields);
        for left in left {
            self.skip("hero", &left);
        }
        if let Some(base) = self.alignbase {
            self.world.gods.ualignbase = base; // the `align` above is only the current
        }
        if let Some(list) = line.fields.get("pack").and_then(Value::as_array) {
            let pid = self.world.player_id;
            for old in self.world.arena.items_carried_by(pid) {
                self.destroy_with_contents(old);
            }
            let place = ItemLocation::CarriedBy(pid);
            // the hero's coins are her purse (`gold`), which keeps their o_id
            let (coins, list) = coins_and_rest(list);
            let oid = coins.first().and_then(|c| c["o_id"].as_u64());
            self.world.ending.gold_oid = oid.map(|o| o as u32);
            spawn_chain(&mut self.world, &list, &place, &mut self.skipped);
            rebuild_worn(&mut self.world);
        }
        if let Some(t) = line.fields.get("track") {
            set_track(&mut self.world, t);
        }
    }

    /// A `vitals <species> born= died= flags=` line.
    pub(super) fn vitals_line(&mut self, line: &StateLine) {
        let m = MonsterSpeciesId(line.word_int(0).unwrap_or_else(|e| panic!("vitals: {e}")) as u16);
        for key in line.fields.keys() {
            assert!(
                ["born", "died", "flags"].contains(&key.as_str()),
                "unknown vitals field {key}"
            );
        }
        let (born, died) = (
            int(&line.fields, "born") as u8,
            int(&line.fields, "died") as u8,
        );
        self.world.births.insert(m, born);
        self.world.ending.died.insert(m, died);
        set_vflags(&mut self.world, m, int(&line.fields, "flags"));
        // G_KNOWN (4): no place; makemon (C1)
        if int(&line.fields, "flags") & 4 != 0 {
            self.skip("vitals", "flags G_KNOWN");
        }
    }
}

/// C `mvitals[m].mvflags` as C holds it: with the species' own G_NOCORPSE
/// (`mons[].geno`).
pub(super) fn vflags(w: &SimulationWorld, m: MonsterSpeciesId) -> i64 {
    let Some(def) = w.ruleset.monster_by_id(m) else {
        return 0;
    };
    let nocorpse = def.gen_flags.iter().any(|f| f == "nocorpse");
    i64::from(w.mvflags(m)) | if nocorpse { i64::from(G_NOCORPSE) } else { 0 }
}

fn set_vflags(w: &mut SimulationWorld, m: MonsterSpeciesId, flags: i64) {
    let bits = G_EXTINCT | G_GENOD | MV_KNOWS_EGG;
    w.clear_mvflags(m, bits | G_NOCORPSE);
    let set = u8::try_from(flags & i64::from(bits | G_NOCORPSE)).unwrap_or(0);
    if set != 0 {
        w.add_mvflags(m, set);
    }
}

/// `track={cnt,pnt,sq}`: the hero's track on the level, oldest first.
fn set_track(w: &mut SimulationWorld, t: &Value) {
    let n = |k: &str| t.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
    let (cnt, pnt) = (n("cnt"), n("pnt"));
    let sq = t
        .get("sq")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut ring = vec![Coord::new_unchecked(0, 0); cnt];
    for (i, p) in sq.iter().enumerate().take(cnt) {
        let at = |j: usize| p.get(j).and_then(Value::as_u64).unwrap_or(0) as usize;
        let slot = (pnt + 100 * 2 - cnt + i) % 100;
        ring[slot.min(cnt.saturating_sub(1))] = Coord::new_unchecked(at(0), at(1));
    }
    w.level.utrack = nethacked_dungeon::level::Utrack { ring, pnt };
}

/// The hero as a `hero` line writes the fields the engine holds.
pub fn hero_fields(w: &SimulationWorld) -> Fields {
    let mut f = Fields::new();
    for (name, get, _) in all_nums() {
        f.insert((*name).into(), get(w).into());
    }
    super::shop_state::room_list_fields(w, &mut f);
    f.extend(held_fields(w));
    hero_magic::fields(w, &mut f);
    // C keeps its chain in the order of the letters (invent.c `reorder_invent`)
    let pack: Vec<Value> = (w.invent().into_iter())
        .map(|id| object_fields(w, id))
        .collect();
    f.insert("pack".into(), pack.into());
    let u = &w.level.utrack;
    let sq: Vec<Value> = (0..u.ring.len())
        .map(|i| {
            let c = u.ring[(u.pnt + 100 * 2 - u.ring.len() + i) % 100 % u.ring.len().max(1)];
            json!([c.x, c.y])
        })
        .collect();
    f.insert(
        "track".into(),
        json!({"cnt": u.ring.len(), "pnt": u.pnt, "sq": sq}),
    );
    f
}

/// The coins of C's pack, which the engine holds as a purse, and the rest.
fn coins_and_rest(pack: &[Value]) -> (Vec<Value>, Vec<Value>) {
    let otyp = |o: &Value| o["otyp"].as_i64().unwrap_or(0);
    (pack.iter().cloned()).partition(|o| kind_of(otyp(o)) == ItemKindId::GOLD_PIECE)
}

/// The names of the fields of the hero's line that differ (the pack as
/// `pack[n].field`).
pub(super) fn compare_hero(got: &Fields, want: &Fields) -> Vec<String> {
    let mut out = Vec::new();
    for (field, _, _) in all_nums() {
        let key = (*field).to_string();
        // the fields of X2 and F2 are compared where the trace has them (older traces lack them)
        let new = [
            "uswldtim",
            "usick_type",
            "uhppeak",
            "multi",
            "mon_moving",
            "int",
            "wis",
            "dex",
            "con",
            "cha",
            "uinvault",
            "tx",
            "ty",
            "run",
            "travel",
            "goldoid",
            "leader_m_id",
            "leader_is_dead",
            "got_thanks",
            "qcompleted",
        ]
        .contains(field)
            || hero_magic::added(field);
        if new && !want.contains_key(*field) {
            continue;
        }
        if int(got, field) != int(want, field) {
            out.push(key);
        }
    }
    for key in super::shop_state::ROOM_LISTS {
        if want.contains_key(key) && got.get(key) != want.get(key) {
            out.push(key.into());
        }
    }
    out.extend(compare_held(got, want));
    out.extend(hero_magic::compare(got, want));
    if got.get("track") != want.get("track") && want.contains_key("track") {
        out.push("track".into());
    }
    let list = |f: &Fields| {
        f.get("pack")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    if want.contains_key("pack") {
        // C's coins are compared as `gold`, their sum
        let (_, want_pack) = coins_and_rest(&list(want));
        out.extend(compare_chain(&list(got), &want_pack, "pack"));
    }
    out
}

/// The names of the fields of the hero's line that differ from `want` (a merged
/// `hero` line): the numbers, the held things, the track and the pack.
pub fn hero_diff(world: &SimulationWorld, want: &Fields) -> Vec<String> {
    compare_hero(&hero_fields(world), want)
}
