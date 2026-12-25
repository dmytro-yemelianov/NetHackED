//! The fields of the `hero` line that are not one number of the engine's
//! hero record: the three words of each property, the alignment, the role
//! and the race, and the flags that live in other structs. Each is applied by
//! the loader, written by `hero_fields` and compared like the numbers.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::{MonsterSpeciesId as Pm, Prop, RaceId, RoleId};
use nethacked_types::{Alignment, MountState};
use serde_json::{json, Value};

use super::loader::mon_by_id;
use super::state::Fields;
use crate::helpless::{DynamicReason, MultiReason};
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

/// The keys of a `hero` line held here (applied, written, compared).
pub(super) const HELD: [&str; 24] = [
    "props",
    "align",
    "role",
    "race",
    "ac",
    "uhs",
    "umonster",
    "umonnum",
    "usleep",
    "usteed",
    "utrap",
    "utraptype",
    "nv_range",
    "xray_range",
    "uswallow",
    "ustuck",
    "uundetected",
    "debug_mongen",
    "in_mklev",
    "verbose",
    "multi_reason",
    "utotype",
    "uinwater",
    "digging",
];

/// C's roles: (`urole.mnum`, name, the engine's id when it has one).
const C_ROLES: [(Pm, &str, Option<RoleId>); 13] = [
    (
        Pm::ARCHEOLOGIST,
        "Archeologist",
        Some(RoleId::Archaeologist),
    ),
    (Pm::BARBARIAN, "Barbarian", Some(RoleId::Barbarian)),
    (Pm::CAVE_DWELLER, "Caveman", Some(RoleId::Caveman)),
    (Pm::HEALER, "Healer", Some(RoleId::Healer)),
    (Pm::KNIGHT, "Knight", Some(RoleId::Knight)),
    (Pm::MONK, "Monk", Some(RoleId::Monk)),
    (Pm::CLERIC, "Priest", Some(RoleId::Priest)),
    (Pm::RANGER, "Ranger", Some(RoleId::Ranger)),
    (Pm::ROGUE, "Rogue", Some(RoleId::Rogue)),
    (Pm::SAMURAI, "Samurai", Some(RoleId::Samurai)),
    (Pm::TOURIST, "Tourist", Some(RoleId::Tourist)),
    (Pm::VALKYRIE, "Valkyrie", Some(RoleId::Valkyrie)),
    (Pm::WIZARD, "Wizard", Some(RoleId::Wizard)),
];

const U_TRAP_TYPES: [UTrapType; 7] = [
    UTrapType::None,
    UTrapType::BearTrap,
    UTrapType::Pit,
    UTrapType::Web,
    UTrapType::Lava,
    UTrapType::InFloor,
    UTrapType::BuriedBall,
];

/// C's races: (`urace.mnum`, the engine's id).
const C_RACES: [(Pm, RaceId); 5] = [
    (Pm::HUMAN, RaceId::Human),
    (Pm::ELF, RaceId::Elf),
    (Pm::DWARF, RaceId::Dwarf),
    (Pm::GNOME, RaceId::Gnome),
    (Pm::ORC, RaceId::Orc),
];

/// `u.ualign.type`: A_LAWFUL 1, A_NEUTRAL 0, A_CHAOTIC -1.
pub(super) fn align_of(v: i64) -> Alignment {
    match v {
        1 => Alignment::Lawful,
        -1 => Alignment::Chaotic,
        _ => Alignment::Neutral,
    }
}

fn align_code(a: Alignment) -> i64 {
    match a {
        Alignment::Lawful => 1,
        Alignment::Chaotic => -1,
        _ => 0,
    }
}

/// C's `urole.mnum` of the hero, 0 if the role is not one of C's.
fn role_mnum(w: &SimulationWorld) -> i64 {
    let by_id = C_ROLES.iter().find(|r| r.2.is_some() && r.2 == w.role_id);
    let by_name = C_ROLES.iter().find(|r| r.1 == w.role_name);
    by_id.or(by_name).map_or(0, |r| i64::from(r.0 .0))
}

/// The monster the hero rides, as its `m_id` (0 for none).
/// C's `m_id` of `who`, 0 for nobody.
fn m_id_of(w: &SimulationWorld, who: Option<ActorId>) -> i64 {
    who.and_then(|id| w.arena.actors.get(id))
        .map_or(0, |a| i64::from(a.mon.m_id))
}

/// `struct you`'s words of her sight and of what holds her.
fn plight_fields(w: &SimulationWorld) -> [(&'static str, i64); 7] {
    let you = &w.plight;
    [
        ("utrap", i64::from(you.utrap)),
        ("utraptype", you.utraptype as i64),
        ("nv_range", i64::from(you.nv_range)),
        ("xray_range", i64::from(you.xray_range)),
        ("uswallow", i64::from(you.uswallow)),
        ("ustuck", m_id_of(w, you.ustuck)),
        ("uundetected", i64::from(you.uundetected)),
    ]
}

/// Sets them from a line. Returns whether `ustuck` is a monster of the world.
fn apply_plight(w: &mut SimulationWorld, int: impl Fn(&str) -> Option<i64>) -> bool {
    let set = |place: &mut i32, key| *place = int(key).map_or(*place, |v| v as i32);
    set(&mut w.plight.nv_range, "nv_range");
    set(&mut w.plight.xray_range, "xray_range");
    if let Some(v) = int("utrap") {
        w.plight.utrap = v as u32;
    }
    if let Some(v) = int("utraptype") {
        let kind = U_TRAP_TYPES.into_iter().find(|t| *t as i64 == v);
        w.plight.utraptype = kind.unwrap_or_else(|| panic!("utraptype {v} is not one of C"));
    }
    if let Some(v) = int("uundetected") {
        w.plight.uundetected = v != 0;
    }
    if let Some(v) = int("uswallow") {
        w.plight.uswallow = v != 0;
    }
    if let Some(v) = int("ustuck") {
        w.plight.ustuck = mon_by_id(w, v as u32).filter(|_| v != 0);
        return v == 0 || w.plight.ustuck.is_some();
    }
    true
}

/// The timeout of a property the engine keeps in `hero.afflictions`: C's `u.uprops[p].intrinsic & TIMEOUT`.
fn timed_prop(w: &SimulationWorld, p: Prop) -> u32 {
    let a = &w.hero.afflictions;
    match p {
        Prop::Blinded => a.transient.blinded,
        Prop::Confusion => a.transient.confused,
        Prop::Stunned => a.transient.stunned,
        Prop::Halluc => a.transient.hallucinating,
        Prop::Slimed => a
            .sliming
            .as_ref()
            .map_or(0, |s| u32::from(s.turns_remaining)),
        Prop::Stoned => a
            .petrification
            .as_ref()
            .map_or(0, |s| u32::from(s.turns_remaining)),
        _ => 0,
    }
}

/// `props=[[prop, extrinsic, blocked, intrinsic]...]`, every property with a
/// word that is not 0, in C's order.
fn props_of(w: &SimulationWorld) -> Value {
    let list: Vec<Value> = Prop::ALL
        .into_iter()
        .filter_map(|p| {
            let mut u = w.uprop(p);
            // C keeps the timeout in the low bits of `intrinsic`; the engine
            // keeps these in `hero.afflictions`
            u.intrinsic |= timed_prop(w, p);
            let any = u.extrinsic != 0 || u.blocked != 0 || u.intrinsic != 0;
            any.then(|| json!([p as u8, u.extrinsic, u.blocked, u.intrinsic]))
        })
        .collect();
    list.into()
}

/// The fields of [`HELD`] as the engine has them, written like the C line.
pub(super) fn held_fields(w: &SimulationWorld) -> Fields {
    let mut f = Fields::new();
    let hero = &w.arena.actors[w.player_id];
    f.insert("props".into(), props_of(w));
    f.insert("align".into(), align_code(hero.alignment).into());
    f.insert("role".into(), role_mnum(w).into());
    let race = C_RACES
        .iter()
        .find(|r| r.1 == w.hero_race)
        .map_or(0, |r| r.0 .0);
    f.insert("race".into(), race.into());
    f.insert("ac".into(), hero.ac.into());
    f.insert("uhs".into(), w.u_uhs().into());
    // a world no line told its form of has 0 twice: the form is the role's (0 alone is the
    // giant ant's)
    let untold = (w.hero.umonster, w.hero.umonnum) == (0, 0);
    let form = |m: usize| match untold {
        true => role_mnum(w),
        false => m as i64,
    };
    f.insert("umonster".into(), form(w.hero.umonster).into());
    f.insert("umonnum".into(), form(w.hero.umonnum).into());
    f.insert("usleep".into(), (w.moveloop.usleep as i64).into());
    let steed = w.hero.mount.as_ref().map(|m| m.steed_id);
    f.insert("usteed".into(), m_id_of(w, steed).into());
    for (key, v) in plight_fields(w) {
        f.insert(key.into(), v.into());
    }
    f.insert(
        "debug_mongen".into(),
        i64::from(w.moveloop.debug_mongen).into(),
    );
    f.insert("in_mklev".into(), i64::from(w.in_mklev).into());
    f.insert("verbose".into(), 1.into());
    // C keeps gm.multi_reason until nomul(0) or unmul clears it, past the
    // end of the helplessness when nomul(0) set none (steal.c:550)
    let why = w
        .moveloop
        .multi_reason
        .as_ref()
        .map_or("", MultiReason::text);
    f.insert("multi_reason".into(), why.into());
    f.extend(super::terrain::hero_fields_of(w));
    f
}

/// C `gm.multi_reason` from its text: one the engine names, or a
/// `dynamic_multi_reason` (the line has no `m_id`: the engine's own stays
/// while its text is the same).
fn apply_multi_reason(w: &mut SimulationWorld, text: &str) {
    use MultiReason as R;
    let ours = w.moveloop.multi_reason.as_ref().map(MultiReason::text);
    if text.is_empty() || ours == Some(text) {
        w.moveloop.multi_reason = w.moveloop.multi_reason.take().filter(|_| !text.is_empty());
        return;
    }
    let named = [
        R::CheatDeath,
        R::ToyedWithByFate,
        R::FaintedFromHunger,
        R::Sleeping,
        R::Fumbling,
        R::DressingUp,
        R::Disrobing,
        R::ReadingABook,
        R::TakingOffClothes,
        R::ParalyzedByAMonster,
        R::FrozenByAPotion,
        R::SleepingOffADraught,
        R::FrozenByATrap,
        R::OpeningAContainer,
        R::TippingAContainer,
    ];
    let text = text.to_string();
    let why = named.into_iter().find(|r| r.text() == text);
    w.moveloop.multi_reason = Some(why.unwrap_or(R::Dynamic(DynamicReason { m_id: 0, text })));
}

/// Sets the properties from `props=[[prop, extrinsic, blocked, intrinsic]...]`:
/// one that is not in the list becomes zero.
fn apply_props(w: &mut SimulationWorld, list: &[Value]) {
    w.hero_props = Default::default();
    for e in list {
        let n = |i: usize| e.get(i).and_then(Value::as_u64).unwrap_or(0);
        let p =
            Prop::from_c(n(0) as u8).unwrap_or_else(|| panic!("hero props: unknown property {e}"));
        let words = w.hero_props.get_mut(p);
        (words.extrinsic, words.blocked, words.intrinsic) = (n(1) as u32, n(2) as u32, n(3) as u32);
    }
    stage_timed_props(w);
    // the lines record no u.atemp: C's ATEMP(A_DEX) is -1 while the legs are
    // wounded and 0 else (do.c set_wounded_legs, heal_legs; attrib.c:465);
    // a scenario that hurts them itself names no side
    let hurt = w.uprop(Prop::WoundedLegs).extrinsic != 0;
    w.progress.atemp[crate::progress::A_DEX] = -i32::from(hurt);
}

/// C keeps the timeout of these in the low bits of `u.uprops[p].intrinsic`;
/// the engine reads it from `hero.afflictions` (F178): it is moved there.
fn stage_timed_props(w: &mut SimulationWorld) {
    use nethacked_data::props::intrinsic::TIMEOUT;
    let a = |w: &SimulationWorld, p| w.uprop(p).intrinsic & TIMEOUT;
    let (blind, conf, stun) = (
        a(w, Prop::Blinded),
        a(w, Prop::Confusion),
        a(w, Prop::Stunned),
    );
    let (hallu, slime, stone) = (a(w, Prop::Halluc), a(w, Prop::Slimed), a(w, Prop::Stoned));
    for p in [
        Prop::Blinded,
        Prop::Confusion,
        Prop::Stunned,
        Prop::Halluc,
        Prop::Slimed,
        Prop::Stoned,
    ] {
        w.hero_props.get_mut(p).intrinsic &= !TIMEOUT;
    }
    let t = &mut w.hero.afflictions.transient;
    (t.blinded, t.confused, t.stunned, t.hallucinating) = (blind, conf, stun, hallu);
    w.set_body_timer(Prop::Slimed, i64::from(slime));
    w.set_body_timer(Prop::Stoned, i64::from(stone));
}

fn apply_role(w: &mut SimulationWorld, mnum: i64) {
    let row = C_ROLES.iter().find(|r| i64::from(r.0 .0) == mnum);
    let (_, name, id) = row.unwrap_or_else(|| panic!("hero role {mnum} is not a role of C"));
    w.role_name = (*name).to_string();
    w.role_id = *id;
    w.role_init();
}

pub(super) fn apply_steed(w: &mut SimulationWorld, m_id: i64) -> bool {
    if m_id == 0 {
        w.hero.mount = None;
        return true;
    }
    let Some(steed_id) = mon_by_id(w, m_id as u32) else {
        return false;
    };
    w.hero.mount = Some(MountState { steed_id });
    true
}

/// Applies the held fields a `hero` line has; the names of those it could
/// not apply come back (to be listed as skipped).
pub(super) fn apply_held(w: &mut SimulationWorld, f: &Fields) -> Vec<String> {
    let mut left = Vec::new();
    let int = |k: &str| f.get(k).and_then(Value::as_i64);
    if let Some(list) = f.get("props").and_then(Value::as_array) {
        apply_props(w, list);
    }
    let hero: &mut ActorRecord = &mut w.arena.actors[w.player_id];
    if let Some(v) = int("align") {
        hero.alignment = align_of(v);
        w.gods.ualignbase = [align_of(v); 2];
    }
    if let Some(v) = int("ac") {
        hero.ac = v as i32;
    }
    if let Some(v) = int("role") {
        apply_role(w, v);
    }
    if let Some(v) = int("race") {
        let race = C_RACES.iter().find(|r| i64::from(r.0 .0) == v);
        w.hero_race = race
            .unwrap_or_else(|| panic!("hero race {v} is not a race of C"))
            .1;
    }
    super::terrain::apply_hero(w, f);
    super::hero_magic::apply_uhs(w, int("uhs"));
    if let Some(v) = int("usleep") {
        w.moveloop.usleep = v as u64;
    }
    if let Some(text) = f.get("multi_reason").and_then(Value::as_str) {
        apply_multi_reason(w, text);
    }
    if let Some(v) = int("debug_mongen") {
        w.moveloop.debug_mongen = v != 0;
    }
    if let Some(v) = int("in_mklev") {
        w.in_mklev = v != 0;
    }
    if let Some(steed) = int("usteed") {
        w.hero.mount = None; // one that is not in the world yet: `end_group`
        apply_steed(w, steed);
    }
    if !apply_plight(w, int) {
        left.push("ustuck (the monster is not in the world yet)".to_string());
    }
    if let Some(v) = int("umonster") {
        w.hero.umonster = v as usize;
    }
    if let Some(v) = int("umonnum") {
        w.hero.umonnum = v as usize;
        // the trace has no field for `u.mcham`
        if let Some(mdat) = w.youmonst_data().cloned() {
            w.set_mcham(&mdat);
        }
    }
    // `flags.verbose` off has no place yet
    if int("verbose").is_some_and(|v| v != 1) {
        left.push("verbose=0 (the engine is always verbose)".to_string());
    }
    left
}

/// The names of the held fields that differ; `want` is the merged line.
pub(super) fn compare_held(got: &Fields, want: &Fields) -> Vec<String> {
    let mut out = Vec::new();
    let text = |f: &Fields| {
        f.get("multi_reason")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    if want.contains_key("multi_reason") && text(got) != text(want) {
        out.push("multi_reason".to_string());
    }
    if want.contains_key("digging") && got.get("digging") != want.get("digging") {
        out.push("digging".to_string());
    }
    let plain = |k: &&&str| !["props", "verbose", "multi_reason", "digging"].contains(*k);
    for key in HELD.iter().filter(plain) {
        let Some(w) = want.get(*key).and_then(Value::as_i64) else {
            continue;
        };
        if got.get(*key).and_then(Value::as_i64) != Some(w) {
            out.push((*key).to_string());
        }
    }
    if let (Some(g), Some(w)) = (got.get("props"), want.get("props")) {
        out.extend(compare_props(g, w));
    }
    out
}

/// `props[n]` for each property whose three words differ.
fn compare_props(got: &Value, want: &Value) -> Vec<String> {
    let table = |v: &Value| {
        let rows = v.as_array().cloned().unwrap_or_default();
        let key = |r: &Value| r.get(0).and_then(Value::as_u64).unwrap_or(0);
        rows.into_iter()
            .map(|r| (key(&r), r))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let (g, w) = (table(got), table(want));
    let all: std::collections::BTreeSet<u64> = g.keys().chain(w.keys()).copied().collect();
    all.into_iter()
        .filter(|k| g.get(k) != w.get(k))
        .map(|k| format!("props[{k}]"))
        .collect()
}

/// The ball and the chain she drags, wherever they lie.
pub(super) fn bind_ball(w: &mut SimulationWorld) {
    use nethacked_data::WornMask as W;
    for (id, item) in &w.arena.items {
        match item.obj.owornmask {
            m if m & W::W_BALL.0 != 0 => w.worn.uball = Some(id),
            m if m & W::W_CHAIN.0 != 0 => w.worn.uchain = Some(id),
            _ => {}
        }
    }
}

/// The hero's slots (`uwep`, `uquiver`, `uarm`, ...) from the `owornmask` of
/// the pack, as C's `setworn` leaves them. A pack replaced as a whole leaves
/// the old slots pointing at items that are gone. The properties the slots
/// confer are not touched: the `props` of the line say them. The objects keep
/// no slot bit: the slots are the engine's one record of them, which setworn
/// and setnotworn of worn.c clear (GR8-1).
pub(super) fn rebuild_worn(w: &mut SimulationWorld) {
    use nethacked_data::WornMask as W;
    let pid = w.player_id;
    let pack = w.arena.items_carried_by(pid);
    let at = |mask: W| {
        pack.iter()
            .copied()
            .find(|id| w.arena.items[*id].obj.owornmask & mask.0 != 0)
    };
    let worn = &mut w.worn;
    worn.uarm = at(W::W_ARM);
    worn.uarmc = at(W::W_ARMC);
    worn.uarmh = at(W::W_ARMH);
    worn.uarms = at(W::W_ARMS);
    worn.uarmg = at(W::W_ARMG);
    worn.uarmf = at(W::W_ARMF);
    worn.uarmu = at(W::W_ARMU);
    worn.uleft = at(W::W_RINGL);
    worn.uright = at(W::W_RINGR);
    worn.uwep = at(W::W_WEP);
    worn.uswapwep = at(W::W_SWAPWEP);
    worn.uquiver = at(W::W_QUIVER);
    worn.uamul = at(W::W_AMUL);
    worn.ublindf = at(W::W_TOOL);
    worn.twoweap &= worn.uwep.is_some() && worn.uswapwep.is_some();
    let slots = W::W_ARMOR.0 | W::W_ACCESSORY.0 | W::W_WEAPONS.0;
    for id in pack {
        w.arena.items[id].obj.owornmask &= !slots;
    }
}
