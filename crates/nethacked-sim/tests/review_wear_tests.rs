//! M3 review repairs, wearing: the armor class changes only once per
//! player input (allmain.c `find_ac`), low boots are "shoes" (objnam.c
//! `boots_simple_name`), the Ukrainian wear lines name the item after a
//! colon, an interrupted `A` says "You continue disrobing." (do_wear.c
//! `doddoremarm`) and a command waits for the armor's delay (C reads no
//! command while `multi < 0`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, ItemKindId as K, RaceId, RoleId};
use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, SimulationWorld, Tile, WornMask};
use nethacked_sim::{Gender, ALL_WORN};
use nethacked_types::{Locale, RingHand};
use rand::SeedableRng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A naked Valkyrie alone, carrying nothing, on a floor tile.
fn naked() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(11, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    let items: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    for id in items {
        w.arena.destroy_item(id);
    }
    w.level.set_tile(w.hero_coord(), Tile::Room);
    w.find_ac();
    w
}

fn carry_spe(w: &mut SimulationWorld, kind: K, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .unwrap();
    item.enchantment = spe;
    w.arena.spawn_item(item)
}

fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    carry_spe(w, kind, 0)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// `action` on `id`, then waits until no armor is under way; every line.
fn act_and_finish(
    w: &mut SimulationWorld,
    action: fn(usize) -> ActionAst,
    id: ItemId,
) -> Vec<String> {
    let action = action(index(w, id));
    let mut got = lines(&w.step_player_action(action));
    while w.dressing().is_some() {
        got.extend(lines(&w.step_player_action(ActionAst::Wait)));
    }
    got
}

/// A hostile newt next to the hero, ready to move once.
fn newt(w: &mut SimulationWorld) -> ActorId {
    let coord = Coord::new(w.hero_coord().x + 1, w.hero_coord().y).unwrap();
    w.level.set_tile(coord, Tile::Room);
    let id = w.spawn_monster_by_name("newt", coord).unwrap();
    w.arena.actors.get_mut(id).unwrap().is_peaceful = false;
    w.arena.actors[id].speed = 0;
    w.arena.actors[id].movement = 12;
    id
}

#[test]
fn the_attack_after_wearing_sees_the_old_armor_class() {
    // C allmain.c: movemon, then find_ac, then rhack; mhitu.c:709 reads
    // the u.uac of before the cloak. A +0 cloak (AC 9) and a -1 cloak
    // (AC 10) must meet the same newt attacks in the step that puts them on.
    let mut base = naked();
    let good = carry_spe(&mut base, K::LEATHER_CLOAK, 0);
    let bad = carry_spe(&mut base, K::LEATHER_CLOAK, -1);
    let id = newt(&mut base);
    base.arena.actors.get_mut(base.player_id).unwrap().hp = 500;
    let mut differ = Vec::new();
    for seed in 0..300 {
        let mut hit = [false; 2];
        for (n, cloak) in [good, bad].into_iter().enumerate() {
            let mut w = base.clone();
            w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            let events = w.step_player_action(ActionAst::Wear(index(&w, cloak)));
            let landed = |e: &GameEvent| matches!(e, GameEvent::AttackLanded { attacker, .. } if *attacker == id);
            hit[n] = events.iter().any(landed);
            assert_eq!(w.arena.actors[w.player_id].ac, if n == 0 { 9 } else { 10 });
        }
        if hit[0] != hit[1] {
            differ.push(seed);
        }
    }
    assert!(
        differ.is_empty(),
        "seeds where the new AC was used: {differ:?}"
    );
}

#[test]
fn low_boots_come_off_as_shoes() {
    // C boots_simple_name: OBJ_DESCR "walking shoes" says "shoes"
    let mut w = naked();
    let boots = carry(&mut w, K::LOW_BOOTS);
    act_and_finish(&mut w, ActionAst::Wear, boots);
    let got = act_and_finish(&mut w, ActionAst::TakeOff, boots);
    assert!(
        got.iter().any(|l| l == "You finish taking off your shoes."),
        "{got:?}"
    );
}

#[test]
fn ukrainian_wear_lines_name_the_item_after_a_colon() {
    let mut w = naked();
    w.set_locale(Locale::Uk);
    let shirt = carry(&mut w, K::T_SHIRT);
    let on = act_and_finish(&mut w, ActionAst::Wear, shirt);
    assert_eq!(on, ["Тепер ви носите: футболка."]);
    let off = act_and_finish(&mut w, ActionAst::TakeOff, shirt);
    assert_eq!(off, ["Ви носили: футболка +0 (непрокляте)."]);
}

/// A helmet and leather armor worn, a newt beside the hero, `A` on both:
/// the helmet comes off, then the newt stops her with the suit pending.
fn interrupted_takeoff_all() -> (SimulationWorld, ItemId) {
    let mut w = naked();
    let helmet = carry(&mut w, K::HELMET);
    let suit = carry(&mut w, K::LEATHER_ARMOR);
    act_and_finish(&mut w, ActionAst::Wear, helmet);
    act_and_finish(&mut w, ActionAst::Wear, suit);
    newt(&mut w);
    w.arena.actors.get_mut(w.player_id).unwrap().hp = 500;
    let both = vec![index(&w, helmet), index(&w, suit)];
    let got = lines(&w.step_player_action(ActionAst::TakeOffAll(both)));
    assert!(got.iter().any(|l| l == "You stop disrobing."), "{got:?}");
    (w, suit)
}

#[test]
fn an_interrupted_takeoff_all_continues() {
    // C doddoremarm: takeoff.what || takeoff.mask -> "You continue %s."
    let (mut w, suit) = interrupted_takeoff_all();
    assert!(w.takeoff_under_way());
    assert!(w.doffing(suit) && w.donning(suit));
    let got = lines(&w.step_player_action(ActionAst::TakeOffAll(Vec::new())));
    assert_eq!(got[0], "You continue disrobing.");
}

#[test]
fn a_command_waits_for_the_armor_delay() {
    // C: nomul(-5) for plate mail; no command is read until it ends
    let mut w = naked();
    let plate = carry(&mut w, K::PLATE_MAIL);
    let ring = carry(&mut w, K::RIN_SEARCHING);
    w.step_player_action(ActionAst::Wear(index(&w, plate)));
    assert!(w.dressing().is_some());
    assert!(w.donning(plate) && !w.doffing(plate));
    let item = index(&w, ring);
    let hand = Some(RingHand::Left);
    let got = lines(&w.step_player_action(ActionAst::PutOn { item, hand }));
    let done = got
        .iter()
        .position(|l| l == "You finish your dressing maneuver.");
    let ring_line = got.iter().position(|l| l.contains("(on left hand)"));
    assert!(done.is_some() && done < ring_line, "{got:?}");
    assert!(w.owornmask(ring).intersects(WornMask::W_RINGL));
    assert!(w.owornmask(plate).intersects(WornMask::W_ARM));
}

#[test]
fn accessories_show_their_inventory_line_through_one_prinv() {
    // C do_wear.c on_msg -> invent.c prinv: "<letter> - <doname>."
    let mut w = naked();
    // the line shows the name the hero knows: this game knows the amulet
    w.set_oc_name_known(K::AMULET_OF_ESP, true);
    let amulet = carry(&mut w, K::AMULET_OF_ESP);
    let ring = carry(&mut w, K::RIN_SEARCHING);
    let letter = |i: usize| (b'a' + i as u8) as char;
    let item = index(&w, amulet);
    let got = lines(&w.step_player_action(ActionAst::PutOn { item, hand: None }));
    let a = letter(item);
    assert_eq!(
        got,
        [format!("{a} - an uncursed amulet of ESP (being worn).")]
    );
    w.set_locale(Locale::Uk);
    let (item, hand) = (index(&w, ring), Some(RingHand::Left));
    let got = lines(&w.step_player_action(ActionAst::PutOn { item, hand }));
    assert_eq!(got.len(), 1);
    let b = letter(item);
    assert!(got[0].starts_with(&format!("{b} - ")), "{got:?}");
    assert!(got[0].ends_with(" (на лівій руці)."), "{got:?}");
}
