//! M3 S2: the worn slots (C worn.c `setworn`), the armor class (do_wear.c
//! `find_ac`) and magic cancellation (mhitu.c `magic_negation`), against C.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{objclass_of, CharacterConfig, ItemKindId as K, Prop, RaceId, RoleId};
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld, Tile, WornMask, ALL_WORN};
use nethacked_types::{Locale, RingHand};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn hero(role: RoleId) -> SimulationWorld {
    hero_of(11, role)
}

fn hero_of(seed: u64, role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        race: RaceId::Human,
        ..CharacterConfig::default()
    };
    one_hero::with(seed, config)
}

fn ac(w: &SimulationWorld) -> i32 {
    w.arena.actors[w.player_id].ac
}

fn carry(w: &mut SimulationWorld, kind: K, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .expect("vanilla kind");
    item.enchantment = spe;
    w.arena.spawn_item(item)
}

/// `id` as C stages it for a trace: the hero knows nothing of it, and its
/// type shows `look` in this game.
fn unidentified(w: &mut SimulationWorld, id: ItemId, kind: K, look: &str) {
    let row = K::all().find(|k| objclass_of(*k).descr == Some(look));
    w.set_oc_descr_idx(kind, row.unwrap().obj_index());
    w.set_oc_name_known(kind, false);
    let o = &mut w.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
}

/// A Valkyrie with nothing worn or wielded.
fn naked() -> SimulationWorld {
    let mut w = hero(RoleId::Valkyrie);
    w.setworn(None, ALL_WORN);
    w.find_ac();
    assert_eq!((ac(&w), w.magic_negation(w.player_id)), (10, 0));
    w
}

fn kind_of(w: &SimulationWorld, id: Option<ItemId>) -> Option<K> {
    let item = w.arena.items.get(id?)?;
    w.ruleset.item(&item.name)?.id
}

#[test]
fn cloak_of_mr_gives_antimagic() {
    // C u_init.c ini_inv_use_obj wears the Wizard's cloak (setworn W_ARMC);
    // its oc_oprop ANTIMAGIC sets EAntimagic.
    let w = hero(RoleId::Wizard);
    let cloak = w.worn_in(ArmorSlot::Cloak);
    assert_eq!(kind_of(&w, cloak), Some(K::CLOAK_OF_MAGIC_RESISTANCE));
    assert!(w.antimagic());
    assert_ne!(w.uprop(Prop::Antimagic).extrinsic, 0);
}

#[test]
fn new_valkyrie_swapwep_is_dagger() {
    // C u_init.c:1290-1293: the spear is wielded, the dagger goes to uswapwep,
    // and the small shield is worn (the spear is one-handed).
    let w = hero(RoleId::Valkyrie);
    assert_eq!(kind_of(&w, w.uwep()), Some(K::SPEAR));
    assert_eq!(kind_of(&w, w.uswapwep()), Some(K::DAGGER));
    assert_eq!(
        kind_of(&w, w.worn_in(ArmorSlot::Shield)),
        Some(K::SMALL_SHIELD)
    );
    let dagger = w.uswapwep().expect("uswapwep");
    assert_eq!(w.owornmask(dagger), WornMask::W_SWAPWEP);
}

#[test]
fn ring_of_protection_ac() {
    let mut w = naked();
    let ring = carry(&mut w, K::RIN_PROTECTION, 2);
    w.setworn(Some(ring), WornMask::W_RINGL);
    w.find_ac();
    assert_eq!(ac(&w), 8);
    // EProtection from the ring: magic cancellation 1.
    assert_eq!(w.magic_negation(w.player_id), 1);
    w.setworn(None, WornMask::W_RINGL);
    w.find_ac();
    assert_eq!((ac(&w), w.magic_negation(w.player_id)), (10, 0));
}

#[test]
fn guarding_ac_and_mc() {
    // C find_ac: uamul AMULET_OF_GUARDING, uac -= 2; magic_negation:
    // EProtection via the amulet adds 2.
    let mut w = naked();
    let amulet = carry(&mut w, K::AMULET_OF_GUARDING, 0);
    w.setworn(Some(amulet), WornMask::W_AMUL);
    w.find_ac();
    assert_eq!((ac(&w), w.magic_negation(w.player_id)), (8, 2));
    // With a cloak of magic resistance (a_can 1): 1 + 2.
    let cloak = carry(&mut w, K::CLOAK_OF_MAGIC_RESISTANCE, 0);
    w.setworn(Some(cloak), WornMask::W_ARMC);
    assert_eq!(w.magic_negation(w.player_id), 3);
}

#[test]
fn divine_protection_gives_mc_one() {
    // C magic_negation: HProtection && u.ublessed > 0 gives at least 1; C
    // find_ac counts u.ublessed only with HProtection & INTRINSIC.
    let mut w = naked();
    w.divine_protection = 2;
    w.find_ac();
    assert_eq!((ac(&w), w.magic_negation(w.player_id)), (10, 0));
    w.set_intrinsic(Prop::Protection, FROMOUTSIDE);
    w.find_ac();
    assert_eq!((ac(&w), w.magic_negation(w.player_id)), (8, 1));
}

/// "Your armor class is N." from each `^X` page of the trace.
fn trace_acs(t: &oracle::Trace) -> Vec<i32> {
    let ac = |e: &TraceEvent| match e {
        TraceEvent::Menu(m) => m
            .trim()
            .strip_prefix("Your armor class is ")?
            .strip_suffix('.')?
            .parse()
            .ok(),
        _ => None,
    };
    t.events.iter().filter_map(ac).collect()
}

#[test]
fn ring_protection_ac_replays_the_trace() {
    // A new Valkyrie (C kit: +1 spear, +0 dagger, +3 small shield) puts on
    // an uncursed +2 ring of protection: ^X shows AC 6, then 4, "a small
    // defense bonus (+2)" and MC 1 ("You are warded.", insight.c:1800).
    // Her kit has the lamp, as C had it: the ring is her `f`.
    let t = oracle::load("ring-protection-ac");
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        ..CharacterConfig::default()
    };
    let mut w = (1..)
        .map(|seed| SimulationWorld::new_with_character(seed, config.clone()))
        .find(|w| w.arena.items_carried_by(w.player_id).len() == 5) // with the oil lamp
        .unwrap();
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Room);
    oracle::hero_from_header(&mut w, &t);
    let acs = trace_acs(&t);
    assert_eq!(acs.len(), 2);
    assert_eq!(ac(&w), acs[0]);
    let menu = |want: &str| {
        t.events
            .iter()
            .any(|e| matches!(e, TraceEvent::Menu(m) if m.trim() == want))
    };
    let put_on = "f - an opal ring (on right hand).";
    assert_eq!(oracle::messages(&t), [put_on]);
    let ring = carry(&mut w, K::RIN_PROTECTION, 2);
    // the scenario never shows the ring, so its effect teaches nothing yet
    unidentified(&mut w, ring, K::RIN_PROTECTION, "opal");
    w.attach_tape(oracle::draws(&t));
    let item = w
        .arena
        .items_carried_by(pid)
        .iter()
        .position(|c| *c == ring);
    let hand = Some(RingHand::Right);
    let events = w.step_player_action(ActionAst::PutOn {
        item: item.unwrap(),
        hand,
    });
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    let got: Vec<String> = events.iter().filter_map(line).collect();
    assert_eq!(got, [put_on]);
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
    assert_eq!(ac(&w), acs[1]);
    assert!(menu("You have a small defense bonus (+2)."));
    assert!(menu("You are warded."));
    assert_eq!(w.magic_negation(w.player_id), 1);
}
