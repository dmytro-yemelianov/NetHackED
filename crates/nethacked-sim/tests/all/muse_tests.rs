//! U1 and U2: the items a monster uses (C muse.c). The calls of the traces
//! come first; below them the lines of C that no trace reaches, each with
//! its place in C.

#[path = "support/gear.rs"]
mod gear;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay.rs"]
mod replay;
#[path = "support/made.rs"]
mod support_made;

use std::cell::RefCell;
use std::collections::VecDeque;

use gear::{blind_hero, give, give_worn, monster, of_species, said};
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::items::OBJCLASSES;
use nethacked_data::mondata::{is_animal, mindless, nohands};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{objclass, ItemKindId as K, MonsterSpeciesId as Pm, ObjIdx, Prop, WornMask};
use nethacked_sim::monmove::lined::{
    M_SEEN_ACID, M_SEEN_COLD, M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR, M_SEEN_REFL, M_SEEN_SLEEP,
};
use nethacked_sim::oracle::{CallArgs, CallOutcome, CallRet, Draw};
use nethacked_sim::{Buc, Coord, SimulationWorld, Tile};
use nethacked_types::{BranchId, DoorState, TrapRecord, TrapType};
use pack_hero::{carry_spe, hero, new_object};

/// Every trace with a call of C `find_defensive`.
const DEFENSIVE: [&str; 5] = [
    "muse-heal",
    "muse-dig",
    "muse-tele",
    "muse-bugle",
    "muse-slime",
];

thread_local! {
    /// The `has_defense=` of the `find_defensive` before each call of
    /// `use_defensive` of the trace replayed, in order.
    static CHOSEN: RefCell<VecDeque<i32>> = const { RefCell::new(VecDeque::new()) };
}

/// The `has_defense=` that C's `find_defensive` chose before each
/// `use_defensive` of `trace`.
fn chosen_before_use(trace: &str) -> VecDeque<i32> {
    let path = format!(
        "{}/../../tests/oracle/traces/{trace}.trace",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut last = 0;
    let mut chosen = VecDeque::new();
    for line in text.lines() {
        if line.starts_with("ret find_defensive ") {
            let field = line.split(' ').find_map(|f| f.strip_prefix("has_defense="));
            last = field.and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if line.starts_with("call use_defensive ") {
            chosen.push_back(last);
        }
    }
    chosen
}

/// The `o_id` of what the monster chose to use, 0 for nothing.
fn chosen_id(w: &SimulationWorld) -> i64 {
    let obj = w.attack.muse.defensive;
    obj.map_or(0, |id| i64::from(w.arena.items[id].obj.o_id))
}

/// The item of the monster's with `o_id`.
fn item_of(w: &SimulationWorld, mon: ActorId, o_id: i64) -> Option<nethacked_arena::ItemId> {
    let pack = w.minvent(mon).into_iter();
    pack.into_iter()
        .find(|id| i64::from(w.arena.items[*id].obj.o_id) == o_id)
}

fn find_defensive(w: &mut SimulationWorld, args: &CallArgs) -> CallOutcome {
    let mon = args.mon.expect("find_defensive of a monster");
    let found = w.find_defensive(mon, args.flag("tryescape"));
    let mut out = CallOutcome::new(CallRet::Int(i64::from(found)), Vec::new());
    out.results.insert("defensive".into(), chosen_id(w));
    out.results
        .insert("has_defense".into(), i64::from(w.attack.muse.has_defense));
    out
}

fn use_defensive(w: &mut SimulationWorld, args: &CallArgs) -> CallOutcome {
    let mon = args.mon.expect("use_defensive of a monster");
    let o_id = args.ret_int("defensive").unwrap_or(0);
    w.attack.muse.defensive = item_of(w, mon, o_id);
    w.attack.muse.has_defense = CHOSEN.with(|c| c.borrow_mut().pop_front()).unwrap_or(0);
    let mut events = Vec::new();
    let r = w.use_defensive(mon, &mut events);
    let mut out = CallOutcome::new(CallRet::Int(i64::from(r)), events);
    out.results.insert("defensive".into(), o_id);
    out
}

#[test]
fn every_recorded_find_defensive_agrees() {
    let r = replay::replay_with("find_defensive", &DEFENSIVE, find_defensive);
    r.agrees_but_for(&[]);
}

#[test]
fn every_recorded_use_defensive_agrees() {
    let traces = ["muse-heal", "muse-dig", "muse-tele", "muse-bugle"];
    for trace in traces {
        CHOSEN.with(|c| *c.borrow_mut() = chosen_before_use(trace));
        let r = replay::replay_with("use_defensive", &[trace], use_defensive);
        r.agrees_but_for(&[]);
    }
}

/// Every trace with a call of C `find_offensive`.
const OFFENSIVE: [&str; 5] = [
    "muse-strike",
    "muse-sleep",
    "muse-potion",
    "muse-earth",
    "muse-earth-helm",
];

/// What other lanes fill: the boulders a scroll of earth drops (M7).
const OFFENSE_STUBS: [&str; 2] = ["drop_boulder_on_monster", "drop_boulder_on_player"];

/// C's `MUSE_*` of an offensive item (muse.c:1272-1289): the trace keeps
/// the item, and each kind has one.
fn offense_of(kind: Option<K>) -> i32 {
    match kind {
        Some(K::WAN_DEATH) => 1,
        Some(K::WAN_SLEEP) => 2,
        Some(K::WAN_FIRE) => 3,
        Some(K::WAN_COLD) => 4,
        Some(K::WAN_LIGHTNING) => 5,
        Some(K::WAN_MAGIC_MISSILE) => 6,
        Some(K::WAN_STRIKING) => 7,
        Some(K::POT_PARALYSIS) => 9,
        Some(K::POT_BLINDNESS) => 10,
        Some(K::POT_CONFUSION) => 11,
        Some(K::FROST_HORN) => 12,
        Some(K::FIRE_HORN) => 13,
        Some(K::POT_ACID) => 14,
        Some(K::WAN_TELEPORTATION) => 15,
        Some(K::POT_SLEEPING) => 16,
        Some(K::SCR_EARTH) => 17,
        Some(K::EXPENSIVE_CAMERA) => 18,
        Some(K::WAN_UNDEAD_TURNING) => 20,
        _ => 0,
    }
}

fn find_offensive(w: &mut SimulationWorld, args: &CallArgs) -> CallOutcome {
    let mon = args.mon.expect("find_offensive of a monster");
    let found = w.find_offensive(mon);
    let mut out = CallOutcome::new(CallRet::Int(i64::from(found)), Vec::new());
    let obj = w.attack.muse.offensive;
    let o_id = obj.map_or(0, |id| i64::from(w.arena.items[id].obj.o_id));
    out.results.insert("offensive".into(), o_id);
    out
}

thread_local! {
    /// The kinds the hero learnt in the calls of the trace replayed before
    /// this one: its state lines do not carry what she knows.
    static LEARNT: RefCell<Vec<K>> = const { RefCell::new(Vec::new()) };
}

fn use_offensive(w: &mut SimulationWorld, args: &CallArgs) -> CallOutcome {
    let mon = args.mon.expect("use_offensive of a monster");
    let o_id = args.ret_int("offensive").unwrap_or(0);
    let obj = item_of(w, mon, o_id);
    w.attack.muse.offensive = obj;
    let kind = w.otyp(obj);
    w.attack.muse.has_offense = offense_of(kind);
    for k in LEARNT.with(|l| l.borrow().clone()) {
        w.discover_object(k, true, true, false);
    }
    let mut events = Vec::new();
    let r = w.use_offensive(mon, &mut events);
    if let Some(k) = kind.filter(|k| w.oc_name_known(*k)) {
        LEARNT.with(|l| l.borrow_mut().push(k));
    }
    let mut out = CallOutcome::new(CallRet::Int(i64::from(r)), events);
    out.results.insert("offensive".into(), o_id);
    out
}

#[test]
fn every_recorded_find_offensive_agrees() {
    let r = replay::replay_with("find_offensive", &OFFENSIVE, find_offensive);
    r.agrees_but_for(&OFFENSE_STUBS);
}

/// Every `use_offensive` agrees, enters a stub of another card, or throws
/// a potion that hits the hero: M1's `m_throw` has no `potionhit` (M7), whose
/// first draw is `bottlename`'s.
#[test]
fn every_recorded_use_offensive_agrees() {
    for trace in OFFENSIVE {
        LEARNT.with(|l| l.borrow_mut().clear());
        let r = replay::replay_with("use_offensive", &[trace], use_offensive);
        let potionhit = |d: &String| d.contains("C: rn2([7])=1 at bottlename potion.c");
        assert!(r.differed.iter().all(potionhit), "{:?}", r.differed);
        let held = r.held_back.keys();
        assert!(held
            .into_iter()
            .all(|s| OFFENSE_STUBS.contains(&s.as_str())));
    }
}

// The world tests: a hostile hill orc on (12, 5), two squares east of the
// hero, who knows where she is.

/// C's `MUSE_*` the tests name (muse.c:308-327).
const SCR_TELEPORTATION: i32 = 1;
const POT_HEALING: i32 = 3;
const POT_EXTRA_HEALING: i32 = 4;
const WAN_DIGGING: i32 = 5;
const TELEPORT_TRAP: i32 = 7;
const UPSTAIRS: i32 = 8;
const DOWNSTAIRS: i32 = 9;
const WAN_CREATE_MONSTER: i32 = 10;
const SCR_CREATE_MONSTER: i32 = 11;
const SSTAIRS: i32 = 14;
const WAN_TELEPORTATION: i32 = 15;
const BUGLE: i32 = 16;
const UNICORN_HORN: i32 = 17;
const POT_FULL_HEALING: i32 = 18;
const LIZARD_CORPSE: i32 = 19;
const WAN_UNDEAD_TURNING: i32 = 20;

/// `name` on `x`, 5, who takes the hero to be where she is.
fn foe(w: &mut SimulationWorld, name: &str, x: usize) -> ActorId {
    let mon = monster(w, name, x);
    let m = &mut w.arena.actors[mon].mon;
    (m.mux, m.muy) = (10, 5);
    mon
}

/// `name` north of the orc, out of the hero's reach.
fn north(w: &mut SimulationWorld, name: &str) -> ActorId {
    let at = Coord::new_unchecked(12, 4);
    let mon = w.spawn_monster_by_name(name, at).expect(name);
    assert_eq!(w.arena.actors[mon].coord, at);
    w.arena.actors[mon].is_peaceful = false;
    mon
}

fn orc(w: &mut SimulationWorld) -> ActorId {
    foe(w, "hill orc", 12)
}

/// It has 3 hit points of 30.
fn wound(w: &mut SimulationWorld, mon: ActorId) {
    let m = &mut w.arena.actors[mon];
    (m.hp, m.max_hp) = (3, 30);
}

/// The draws of a call in C's order; an open tape lets the rest run free.
fn draws(w: &mut SimulationWorld, open: bool, list: &[(&str, &[i64], i64)]) {
    let draw = |(func, args, result): &(&str, &[i64], i64)| Draw {
        func: (*func).into(),
        args: args.to_vec(),
        result: *result,
        site: String::new(),
    };
    let tape = list.iter().map(draw).collect();
    if open {
        w.attach_open_tape(tape);
    } else {
        w.attach_tape(tape);
    }
}

/// What `find_defensive` chose: C's `has_defense` and `defensive`.
fn chosen(w: &mut SimulationWorld, mon: ActorId, tryescape: bool) -> (i32, Option<ItemId>) {
    let found = w.find_defensive(mon, tryescape);
    let muse = &w.attack.muse;
    assert_eq!(found, muse.has_defense != 0);
    (muse.has_defense, muse.defensive)
}

/// `use_defensive` of `how` and `obj`: what it returns and says.
fn use_it(
    w: &mut SimulationWorld,
    mon: ActorId,
    how: i32,
    obj: Option<ItemId>,
) -> (i32, Vec<String>) {
    (w.attack.muse.has_defense, w.attack.muse.defensive) = (how, obj);
    let mut r = 0;
    let lines = said(w, |w, ev| r = w.use_defensive(mon, ev));
    (r, lines)
}

/// Gives `kind` the look `look` in this game.
fn looks_like(w: &mut SimulationWorld, kind: K, look: &str) {
    let all = (0..OBJCLASSES.len() as u16).map(ObjIdx);
    let idx = all
        .into_iter()
        .find(|i| objclass(*i).descr == Some(look))
        .expect(look);
    w.set_oc_descr_idx(kind, idx);
}

fn here(w: &SimulationWorld, mon: ActorId) -> bool {
    w.arena.actors.get(mon).is_some_and(|m| !m.is_dead)
}

fn species(w: &SimulationWorld, mon: ActorId) -> Option<Pm> {
    w.ruleset
        .monster_for_actor(&w.arena.actors[mon])
        .and_then(|d| d.id)
}

fn of_kind(w: &SimulationWorld, pm: Pm) -> usize {
    let defs = w.fmon().into_iter().filter_map(|m| species(w, m));
    defs.into_iter().filter(|id| *id == pm).count()
}

/// A floor from x 1 to 30 on row 5, the hero's room in its middle.
fn hall(w: &mut SimulationWorld) {
    for x in 1..=30 {
        w.level.set_tile(Coord::new_unchecked(x, 5), Tile::Room);
    }
}

#[test]
fn a_wounded_monster_drinks_full_healing_before_extra_before_plain() {
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    let full = give(&mut w, orc, K::POT_FULL_HEALING, Buc::Uncursed, 0);
    give(&mut w, orc, K::POT_EXTRA_HEALING, Buc::Uncursed, 0);
    let plain = give(&mut w, orc, K::POT_HEALING, Buc::Uncursed, 0);
    draws(&mut w, false, &[("rn2", &[3], 1), ("rn2", &[3], 1)]);
    assert_eq!(chosen(&mut w, orc, false), (POT_FULL_HEALING, Some(full)));
    assert_eq!(w.tape_left(), 0);
    // C muse.c:659: one time in three the search stops at what it found
    draws(&mut w, false, &[("rn2", &[3], 0)]);
    assert_eq!(chosen(&mut w, orc, false), (POT_HEALING, Some(plain)));
}

#[test]
fn a_blind_monster_drinks_healing_at_full_health() {
    let mut w = hero();
    let orc = orc(&mut w);
    w.arena.actors[orc].mon.mcansee = false;
    let (hp, max) = (w.arena.actors[orc].hp, w.arena.actors[orc].max_hp);
    assert_eq!(hp, max);
    let potion = give(&mut w, orc, K::POT_HEALING, Buc::Uncursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (POT_HEALING, Some(potion)));
    draws(&mut w, true, &[("d", &[6, 4], 10)]);
    let (r, lines) = use_it(&mut w, orc, POT_HEALING, Some(potion));
    assert_eq!(r, 2);
    assert_eq!(lines.last().unwrap(), "The hill orc looks better.");
    let m = &w.arena.actors[orc];
    assert!(m.mon.mcansee, "healing cures blindness");
    assert_eq!((m.hp, m.max_hp), (max + 1, max + 1));
    assert!(w.minvent(orc).is_empty());
}

#[test]
fn a_peaceful_monster_uses_only_healing() {
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    w.arena.actors[orc].is_peaceful = true;
    give(&mut w, orc, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (0, None));
    let potion = give(&mut w, orc, K::POT_EXTRA_HEALING, Buc::Uncursed, 0);
    assert_eq!(
        chosen(&mut w, orc, false),
        (POT_EXTRA_HEALING, Some(potion))
    );
}

#[test]
fn a_confused_monster_uses_an_uncursed_unicorn_horn_and_skips_a_cursed_one() {
    let mut w = hero();
    let orc = orc(&mut w);
    w.arena.actors[orc].mon.mconf = true;
    let horn = give(&mut w, orc, K::UNICORN_HORN, Buc::Uncursed, 0);
    give(&mut w, orc, K::UNICORN_HORN, Buc::Cursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (UNICORN_HORN, Some(horn)));
    let (r, lines) = use_it(&mut w, orc, UNICORN_HORN, Some(horn));
    assert_eq!(r, 2);
    assert_eq!(
        lines,
        [
            "The hill orc uses a unicorn horn!",
            "The hill orc seems steadier now."
        ]
    );
    assert!(!w.arena.actors[orc].mon.mconf);
    let other = foe(&mut w, "hill orc", 9);
    w.arena.actors[other].mon.mconf = true;
    give(&mut w, other, K::UNICORN_HORN, Buc::Cursed, 0);
    assert_eq!(chosen(&mut w, other, false), (0, None));
}

#[test]
fn a_unicorn_uses_its_own_horn() {
    let mut w = hero();
    let unicorn = foe(&mut w, "white unicorn", 12);
    w.arena.actors[unicorn].mon.mstun = true;
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, unicorn, false), (UNICORN_HORN, None));
    let (r, lines) = use_it(&mut w, unicorn, UNICORN_HORN, None);
    assert_eq!(r, 2);
    let steady = "The white unicorn seems steadier now.";
    assert_eq!(
        lines,
        ["The tip of the white unicorn's horn glows!", steady]
    );
}

#[test]
fn a_monster_runs_for_fleetim_turns_unless_it_is_the_wizard() {
    let mut w = hero();
    let orc = orc(&mut w);
    let m = &mut w.arena.actors[orc];
    (m.hp, m.max_hp) = (10, 30);
    let wand = give(&mut w, orc, K::WAN_DIGGING, Buc::Uncursed, 3);
    use_it(&mut w, orc, WAN_DIGGING, Some(wand));
    // C muse.c:812: 33 - 30 * 10 / 30
    let m = &w.migrating[0].actor; // it fell through its hole
    assert!(m.is_fleeing);
    assert_eq!(m.mon.mfleetim, 23);
    let pack = &w.migrating[0].pack;
    assert_eq!(
        (pack[0], w.arena.items[wand].enchantment),
        (wand, 2),
        "a charge is spent"
    );
    let wizard = foe(&mut w, "hill orc", 9);
    w.arena.actors[wizard].mon.iswiz = true;
    let wand = give(&mut w, wizard, K::WAN_DIGGING, Buc::Uncursed, 3);
    use_it(&mut w, wizard, WAN_DIGGING, Some(wand));
    assert!(!w.migrating[0].actor.is_fleeing);
}

#[test]
fn a_cursed_wand_backfires_one_time_in_a_hundred() {
    let mut w = hero();
    let orc = orc(&mut w);
    let m = &mut w.arena.actors[orc];
    (m.hp, m.max_hp) = (30, 30);
    let wand = give(&mut w, orc, K::WAN_DIGGING, Buc::Cursed, 4);
    draws(&mut w, false, &[("rn2", &[100], 1)]);
    assert_eq!(w.precheck(orc, wand, &mut Vec::new()), 0);
    assert!(w.arena.items.get(wand).is_some());
    draws(&mut w, false, &[("rn2", &[100], 0), ("d", &[6, 6], 20)]);
    let mut r = -1;
    let lines = said(&mut w, |w, ev| r = w.precheck(orc, wand, ev));
    assert_eq!(r, 0);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("The hill orc zaps "), "{lines:?}");
    assert!(
        lines[0].ends_with(" wand, which suddenly explodes!"),
        "{lines:?}"
    );
    assert_eq!(w.arena.actors[orc].hp, 10);
    assert!(w.minvent(orc).is_empty());
    let wand = give(&mut w, orc, K::WAN_DIGGING, Buc::Cursed, 4);
    draws(&mut w, true, &[("rn2", &[100], 0), ("d", &[6, 6], 20)]);
    assert_eq!(w.precheck(orc, wand, &mut Vec::new()), 1);
    assert!(!here(&w, orc));
}

#[test]
fn a_milky_potion_may_free_a_ghost() {
    let mut w = hero();
    let orc = orc(&mut w);
    // typed: muse.c:72 objdescr_is(obj, "milky")
    looks_like(&mut w, K::POT_HEALING, "milky");
    let potion = give(&mut w, orc, K::POT_HEALING, Buc::Uncursed, 0);
    draws(&mut w, false, &[("rn2", &[13], 1)]);
    assert_eq!(w.precheck(orc, potion, &mut Vec::new()), 0);
    draws(&mut w, true, &[("rn2", &[13], 0)]);
    let mut r = 0;
    let lines = said(&mut w, |w, ev| r = w.precheck(orc, potion, ev));
    assert_eq!(r, 2);
    assert_eq!(lines[0], "The hill orc drinks a milky potion!");
    assert_eq!(
        lines[1],
        "As the hill orc opens the bottle, an enormous ghost emerges!"
    );
    assert_eq!(
        lines[2],
        "The hill orc is frightened to death, and unable to move."
    );
    assert_eq!(of_kind(&w, Pm::GHOST), 1);
    assert!(!w.arena.actors[orc].mon.mcanmove);
    assert!(w.minvent(orc).is_empty());
}

#[test]
fn a_smoky_potion_may_free_a_djinni() {
    let mut w = hero();
    let orc = orc(&mut w);
    // typed: muse.c:99 objdescr_is(obj, "smoky")
    looks_like(&mut w, K::POT_HEALING, "smoky");
    let potion = give(&mut w, orc, K::POT_HEALING, Buc::Uncursed, 0);
    draws(&mut w, true, &[("rn2", &[13], 0)]);
    let mut r = 0;
    let lines = said(&mut w, |w, ev| r = w.precheck(orc, potion, ev));
    assert_eq!(r, 2);
    assert_eq!(
        lines[1..3],
        [
            "In a cloud of smoke, a djinni emerges!",
            "The djinni speaks."
        ]
    );
    let djinni = w
        .fmon()
        .into_iter()
        .find(|m| species(&w, *m) == Some(Pm::DJINNI));
    match lines[3].as_str() {
        "\"You freed me!\"" => assert!(djinni.is_some_and(|d| w.arena.actors[d].is_peaceful)),
        "\"It is about time.\"" => {
            assert_eq!(lines[4], "The djinni vanishes.");
            assert!(djinni.is_none_or(|d| !here(&w, d)));
        }
        other => panic!("{other}"),
    }
}

#[test]
fn a_scroll_of_teleportation_is_read_and_gone() {
    let mut w = hero();
    let orc = orc(&mut w);
    let scroll = give(&mut w, orc, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    let (r, lines) = use_it(&mut w, orc, SCR_TELEPORTATION, Some(scroll));
    assert_eq!(r, 2);
    assert!(
        lines[0].starts_with("The hill orc reads a scroll labeled "),
        "{lines:?}"
    );
    assert!(w.arena.items.get(scroll).is_none(), "C obfree");
    assert!(w.minvent(orc).is_empty());
    assert!(w.oc_name_known(K::SCR_TELEPORTATION));
}

#[test]
fn a_confused_monster_that_reads_teleportation_changes_level_or_shudders() {
    let mut w = hero();
    let orc = orc(&mut w);
    w.arena.actors[orc].mon.mconf = true;
    let scroll = give(&mut w, orc, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    draws(&mut w, false, &[("rn2", &[5], 0)]);
    let (_, lines) = use_it(&mut w, orc, SCR_TELEPORTATION, Some(scroll));
    let words = "Being confused, the hill orc mispronounces the magic words...";
    assert_eq!(lines[1..], [words, "The hill orc shudders for a moment."]);
    give(&mut w, orc, K::AMULET_OF_YENDOR, Buc::Uncursed, 0);
    let scroll2 = give(&mut w, orc, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    draws(&mut w, false, &[("rn2", &[5], 1), ("rn2", &[3], 0)]);
    let (_, lines) = use_it(&mut w, orc, SCR_TELEPORTATION, Some(scroll2));
    assert_eq!(
        lines.last().unwrap(),
        "The hill orc seems very disoriented for a moment."
    );
    let other = foe(&mut w, "hill orc", 9);
    w.arena.actors[other].mon.mconf = true;
    let scroll = give(&mut w, other, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    // C teleport.c random_teleport_level: 1 + rn2(3), past the current level
    draws(&mut w, false, &[("rn2", &[5], 1), ("rn2", &[3], 0)]);
    use_it(&mut w, other, SCR_TELEPORTATION, Some(scroll));
    assert!(w.arena.actors.get(other).is_none());
    assert_eq!(w.migrating[0].mux, BranchId::DungeonsOfDoom);
    assert_eq!(w.migrating[0].muy, 2);
}

#[test]
fn a_scroll_of_teleportation_that_wastes_itself_is_not_called() {
    let mut w = hero();
    blind_hero(&mut w);
    w.set_itimeout(Prop::Deaf, 10);
    let orc = orc(&mut w);
    let scroll = give(&mut w, orc, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    let (_, lines) = use_it(&mut w, orc, SCR_TELEPORTATION, Some(scroll));
    assert_eq!(lines, Vec::<String>::new());
    assert!(w.pending.is_none(), "nothing told, nothing to call");
    w.set_itimeout(Prop::Deaf, 0);
    let other = foe(&mut w, "hill orc", 9);
    let scroll = give(&mut w, other, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    let (_, lines) = use_it(&mut w, other, SCR_TELEPORTATION, Some(scroll));
    assert!(lines[0].starts_with("You hear "), "{lines:?}");
    assert!(w.pending.is_some(), "C trycall");
}

#[test]
fn a_monster_with_the_amulet_zaps_teleportation_at_the_hero() {
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    give(&mut w, orc, K::AMULET_OF_YENDOR, Buc::Uncursed, 0);
    let wand = give(&mut w, orc, K::WAN_TELEPORTATION, Buc::Uncursed, 3);
    draws(&mut w, false, &[("rn2", &[3], 1)]);
    assert_eq!(chosen(&mut w, orc, false), (WAN_TELEPORTATION, Some(wand)));
    draws(&mut w, true, &[("rn2", &[8], 0)]);
    let (r, lines) = use_it(&mut w, orc, WAN_TELEPORTATION, Some(wand));
    assert_eq!(r, 2);
    assert!(lines[0].starts_with("The hill orc zaps "), "{lines:?}");
    assert!(
        w.oc_name_known(K::WAN_TELEPORTATION),
        "the hero was teleported"
    );
    assert!(!w.attack.m_using);
}

/// Where a wand of undead turning the orc on (20, 5) zaps with range 6
/// stops, with a gnome on (18, 5) or not.
fn undead_turning_stops(gnome: bool) -> Option<Coord> {
    let mut w = hero();
    hall(&mut w);
    let orc = foe(&mut w, "hill orc", 20);
    if gnome {
        foe(&mut w, "gnome", 18);
    }
    let wand = give(&mut w, orc, K::WAN_UNDEAD_TURNING, Buc::Uncursed, 3);
    draws(&mut w, true, &[("rn2", &[8], 0)]);
    use_it(&mut w, orc, WAN_UNDEAD_TURNING, Some(wand));
    w.attack.bhitpos
}

#[test]
fn mbhit_loses_three_squares_for_each_creature_it_hits() {
    assert_eq!(
        undead_turning_stops(false),
        Some(Coord::new_unchecked(14, 5))
    );
    assert_eq!(
        undead_turning_stops(true),
        Some(Coord::new_unchecked(17, 5))
    );
}

#[test]
fn mbhit_stops_at_a_closed_door() {
    let mut w = hero();
    hall(&mut w);
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(Coord::new_unchecked(16, 5), door);
    let orc = foe(&mut w, "hill orc", 20);
    let wand = give(&mut w, orc, K::WAN_UNDEAD_TURNING, Buc::Uncursed, 3);
    draws(&mut w, true, &[("rn2", &[8], 7)]);
    use_it(&mut w, orc, WAN_UNDEAD_TURNING, Some(wand));
    assert_eq!(w.attack.bhitpos, Some(Coord::new_unchecked(17, 5)));
}

/// The hero's hit points after the orc's wand of striking flies at her with
/// `roll` on C's `rnd(20)`.
fn struck(roll: i64, practiced: bool) -> (u32, u32, Vec<String>) {
    let mut w = hero();
    let orc = orc(&mut w);
    w.arena.actors[orc].mon.mwandexp = practiced;
    let wand = give(&mut w, orc, K::WAN_STRIKING, Buc::Uncursed, 3);
    let before = w.arena.actors[w.player_id].hp;
    let rolls: &[(&str, &[i64], i64)] =
        &[("rn2", &[8], 0), ("rnd", &[20], roll), ("d", &[2, 12], 10)];
    draws(&mut w, true, rolls);
    let (_, lines) = attack_with(&mut w, orc, code(K::WAN_STRIKING), Some(wand));
    (before, w.arena.actors[w.player_id].hp, lines)
}

#[test]
fn a_wand_of_striking_hits_the_hero_on_c_rolls() {
    let uac = i64::from(hero().arena.actors[hero().player_id].ac);
    // C muse.c:1618: rnd(20) < 10 + u.uac
    let (before, after, lines) = struck(9 + uac, true);
    assert_eq!(after, before - 10);
    assert_eq!(lines[1], "The wand hits you!");
    let (before, after, lines) = struck(10 + uac, true);
    assert_eq!(after, before);
    assert_eq!(lines[1], "The wand misses you.");
    // a monster that has not zapped a wand before misses
    let (before, after, _) = struck(1, false);
    assert_eq!(after, before);
}

#[test]
fn a_soldier_plays_a_bugle_next_to_a_sleeping_soldier() {
    let mut w = hero();
    let soldier = foe(&mut w, "soldier", 12);
    wound(&mut w, soldier);
    let sleeper = north(&mut w, "soldier");
    w.arena.actors[sleeper].mon.msleeping = true;
    let bugle = give(&mut w, soldier, K::BUGLE, Buc::Uncursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, soldier, false), (BUGLE, Some(bugle)));
    let (r, lines) = use_it(&mut w, soldier, BUGLE, Some(bugle));
    assert_eq!(r, 2);
    let ready = "The soldier is now ready for battle!";
    assert_eq!(lines, ["The soldier plays a bugle!", ready, ready]);
    assert!(!w.arena.actors[sleeper].mon.msleeping);
}

/// The orc, wounded, on stairs going `up` at `depth` of the Dungeons.
fn on_stairs(w: &mut SimulationWorld, up: bool, depth: usize) -> ActorId {
    w.depth = depth;
    let orc = orc(w);
    wound(w, orc);
    let way = Coord::new_unchecked(12, 5);
    support_made::stairs_at(w, way, up);
    orc
}

#[test]
fn a_monster_on_the_stairs_escapes_by_them() {
    let mut w = hero();
    let orc = on_stairs(&mut w, false, 1);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (DOWNSTAIRS, None));
    let (r, lines) = use_it(&mut w, orc, DOWNSTAIRS, None);
    assert_eq!(
        (r, lines),
        (2, vec!["The hill orc escapes downstairs!".to_string()])
    );
    assert!(w.arena.actors.get(orc).is_none());
    assert_eq!(
        (w.migrating[0].mux, w.migrating[0].muy),
        (BranchId::DungeonsOfDoom, 2)
    );
    let mut w = hero();
    let orc = on_stairs(&mut w, true, 2);
    assert_eq!(chosen(&mut w, orc, false), (UPSTAIRS, None));
    let (_, lines) = use_it(&mut w, orc, UPSTAIRS, None);
    assert_eq!(lines, ["The hill orc escapes upstairs!"]);
    assert_eq!(w.migrating[0].muy, 1);
}

#[test]
fn a_monster_on_the_first_levels_upstairs_escapes_the_dungeon() {
    let mut w = hero();
    let orc = on_stairs(&mut w, true, 1);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (SSTAIRS, None));
    let (r, lines) = use_it(&mut w, orc, SSTAIRS, None);
    assert_eq!(
        (r, lines),
        (2, vec!["The hill orc escapes the dungeon!".to_string()])
    );
    assert!(!here(&w, orc));
    assert!(w.migrating.is_empty());
}

#[test]
fn a_monster_with_the_amulet_does_not_escape_the_dungeon() {
    let mut w = hero();
    let orc = on_stairs(&mut w, true, 1);
    give(&mut w, orc, K::AMULET_OF_YENDOR, Buc::Uncursed, 0);
    assert_eq!(chosen(&mut w, orc, false), (SSTAIRS, None));
    let (r, lines) = use_it(&mut w, orc, SSTAIRS, None);
    assert_eq!((r, lines), (0, Vec::<String>::new()));
    assert!(here(&w, orc));
    assert!(w.arena.actors[orc].is_fleeing, "it ran all the same");
}

#[test]
fn pestilence_drinks_sickness_as_healing() {
    let mut w = hero();
    let pest = foe(&mut w, "Pestilence", 12);
    wound(&mut w, pest);
    give(&mut w, pest, K::POT_HEALING, Buc::Uncursed, 0);
    assert_eq!(
        chosen(&mut w, pest, false),
        (0, None),
        "Pestilence won't drink healing"
    );
    let potion = give(&mut w, pest, K::POT_SICKNESS, Buc::Uncursed, 0);
    draws(&mut w, false, &[("rn2", &[3], 1)]);
    assert_eq!(
        chosen(&mut w, pest, false),
        (POT_FULL_HEALING, Some(potion))
    );
    draws(&mut w, true, &[]);
    let (r, lines) = use_it(&mut w, pest, POT_FULL_HEALING, Some(potion));
    assert_eq!(r, 2);
    assert_eq!(lines.last().unwrap(), "Pestilence looks completely healed.");
    let m = &w.arena.actors[pest];
    assert_eq!(m.hp, m.max_hp);
    assert!(w.oc_name_known(K::POT_SICKNESS));
}

#[test]
fn the_scroll_of_create_monster_makes_thirteen_when_cursed() {
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    let scroll = give(&mut w, orc, K::SCR_CREATE_MONSTER, Buc::Cursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(
        chosen(&mut w, orc, false),
        (SCR_CREATE_MONSTER, Some(scroll))
    );
    let before = w.fmon().len();
    draws(&mut w, true, &[("rn2", &[73], 1)]);
    let (r, _) = use_it(&mut w, orc, SCR_CREATE_MONSTER, Some(scroll));
    assert_eq!(r, 2);
    // a random monster may bring its group
    assert!(w.fmon().len() >= before + 13);
    assert!(w.minvent(orc).is_empty());
    // a confused reader makes acid blobs, alone
    let mut w = hero();
    let reader = foe(&mut w, "hill orc", 12);
    w.arena.actors[reader].mon.mconf = true;
    let scroll = give(&mut w, reader, K::SCR_CREATE_MONSTER, Buc::Uncursed, 0);
    draws(&mut w, true, &[("rn2", &[73], 1)]);
    use_it(&mut w, reader, SCR_CREATE_MONSTER, Some(scroll));
    assert_eq!(of_kind(&w, Pm::ACID_BLOB), 13);
}

#[test]
fn a_wand_of_digging_on_stairs_is_ineffective() {
    let mut w = hero();
    let orc = on_stairs(&mut w, false, 1);
    let wand = give(&mut w, orc, K::WAN_DIGGING, Buc::Uncursed, 3);
    let (r, lines) = use_it(&mut w, orc, WAN_DIGGING, Some(wand));
    assert_eq!(r, 2);
    assert!(lines[0].starts_with("The hill orc zaps "), "{lines:?}");
    assert_eq!(lines[1], "The digging ray is ineffective.");
    assert!(here(&w, orc));
    assert!(w.oc_name_known(K::WAN_DIGGING));
}

#[test]
fn an_unseen_monster_zapping_is_heard_nearby_or_far() {
    let mut w = hero();
    blind_hero(&mut w);
    let orc = orc(&mut w);
    let wand = give(&mut w, orc, K::WAN_DIGGING, Buc::Uncursed, 3);
    let (_, lines) = use_it(&mut w, orc, WAN_DIGGING, Some(wand));
    // C muse.c:962: she does not see the hole it leaves by
    let crash = "You hear something crash through the floor.";
    assert_eq!(lines, ["You hear a nearby zap.", crash]);
    assert!(!here(&w, orc));
    let far = Coord::new_unchecked(25, 5);
    w.level.set_tile(far, Tile::Room);
    let other = foe(&mut w, "hill orc", 25);
    let wand = give(&mut w, other, K::WAN_DIGGING, Buc::Uncursed, 3);
    let (_, lines) = use_it(&mut w, other, WAN_DIGGING, Some(wand));
    assert_eq!(lines, ["You hear a distant zap.", crash]);
}

// The lines of find_defensive no trace reaches (tests/oracle/coverage.tsv).

#[test]
fn in_fort_ludios_a_monster_by_another_does_not_flee() {
    // C muse.c:458-460
    let mut w = hero();
    w.current_branch = BranchId::FortLudios;
    let orc = orc(&mut w);
    let potion = give(&mut w, orc, K::POT_HEALING, Buc::Uncursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, true), (POT_HEALING, Some(potion)));
    north(&mut w, "gnome");
    assert_eq!(chosen(&mut w, orc, true), (0, None));
}

#[test]
fn a_monster_that_swallowed_the_hero_uses_nothing() {
    // C muse.c:461-462
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    give(&mut w, orc, K::POT_HEALING, Buc::Uncursed, 0);
    (w.plight.uswallow, w.plight.ustuck) = (true, Some(orc));
    assert_eq!(chosen(&mut w, orc, false), (0, None));
}

#[test]
fn a_confused_monster_eats_a_lizard_or_opens_a_lizard_tin_two_times_in_three() {
    // C muse.c:489-508
    let mut w = hero();
    let orc = orc(&mut w);
    w.arena.actors[orc].mon.mconf = true;
    let tin = give(&mut w, orc, K::TIN, Buc::Uncursed, 0);
    of_species(&mut w, tin, "LIZARD");
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (0, None), "no tin opener");
    give(&mut w, orc, K::TIN_OPENER, Buc::Uncursed, 0);
    draws(&mut w, false, &[("rn2", &[3], 1)]);
    assert_eq!(chosen(&mut w, orc, false), (LIZARD_CORPSE, Some(tin)));
    draws(&mut w, false, &[("rn2", &[3], 0)]);
    assert_eq!(chosen(&mut w, orc, false), (0, None));
    let corpse = give(&mut w, orc, K::CORPSE, Buc::Uncursed, 0);
    of_species(&mut w, corpse, "LIZARD");
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (LIZARD_CORPSE, Some(corpse)));
}

#[test]
fn a_wand_of_undead_turning_answers_a_cockatrice_corpse() {
    // C muse.c:527-540
    let mut w = hero();
    let corpse = carry_spe(&mut w, K::CORPSE, Buc::Uncursed, 0);
    of_species(&mut w, corpse, "COCKATRICE");
    w.setworn(Some(corpse), WornMask::W_WEP);
    let orc = orc(&mut w);
    let wand = give(&mut w, orc, K::WAN_UNDEAD_TURNING, Buc::Uncursed, 3);
    assert_eq!(chosen(&mut w, orc, false), (WAN_UNDEAD_TURNING, Some(wand)));
    w.arena.items[wand].enchantment = 0;
    assert_eq!(chosen(&mut w, orc, false), (0, None));
}

#[test]
fn a_trapped_monster_does_not_take_the_stairs() {
    // C muse.c:558-559
    let mut w = hero();
    let orc = on_stairs(&mut w, false, 1);
    w.arena.actors[orc].mon.mtrapped = true;
    assert_eq!(chosen(&mut w, orc, false), (0, None));
}

#[test]
fn a_monster_next_to_a_teleportation_trap_jumps_onto_it() {
    // C muse.c:626-630
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    let at = Coord::new_unchecked(12, 4);
    let trap = TrapRecord::new(TrapType::Teleport, at);
    w.level.traps.insert(at, trap);
    draws(&mut w, false, &[]);
    assert_eq!(chosen(&mut w, orc, false), (TELEPORT_TRAP, None));
    assert_eq!((w.attack.trapx, w.attack.trapy), (12, 4));
    // mintrap: the trap takes it to another square
    draws(&mut w, false, &[("rnd", &[79], 10), ("rn2", &[21], 4)]);
    let (r, lines) = use_it(&mut w, orc, TELEPORT_TRAP, None);
    assert_eq!(
        (r, lines),
        (
            2,
            vec![
                "The hill orc jumps onto a teleportation trap!".to_string(),
                "The hill orc seems disoriented.".to_string(),
            ]
        )
    );
    assert_eq!(w.arena.actors[orc].coord, Coord::new_unchecked(10, 4));
    assert!(w.level.traps[&at].tseen);
}

/// What the wounded orc with a wand of digging on a trap of `kind` finds.
fn digs_on(kind: TrapType) -> i32 {
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    let at = Coord::new_unchecked(12, 5);
    let trap = TrapRecord {
        tseen: true,
        ..TrapRecord::new(kind, at)
    };
    w.level.traps.insert(at, trap);
    give(&mut w, orc, K::WAN_DIGGING, Buc::Uncursed, 3);
    chosen(&mut w, orc, false).0
}

#[test]
fn a_monster_on_a_web_or_pit_may_dig_but_not_on_another_trap() {
    // C muse.c:649-652
    assert_eq!(digs_on(TrapType::Web), WAN_DIGGING);
    assert_eq!(digs_on(TrapType::Pit), WAN_DIGGING);
    assert_eq!(digs_on(TrapType::RockFall), 0);
}

#[test]
fn a_wand_of_digging_ends_the_search() {
    // C muse.c:663-664: a wand of teleportation after it is not looked at
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    give(&mut w, orc, K::WAN_TELEPORTATION, Buc::Uncursed, 3);
    let wand = give(&mut w, orc, K::WAN_DIGGING, Buc::Uncursed, 3);
    draws(&mut w, false, &[("rn2", &[3], 1)]);
    assert_eq!(chosen(&mut w, orc, false), (WAN_DIGGING, Some(wand)));
}

#[test]
fn a_wand_of_create_monster_makes_one() {
    // C muse.c:720-723
    let mut w = hero();
    let orc = orc(&mut w);
    wound(&mut w, orc);
    let wand = give(&mut w, orc, K::WAN_CREATE_MONSTER, Buc::Uncursed, 2);
    assert_eq!(chosen(&mut w, orc, false), (WAN_CREATE_MONSTER, Some(wand)));
    let before = w.fmon().len();
    let (r, lines) = use_it(&mut w, orc, WAN_CREATE_MONSTER, Some(wand));
    assert_eq!(r, 2);
    assert!(lines[0].starts_with("The hill orc zaps "), "{lines:?}");
    assert!(w.fmon().len() > before);
    assert_eq!(w.arena.items[wand].enchantment, 1);
}

#[test]
fn pestilence_zaps_create_monster() {
    // C muse.c:735-739
    let mut w = hero();
    let pest = foe(&mut w, "Pestilence", 12);
    wound(&mut w, pest);
    let wand = give(&mut w, pest, K::WAN_CREATE_MONSTER, Buc::Uncursed, 2);
    assert_eq!(
        chosen(&mut w, pest, false),
        (WAN_CREATE_MONSTER, Some(wand))
    );
}

// U2: the items a monster attacks with (find_offensive, use_offensive).

/// What `find_offensive` chose: C's `has_offense` and `offensive`.
fn offense(w: &mut SimulationWorld, mon: ActorId) -> (i32, Option<ItemId>) {
    let found = w.find_offensive(mon);
    let muse = &w.attack.muse;
    assert_eq!(found, muse.has_offense != 0);
    (muse.has_offense, muse.offensive)
}

/// C's `MUSE_` number of an offensive `kind`.
fn code(kind: K) -> i32 {
    offense_of(Some(kind))
}

/// `use_offensive` of `how` and `obj`: what it returns and says.
fn attack_with(
    w: &mut SimulationWorld,
    mon: ActorId,
    how: i32,
    obj: Option<ItemId>,
) -> (i32, Vec<String>) {
    (w.attack.muse.has_offense, w.attack.muse.offensive) = (how, obj);
    let mut r = 0;
    let lines = said(w, |w, ev| r = w.use_offensive(mon, ev));
    (r, lines)
}

/// A hill orc on `x`, 5 with `kind` of `spe`, after `setup`: whether it
/// chooses that item; when not, it chooses nothing.
fn picks(x: usize, kind: K, spe: i8, setup: impl FnOnce(&mut SimulationWorld, ActorId)) -> bool {
    let mut w = hero();
    let orc = foe(&mut w, "hill orc", x);
    let obj = give(&mut w, orc, kind, Buc::Uncursed, spe);
    setup(&mut w, orc);
    match offense(&mut w, orc) {
        (0, None) => false,
        got => {
            assert_eq!(got, (code(kind), Some(obj)), "{kind:?}");
            true
        }
    }
}

fn nothing(_: &mut SimulationWorld, _: ActorId) {}

/// It saw the hero resist `seen`.
fn saw(seen: u32) -> impl FnOnce(&mut SimulationWorld, ActorId) {
    move |w, mon| w.arena.actors[mon].mon.seen_resistance = seen
}

/// The hero cannot move (C `gm.multi < 0`).
fn helpless(w: &mut SimulationWorld, _: ActorId) {
    w.hero.afflictions.transient.helpless = 3;
}

/// The draws that follow, and no other.
fn only(
    list: &'static [(&'static str, &'static [i64], i64)],
) -> impl FnOnce(&mut SimulationWorld, ActorId) {
    move |w, _| draws(w, false, list)
}

/// The rays and the resistance that stops each (muse.c:1450-1497).
const RAYS: [(K, u32); 8] = [
    (K::WAN_DEATH, M_SEEN_MAGR),
    (K::WAN_SLEEP, M_SEEN_SLEEP),
    (K::WAN_FIRE, M_SEEN_FIRE),
    (K::FIRE_HORN, M_SEEN_FIRE),
    (K::WAN_COLD, M_SEEN_COLD),
    (K::FROST_HORN, M_SEEN_COLD),
    (K::WAN_LIGHTNING, M_SEEN_ELEC),
    (K::WAN_MAGIC_MISSILE, M_SEEN_MAGR),
];

#[test]
fn a_peaceful_or_handless_monster_finds_nothing() {
    // C muse.c:1428-1430
    assert!(picks(12, K::WAN_STRIKING, 3, nothing));
    let calm = |w: &mut SimulationWorld, orc: ActorId| w.arena.actors[orc].is_peaceful = true;
    assert!(!picks(12, K::WAN_STRIKING, 3, calm));
    // an animal with hands, a mindless one with hands, a handless thinker
    let kinds = [("monkey", 0), ("kobold zombie", 1), ("floating eye", 2)];
    for (name, which) in kinds {
        let mut w = hero();
        let mon = foe(&mut w, name, 12);
        let d = w.ruleset.monster_for_actor(&w.arena.actors[mon]).unwrap();
        let mut is = [is_animal(d), mindless(d), nohands(d)];
        is[which] = !is[which];
        assert_eq!(is, [false; 3], "{name}");
        give(&mut w, mon, K::WAN_STRIKING, Buc::Uncursed, 3);
        assert_eq!(offense(&mut w, mon), (0, None), "{name}");
    }
}

#[test]
fn a_monster_attacks_no_swallowed_hero() {
    // C muse.c:1431-1432
    assert!(!picks(12, K::WAN_STRIKING, 3, |w, _| w.plight.uswallow = true));
}

#[test]
fn a_healer_attacks_only_a_hero_who_wears_something() {
    // C muse.c:1435-1438
    let mut w = hero();
    w.setworn(None, nethacked_sim::ALL_WORN);
    let nurse = foe(&mut w, "nurse", 12);
    let wand = give(&mut w, nurse, K::WAN_STRIKING, Buc::Uncursed, 3);
    assert_eq!(offense(&mut w, nurse), (0, None));
    let helm = carry_spe(&mut w, K::ORCISH_HELM, Buc::Uncursed, 0);
    w.setworn(Some(helm), WornMask::W_ARMH);
    let striking = code(K::WAN_STRIKING);
    assert_eq!(offense(&mut w, nurse), (striking, Some(wand)));
}

#[test]
fn a_monster_out_of_line_finds_nothing() {
    // C muse.c:1440-1441
    for (x, y, lined) in [(11, 3, false), (12, 3, true)] {
        let mut w = hero();
        let at = Coord::new_unchecked(x, y);
        let orc = w.spawn_monster_by_name("hill orc", at).unwrap();
        let m = &mut w.arena.actors[orc];
        m.is_peaceful = false;
        (m.mon.mux, m.mon.muy) = (10, 5);
        let wand = give(&mut w, orc, K::WAN_STRIKING, Buc::Uncursed, 3);
        let chose = offense(&mut w, orc) == (code(K::WAN_STRIKING), Some(wand));
        assert_eq!(chose, lined, "({x}, {y})");
    }
}

#[test]
fn a_monster_that_saw_the_hero_resist_does_not_zap_that_ray() {
    // C muse.c:1450-1497: charged, unresisted
    for (kind, seen) in RAYS {
        assert!(picks(12, kind, 3, nothing), "{kind:?}");
        assert!(!picks(12, kind, 0, nothing), "{kind:?} empty");
        assert!(!picks(12, kind, 3, saw(seen)), "{kind:?} resisted");
    }
}

#[test]
fn a_monster_zaps_sleep_or_hurls_paralysis_only_at_a_hero_who_moves() {
    // C muse.c:1457, 1523: gm.multi >= 0
    assert!(!picks(12, K::WAN_SLEEP, 3, helpless));
    assert!(picks(12, K::POT_PARALYSIS, 0, nothing));
    assert!(!picks(12, K::POT_PARALYSIS, 0, helpless));
}

#[test]
fn a_monster_that_cannot_blow_has_no_use_for_a_horn() {
    // C muse.c:1469, 1481: can_blow; a ghost is silent and breathless
    for kind in [K::FIRE_HORN, K::FROST_HORN, K::WAN_FIRE] {
        let mut w = hero();
        let ghost = foe(&mut w, "ghost", 12);
        let obj = give(&mut w, ghost, kind, Buc::Uncursed, 3);
        let horn = kind != K::WAN_FIRE;
        let want = if horn {
            (0, None)
        } else {
            (code(kind), Some(obj))
        };
        assert_eq!(offense(&mut w, ghost), want, "{kind:?}");
    }
}

#[test]
fn a_monster_next_to_the_hero_ignores_reflection() {
    // C muse.c:1444-1449: next to her, or having seen her reflect, it
    // passes over the rays and takes what does not bounce
    for (kind, _) in RAYS {
        assert!(!picks(11, kind, 3, nothing), "{kind:?}");
        assert!(!picks(12, kind, 3, saw(M_SEEN_REFL)), "{kind:?}");
    }
    assert!(picks(11, K::WAN_STRIKING, 3, nothing));
    assert!(picks(12, K::WAN_STRIKING, 3, saw(M_SEEN_REFL)));
    assert!(!picks(12, K::WAN_STRIKING, 3, saw(M_SEEN_MAGR)));
}

#[test]
fn a_monster_picks_the_last_viable_offensive_item() {
    // C muse.c:1443, 1447: nomore() ends an item's tests at the choice so
    // far, so a later item replaces it only by a test that comes first
    for striking_first in [true, false] {
        let mut w = hero();
        let orc = orc(&mut w);
        let give_one = |w: &mut SimulationWorld, k| give(w, orc, k, Buc::Uncursed, 3);
        let (wand, _) = if striking_first {
            let wand = give_one(&mut w, K::WAN_STRIKING);
            (wand, give_one(&mut w, K::POT_ACID))
        } else {
            let acid = give_one(&mut w, K::POT_ACID);
            (give_one(&mut w, K::WAN_STRIKING), acid)
        };
        let order = w.minvent(orc);
        assert_eq!(
            order[0] == wand,
            !striking_first,
            "the pack's head is the newest"
        );
        assert_eq!(offense(&mut w, orc), (code(K::WAN_STRIKING), Some(wand)));
    }
    // of two alike, the first stays
    let mut w = hero();
    let orc = orc(&mut w);
    give(&mut w, orc, K::POT_ACID, Buc::Uncursed, 0);
    give(&mut w, orc, K::POT_ACID, Buc::Cursed, 0);
    let first = w.minvent(orc)[0];
    assert_eq!(offense(&mut w, orc), (code(K::POT_ACID), Some(first)));
}

#[test]
fn undead_turning_needs_a_corpse_in_line() {
    // C muse.c:1499-1500, m_use_undead_turning: in line from the orc to 3
    // squares past the hero, up to a wall
    let corpse_on = |x: usize, y: usize| {
        move |w: &mut SimulationWorld, _: ActorId| {
            let at = ItemLocation::Floor(Coord::new_unchecked(x, y));
            new_object(w, K::CORPSE, at, Buc::Uncursed, 0);
        }
    };
    assert!(!picks(12, K::WAN_UNDEAD_TURNING, 3, nothing));
    assert!(picks(12, K::WAN_UNDEAD_TURNING, 3, corpse_on(11, 5)));
    assert!(picks(12, K::WAN_UNDEAD_TURNING, 3, corpse_on(8, 5)));
    assert!(!picks(12, K::WAN_UNDEAD_TURNING, 3, corpse_on(11, 4)));
    assert!(!picks(12, K::WAN_UNDEAD_TURNING, 0, corpse_on(11, 5)));
    let carried = |w: &mut SimulationWorld, _: ActorId| {
        carry_spe(w, K::CORPSE, Buc::Uncursed, 0);
    };
    assert!(picks(12, K::WAN_UNDEAD_TURNING, 3, carried));
}

#[test]
fn a_monster_zaps_teleportation_only_when_it_helps_it() {
    // C muse.c:1507-1521
    let hero_at = Coord::new_unchecked(10, 5);
    let pile = |n: usize, kind: K| {
        move |w: &mut SimulationWorld, _: ActorId| {
            for _ in 0..n {
                new_object(w, kind, ItemLocation::Floor(hero_at), Buc::Uncursed, 0);
            }
        }
    };
    let stairs = |w: &mut SimulationWorld, _: ActorId| {
        support_made::stairs_at(w, hero_at, false);
    };
    assert!(!picks(12, K::WAN_TELEPORTATION, 3, nothing));
    assert!(picks(12, K::WAN_TELEPORTATION, 3, stairs));
    assert!(picks(
        12,
        K::WAN_TELEPORTATION,
        3,
        pile(1, K::SCR_SCARE_MONSTER)
    ));
    // the orc would take a dagger; three chains are a pile all the same
    assert!(picks(12, K::WAN_TELEPORTATION, 3, pile(1, K::DAGGER)));
    assert!(picks(12, K::WAN_TELEPORTATION, 3, pile(3, K::IRON_CHAIN)));
    assert!(!picks(12, K::WAN_TELEPORTATION, 3, pile(2, K::IRON_CHAIN)));
    assert!(!picks(12, K::WAN_TELEPORTATION, 0, stairs));
    let control = |w: &mut SimulationWorld, orc| {
        stairs(w, orc);
        w.set_intrinsic(Prop::TeleportControl, FROMOUTSIDE);
    };
    assert!(!picks(12, K::WAN_TELEPORTATION, 3, control));
    // a level without teleportation, unless it does not know
    let no_tele = |knows: bool| {
        move |w: &mut SimulationWorld, orc: ActorId| {
            stairs(w, orc);
            w.level.no_teleport = true;
            w.arena.actors[orc].mon.mtrapseen = if knows { !0 } else { 0 };
        }
    };
    assert!(picks(12, K::WAN_TELEPORTATION, 3, no_tele(false)));
    assert!(!picks(12, K::WAN_TELEPORTATION, 3, no_tele(true)));
}

#[test]
fn hero_behind_chokepoint_reads_the_near_side() {
    // C muse.c hero_behind_chokepoint, mon_has_friends: the squares beside
    // (11, 5), on the orc's side of the hero, and a hostile next to the orc
    let choke = |closed: &'static [(usize, usize)], friend: Option<bool>| {
        picks(12, K::WAN_TELEPORTATION, 3, move |w, _| {
            for &(x, y) in closed {
                w.level.set_tile(Coord::new_unchecked(x, y), Tile::Stone);
            }
            if let Some(peaceful) = friend {
                let other = north(w, "hill orc");
                w.arena.actors[other].is_peaceful = peaceful;
            }
        })
    };
    assert!(choke(&[(11, 4), (11, 6)], Some(false)));
    assert!(!choke(&[(11, 4), (11, 6)], None));
    assert!(!choke(&[(11, 4), (11, 6)], Some(true)));
    assert!(!choke(&[(11, 4)], Some(false)));
    assert!(!choke(&[(9, 4), (9, 6)], Some(false)));
}

#[test]
fn each_potion_is_hurled_under_its_own_test() {
    // C muse.c:1527-1548
    assert!(picks(12, K::POT_BLINDNESS, 0, nothing));
    assert!(picks(12, K::POT_CONFUSION, 0, nothing));
    assert!(picks(12, K::POT_SLEEPING, 0, nothing));
    assert!(!picks(12, K::POT_SLEEPING, 0, saw(M_SEEN_SLEEP)));
    assert!(picks(12, K::POT_ACID, 0, nothing));
    assert!(!picks(12, K::POT_ACID, 0, saw(M_SEEN_ACID)));
    // Medusa's gaze does better than blindness
    let mut w = hero();
    let medusa = foe(&mut w, "Medusa", 12);
    give(&mut w, medusa, K::POT_BLINDNESS, Buc::Uncursed, 0);
    assert_eq!(offense(&mut w, medusa), (0, None));
}

#[test]
fn the_scroll_of_earth_needs_a_hard_head_or_one_in_ten() {
    // C muse.c:1553-1565
    let helm = |w: &mut SimulationWorld, orc| {
        give_worn(
            w,
            orc,
            K::DWARVISH_IRON_HELM,
            Buc::Uncursed,
            0,
            WornMask::W_ARMH,
        );
        draws(w, false, &[]);
    };
    let earth = K::SCR_EARTH;
    assert!(!picks(11, earth, 0, only(&[("rn2", &[10], 1)])));
    assert!(picks(11, earth, 0, only(&[("rn2", &[10], 0)])));
    assert!(picks(11, earth, 0, helm));
    let confused = |w: &mut SimulationWorld, orc: ActorId| {
        w.arena.actors[orc].mon.mconf = true;
        draws(w, false, &[]);
    };
    assert!(picks(11, earth, 0, confused));
    // too far, the roll made all the same
    assert!(!picks(12, earth, 0, only(&[("rn2", &[10], 0)])));
    assert!(!picks(12, earth, 0, helm));
    let blind = |w: &mut SimulationWorld, orc: ActorId| {
        helm(w, orc);
        w.arena.actors[orc].mon.mcansee = false;
    };
    assert!(!picks(11, earth, 0, blind));
    let astral = |w: &mut SimulationWorld, orc: ActorId| {
        helm(w, orc);
        w.current_branch = BranchId::ElementalPlanes;
    };
    assert!(!picks(11, earth, 0, astral));
    // a ghost passes through the boulder
    let mut w = hero();
    let ghost = foe(&mut w, "ghost", 11);
    let scroll = give(&mut w, ghost, earth, Buc::Uncursed, 0);
    draws(&mut w, false, &[]);
    assert_eq!(offense(&mut w, ghost), (code(earth), Some(scroll)));
}

#[test]
fn the_camera_needs_a_close_hero_and_one_in_six() {
    // C muse.c:1566-1575
    let camera = K::EXPENSIVE_CAMERA;
    assert!(picks(11, camera, 3, only(&[("rn2", &[6], 0)])));
    assert!(!picks(11, camera, 3, only(&[("rn2", &[6], 1)])));
    assert!(!picks(12, camera, 3, only(&[])));
    assert!(!picks(11, camera, 0, only(&[])));
    let blind = |w: &mut SimulationWorld, _: ActorId| {
        blind_hero(w);
        draws(w, false, &[]);
    };
    assert!(!picks(11, camera, 3, blind));
}

#[test]
fn the_first_shot_of_a_wand_is_forced_to_miss() {
    // C muse.c:1834, zap.c:4984: buzz_force_miss until it has zapped
    let mut w = hero();
    let orc = orc(&mut w);
    let wand = give(&mut w, orc, K::WAN_SLEEP, Buc::Uncursed, 3);
    let sleep = code(K::WAN_SLEEP);
    assert_eq!(offense(&mut w, orc), (sleep, Some(wand)));
    let (r, lines) = attack_with(&mut w, orc, sleep, Some(wand));
    assert_eq!(r, 2);
    let whizz = "The sleep ray whizzes by you!".to_string();
    assert!(lines.contains(&whizz), "{lines:?}");
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
    assert!(w.arena.actors[orc].mon.mwandexp);
    assert_eq!(w.arena.items[wand].enchantment, 2);
    assert!(w.oc_name_known(K::WAN_SLEEP));
}

#[test]
fn an_unseen_monster_zapping_striking_is_heard() {
    // C muse.c:179-180 mzapwand, from use_offensive's striking
    let mut w = hero();
    blind_hero(&mut w);
    let orc = orc(&mut w);
    let wand = give(&mut w, orc, K::WAN_STRIKING, Buc::Uncursed, 3);
    let (r, lines) = attack_with(&mut w, orc, code(K::WAN_STRIKING), Some(wand));
    assert_eq!(r, 2);
    assert_eq!(lines[0], "You hear a nearby zap.");
    assert!(!w.oc_name_known(K::WAN_STRIKING));
}

#[test]
fn a_monster_hurls_a_potion_not_drinks_it() {
    // C muse.c:1836-1837, 2015-2023: no precheck, so a milky potion frees
    // no ghost
    let mut w = hero();
    let orc = orc(&mut w);
    looks_like(&mut w, K::POT_ACID, "milky");
    let potion = give(&mut w, orc, K::POT_ACID, Buc::Uncursed, 0);
    let hp = w.arena.actors[orc].hp;
    let acid = code(K::POT_ACID);
    assert_eq!(offense(&mut w, orc), (acid, Some(potion)));
    let (r, lines) = attack_with(&mut w, orc, acid, Some(potion));
    assert_eq!(r, 2);
    assert_eq!(lines[0], "The hill orc hurls a milky potion!");
    assert!(!lines.iter().any(|l| l.contains("ghost")), "{lines:?}");
    assert!(!w.minvent(orc).contains(&potion));
    assert_eq!(w.arena.actors[orc].hp, hp);
}

/// The boulders a hill orc on `x`, 5 drops by a scroll of earth of `buc`:
/// around it and on it, and on the hero.
fn earth_drops(x: usize, buc: Buc) -> (usize, usize) {
    let mut w = hero();
    let orc = foe(&mut w, "hill orc", x);
    w.arena.actors[orc].hp = 200; // the boulder does not kill it
    let scroll = give(&mut w, orc, K::SCR_EARTH, buc, 0);
    let (r, _) = attack_with(&mut w, orc, code(K::SCR_EARTH), Some(scroll));
    assert_eq!(r, 2);
    let boulders = |w: &SimulationWorld, own: bool| {
        let here = w.hero_coord();
        let lies = |id: &ItemId| match w.arena.items[*id].location {
            ItemLocation::Floor(at) => at.x.abs_diff(x) <= 1 && at.y < 7 && (at == here) == own,
            _ => false,
        };
        let all = w.arena.items.keys().filter(lies);
        all.filter(|id| w.otyp(*id) == Some(K::BOULDER)).count()
    };
    (boulders(&w, false), boulders(&w, true))
}

#[test]
fn a_cursed_scroll_of_earth_spares_the_hero_and_the_zapper() {
    // C muse.c:1919-1935: never the hero's square in the loop; a cursed
    // scroll drops on the zapper alone and not on the hero, a blessed one
    // around the zapper and on the hero, an uncursed one on both
    assert_eq!(earth_drops(11, Buc::Cursed), (1, 0));
    assert_eq!(earth_drops(11, Buc::Blessed), (7, 1));
    assert_eq!(earth_drops(11, Buc::Uncursed), (8, 1));
    // two squares away: not on the hero, nor on the walls of x 13
    assert_eq!(earth_drops(12, Buc::Uncursed), (6, 0));
}

// C: muse.c:990, :1019 enexto, teleport.c:196-203: the created monster is
// placed by a pass that avoids a scroll of scare monster, then a plain one.
// A random one is placed as the hero's own species, whom no scroll scares
// (teleport.c:298): the wand's crocodile of a pool and the confused
// scroll's acid blobs are the cases that tell.
#[test]
fn a_created_monster_is_not_placed_on_scare_monster() {
    for (kind, how) in [
        (K::WAN_CREATE_MONSTER, WAN_CREATE_MONSTER),
        (K::SCR_CREATE_MONSTER, SCR_CREATE_MONSTER),
    ] {
        let mut w = hero();
        let orc = orc(&mut w);
        let obj = give(&mut w, orc, kind, Buc::Uncursed, 4);
        let at = w.arena.actors[orc].coord;
        match kind == K::WAN_CREATE_MONSTER {
            true => w.level.set_tile(at, Tile::Pool),
            false => w.arena.actors[orc].mon.mconf = true,
        }
        // every room square next to the orc (the room is x 8-12, y 3-7)
        let scary = [(11, 4), (11, 5), (11, 6), (12, 4), (12, 6)];
        for (x, y) in scary {
            let c = ItemLocation::Floor(Coord::new_unchecked(x, y));
            new_object(&mut w, K::SCR_SCARE_MONSTER, c, Buc::Uncursed, 0);
        }
        let before: Vec<ActorId> = w.arena.actors.iter().map(|(id, _)| id).collect();
        let (ret, _) = use_it(&mut w, orc, how, Some(obj));
        assert_eq!(ret, 2);
        let made: Vec<(usize, usize)> = (w.arena.actors.iter())
            .filter(|(id, a)| !before.contains(id) && !a.is_dead)
            .map(|(_, a)| (a.coord.x, a.coord.y))
            .collect();
        assert!(!made.is_empty());
        assert!(
            made.iter().all(|c| !scary.contains(c)),
            "{kind:?}: {made:?}"
        );
    }
}
