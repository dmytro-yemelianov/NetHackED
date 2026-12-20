//! M5b G1: theft and seduction against C (steal.c `steal`, `stealgold`,
//! `stealarm`, `thiefdead`; uhitm.c `mhitm_ad_sgld`, `mhitm_ad_sedu`,
//! `mhitm_ad_samu`, `mhitm_ad_ssex`).

use std::sync::Arc;

use nethacked_arena::{ActorId, ActorSex, ItemId, ItemLocation};
use nethacked_data::{ruleset::PackManifest, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::{self, hero_diff, load_mhitm_table, replay_calls, replay_mhitm};
use nethacked_sim::oracle::{CallOutcome, CallRet, MhitmRow};
use nethacked_sim::{ActionAst, Buc, GameEvent, Ruleset, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType, Locale};

#[path = "support/walk.rs"]
mod walk;

use walk::{at, room, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

pub(crate) fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// A female hero alone in a lit room, carrying nothing.
pub(crate) fn heroine() -> SimulationWorld {
    let mut w = room();
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors[pid].sex = Some(ActorSex::Female);
    w.player_gold = 0;
    w
}

/// `kind` in the hero's pack, worn when it is armor.
pub(crate) fn carry(w: &mut SimulationWorld, kind: K, wear: bool) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut rec = (w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed)).unwrap();
    // an object number as mksobj gives (C next_ident)
    (rec.obj.o_id, w.ident) = (w.ident, w.ident + 1);
    let id = w.arena.spawn_item(rec);
    if wear {
        w.setworn(Some(id), nethacked_data::WornMask::W_ARM);
        w.find_ac();
    }
    id
}

/// A monster of `species` next to the hero whose one attack is `ad` and
/// always hits; it moves once.
pub(crate) fn thief(w: &mut SimulationWorld, species: M, ad: DamageType) -> ActorId {
    attacker(w, species, AttackType::Claw, ad)
}

/// A monster of `species` next to the hero whose one attack is `aatyp` with
/// `ad` and always hits; it moves once.
pub(crate) fn attacker(
    w: &mut SimulationWorld,
    species: M,
    aatyp: AttackType,
    ad: DamageType,
) -> ActorId {
    let vanilla = Arc::clone(&w.ruleset);
    let mut monsters = vanilla.monsters.clone();
    let def = (monsters.iter_mut())
        .find(|m| m.id == Some(species))
        .unwrap();
    let (n, d) = (1, 2);
    def.attacks = vec![Attack {
        at: aatyp,
        ad,
        n,
        d,
    }];
    def.level = 100;
    let name = def.name.clone();
    let manifest = PackManifest {
        id: "test-thief".into(),
        name: "Test thief".into(),
        version: "1".into(),
        base: "vanilla".into(),
        description: String::new(),
    };
    let rules = Ruleset::from_parts(
        manifest,
        monsters,
        vanilla.items.clone(),
        vanilla.roles.clone(),
        vanilla.races.clone(),
        vanilla.mechanics.clone(),
    );
    w.ruleset = Arc::new(rules);
    let id = w
        .spawn_monster_by_name(&name, at(HERO.0 + 1, HERO.1))
        .unwrap();
    let m = &mut w.arena.actors[id];
    (m.is_peaceful, m.movement, m.speed) = (false, 12, 0);
    // a monster number as makemon gives (C next_ident)
    (m.mon.m_id, w.ident) = (w.ident, w.ident + 1);
    id
}

pub(crate) fn wait(w: &mut SimulationWorld) -> Vec<String> {
    lines(&w.step_menu_requested(ActionAst::Wait))
}

fn reload(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

fn carried_by(w: &SimulationWorld, id: ItemId) -> ItemLocation {
    w.arena.items[id].location.clone()
}

#[test]
fn every_steal_of_the_steal_traces_agrees_with_c() {
    for name in ["steal-nymph", "steal-monkey"] {
        let t = oracle::load(name);
        let r = replay_calls(&t, "steal", |w, a| {
            let (mut events, mut buf) = (Vec::new(), String::new());
            let n = w.steal(a.mon.expect("the thief"), Some(&mut buf), &mut events);
            CallOutcome::new(CallRet::Int(i64::from(n)), events)
        });
        assert!(r.calls > 0, "{name}");
        assert_eq!(r.agreed, r.calls, "{name}: {}", r.summary());
    }
}

/// The row staged where C left the hero after the row before: the loader
/// stages a row's `changed` lines for its own comparison only, so a theft's
/// pack is not carried to the next row unless C states it again.
pub(crate) fn staged_as_c_left_it(rows: &[MhitmRow], i: usize) -> bool {
    let Some(prev) = i.checked_sub(1).map(|p| &rows[p]) else {
        return true;
    };
    let hero = prev.changed.iter().filter(|l| l.tag == "hero");
    hero.into_iter()
        .all(|l| hero_diff(rows[i].world(), &l.fields).is_empty())
}

#[test]
fn the_mhitm_rows_of_the_four_thieves_agree_with_c() {
    let rows = load_mhitm_table();
    let ad = |h: &str| match h {
        "sgld" => Some(DamageType::StealGold),
        "sedu" => Some(DamageType::Seduce),
        "samu" => Some(DamageType::StealAmulet),
        "ssex" => Some(DamageType::SeduceSex),
        _ => None,
    };
    let mut replayed = std::collections::BTreeSet::new();
    for (i, row) in rows.iter().enumerate() {
        let Some(ad) = ad(&row.handler) else {
            continue;
        };
        let what = format!("{} {}", row.handler, row.branch);
        if !staged_as_c_left_it(&rows, i) {
            println!("{what}: staged before the last call's theft, not compared");
            continue;
        }
        // the rows' draws carry C's draw number before the function
        let mut row = row.clone();
        for d in &mut row.draws {
            d.func = d.func.rsplit(' ').next().unwrap_or_default().to_string();
        }
        let report = replay_mhitm(&row, |w, r| {
            let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
            let mut mhm = r.mhm_before();
            let mut events = Vec::new();
            w.mhitm_adtyping(magr, &r.attack(ad), mdef, &mut mhm, &mut events);
            (mhm, events)
        });
        assert_eq!(report.agreed, report.calls, "{what}: {}", report.summary());
        replayed.insert(what);
    }
    // each handler's three branches: uhitm, mhitu and mhitm
    assert_eq!(replayed.len(), 12, "{replayed:?}");
}

/// C steal.c:530-560: armor with a delay comes off over `oc_delay` turns
/// ("taking off clothes"); then `stealarm` gives it to the nymph.
#[test]
fn a_nymph_takes_armor_off_over_turns() {
    let mut w = heroine();
    let suit = carry(&mut w, K::PLATE_MAIL, true);
    let nymph = thief(&mut w, M::WOOD_NYMPH, DamageType::StealItem);
    w.level.no_teleport = true;
    let said = wait(&mut w);
    let charm = "The wood nymph charms you.  You gladly start removing your mail.";
    assert!(said.iter().any(|l| l == charm), "{said:?}");
    assert_eq!(w.multi_reason(), Some("taking off clothes"));
    assert_eq!(w.owornmask(suit).bits(), 0, "the suit is off at once");
    assert_eq!(carried_by(&w, suit), ItemLocation::CarriedBy(w.player_id));
    let mut later = Vec::new();
    for _ in 0..10 {
        later.extend(wait(&mut w));
        if carried_by(&w, suit) != ItemLocation::CarriedBy(w.player_id) {
            break;
        }
    }
    assert_eq!(carried_by(&w, suit), ItemLocation::CarriedBy(nymph));
    let at = later.iter().position(|l| l == "You can move again.");
    let stole = later
        .iter()
        .position(|l| l.starts_with("The wood nymph steals "));
    assert!(at.is_some() && stole > at, "{later:?}");
}

/// The theft in progress (C `stealoid`, `stealmid`, `afternmv`) is saved.
#[test]
fn armor_half_taken_off_survives_save_and_load() {
    let mut w = heroine();
    let suit = carry(&mut w, K::PLATE_MAIL, true);
    let nymph = thief(&mut w, M::WOOD_NYMPH, DamageType::StealItem);
    w.level.no_teleport = true;
    wait(&mut w);
    assert_eq!(w.multi_reason(), Some("taking off clothes"));
    let mut back = reload(&w);
    assert_eq!(back.multi_reason(), Some("taking off clothes"));
    for _ in 0..10 {
        wait(&mut back);
    }
    assert_eq!(carried_by(&back, suit), ItemLocation::CarriedBy(nymph));
}

/// C steal.c stealgold: "Your purse feels lighter."; the leprechaun takes
/// `somegold` of it, teleports (`rloc`) and flees.
#[test]
fn a_leprechaun_takes_gold_and_vanishes() {
    let mut w = heroine();
    w.player_gold = 400;
    let lep = thief(&mut w, M::LEPRECHAUN, DamageType::StealGold);
    let said = wait(&mut w);
    assert!(
        said.iter().any(|l| l == "Your purse feels lighter."),
        "{said:?}"
    );
    let left = w.player_gold;
    // somegold(400): rn1(400 - 100 + 1, 100), steal.c:31
    assert!((0..=300).contains(&left), "{left}");
    let gold: u32 = (w.arena.items_carried_by(lep).iter())
        .filter(|o| w.otyp(**o) == Some(K::GOLD_PIECE))
        .map(|o| w.arena.items[*o].quantity)
        .sum();
    assert_eq!(gold, 400 - left);
    let m = &w.arena.actors[lep];
    assert!(m.coord != at(HERO.0 + 1, HERO.1) && m.is_fleeing);
}

/// C steal.c somegold: the purse counts as at most `LARGEST_INT` (global.h:135,
/// 32767) coins, so of 40000 the leprechaun draws `rn1(32767 - 5000 + 1,
/// 5000)` (steal.c:31) and takes 7232 + 5000 of them.
#[test]
fn a_leprechaun_takes_at_most_largest_int_coins() {
    let mut w = heroine();
    w.player_gold = 40000;
    let lep = thief(&mut w, M::LEPRECHAUN, DamageType::StealGold);
    let somegold = oracle::Draw {
        func: "rn2".into(),
        args: vec![27768],
        result: 7232,
        site: "somegold steal.c:31".into(),
    };
    w.attach_open_tape(vec![somegold]);
    w.stealgold(lep, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.player_gold, 40000 - 12232);
}

/// C mon.c m_detach -> steal.c thiefdead: a nymph killed while the hero takes
/// her armor off leaves it; the hero finishes ("You finish taking off your
/// mail."). What a thief stole before falls where she dies.
#[test]
fn the_thief_drops_the_item_when_killed() {
    let mut w = heroine();
    let ration = carry(&mut w, K::FOOD_RATION, false);
    let nymph = thief(&mut w, M::WOOD_NYMPH, DamageType::StealItem);
    w.level.no_teleport = true;
    wait(&mut w);
    assert_eq!(carried_by(&w, ration), ItemLocation::CarriedBy(nymph));
    let spot = w.arena.actors[nymph].coord;
    w.mondead(nymph, &mut Vec::new());
    assert_eq!(carried_by(&w, ration), ItemLocation::Floor(spot));

    let suit = carry(&mut w, K::PLATE_MAIL, true);
    let nymph = thief(&mut w, M::WOOD_NYMPH, DamageType::StealItem);
    wait(&mut w);
    assert_eq!(w.multi_reason(), Some("taking off clothes"));
    w.mondead(nymph, &mut Vec::new());
    let mut later = Vec::new();
    for _ in 0..10 {
        later.extend(wait(&mut w));
    }
    let finish = "You finish taking off your mail.";
    assert!(later.iter().any(|l| l == finish), "{later:?}");
    assert_eq!(carried_by(&w, suit), ItemLocation::CarriedBy(w.player_id));
}

/// C steal.c stealamulet (steal.c:760) and steal (steal.c:600-602): the
/// "steals" line clears `iflags.last_msg` as every pline does (pline.c:281),
/// so the next nymph that takes an unworn item is named, not "She".
#[test]
fn a_nymph_after_a_worn_amulet_was_stolen_is_named() {
    let mut w = heroine();
    let amulet = carry(&mut w, K::AMULET_OF_YENDOR, false);
    w.setworn(Some(amulet), nethacked_data::WornMask::W_WEP);
    let soldier = walk::spawn(&mut w, M::SOLDIER, at(HERO.0 + 1, HERO.1));
    let mut events = Vec::new();
    w.stealamulet(soldier, &mut events);
    assert_eq!(
        w.arena.items[amulet].location,
        ItemLocation::CarriedBy(soldier)
    );
    w.record_events(&events); // the lines the command told
    let w = &mut reload(&w);
    carry(w, K::FOOD_RATION, false);
    let nymph = walk::spawn(w, M::WATER_NYMPH, at(HERO.0 - 1, HERO.1));
    let mut events = Vec::new();
    w.steal(nymph, None, &mut events);
    let said = lines(&events);
    assert!(
        said.iter().any(|l| l.starts_with("The water nymph stole")),
        "{said:?}"
    );
}
