//! The lines of `d` and `,` name an object by what the hero knows of it
//! (C do.c drop, pickup.c pickup_prinv).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Locale, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The hero alone on `tile`, with a potion of sleeping she has not seen
/// yet, in her pack or at her feet, and its look.
fn world(tile: Tile, carried: bool) -> (SimulationWorld, ItemId, String) {
    let mut w = one_hero::new(8);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.arena.items.clear();
    w.lastinvnr = 3; // a kit of four
    let here = w.hero_coord();
    w.level.set_tile(here, tile);
    let at = match carried {
        true => ItemLocation::CarriedBy(pid),
        false => ItemLocation::Floor(here),
    };
    let kind = K::POT_SLEEPING;
    w.set_oc_name_known(kind, false);
    let rec = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .unwrap();
    let id = w.arena.spawn_item(rec);
    let o = &mut w.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    let look = nethacked_i18n::an(&format!("{} potion", w.oc_descr(kind).unwrap()));
    (w, id, look)
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let line = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    w.step_player_action(action)
        .into_iter()
        .filter_map(line)
        .collect()
}

// C: do.c drop (do.c:775), objnam.c doname
#[test]
fn a_drop_names_the_look_and_observes_the_object() {
    let (mut w, id, look) = world(Tile::Room, true);
    let said = act(&mut w, ActionAst::Drop(0));
    assert_eq!(said, [format!("You drop {look}.")]);
    assert!(w.arena.items[id].obj.dknown, "doname looked at it");

    let (mut w, id, _) = world(Tile::Room, true);
    w.hero.afflictions.transient.blinded = 10;
    assert_eq!(act(&mut w, ActionAst::Drop(0)), ["You drop a potion."]);
    assert!(!w.arena.items[id].obj.dknown, "a blind hero sees nothing");
}

// C: do.c drop (do.c:722-734 before 775): the weapon slot is empty by then
#[test]
fn a_dropped_weapon_is_no_longer_wielded_in_its_line() {
    let (mut w, id, look) = world(Tile::Room, true);
    act(&mut w, ActionAst::Wield(0));
    assert_eq!(w.uwep(), Some(id));
    let said = act(&mut w, ActionAst::Drop(0));
    assert_eq!(said, [format!("You drop {look}.")]);
}

// C: do.c drop (do.c:774; do.c:767 when she cannot reach the floor), doaltarobj
#[test]
fn an_altar_takes_the_drop_without_the_line() {
    let altar = Tile::Altar {
        align: Alignment::Neutral,
    };
    let (mut w, id, look) = world(altar.clone(), true);
    let said = act(&mut w, ActionAst::Drop(0));
    let look = look.replacen('a', "A", 1);
    assert_eq!(said, [format!("{look} lands on the altar.")]);
    assert_eq!(
        w.arena.items[id].location,
        ItemLocation::Floor(w.hero_coord())
    );

    // a levitating hero lets it fall: the line, then hitfloor breaks it
    let (mut w, id, look) = world(altar, true);
    w.set_intrinsic(Prop::Levitation, FROMOUTSIDE);
    let said = act(&mut w, ActionAst::Drop(0));
    assert_eq!(said[0], format!("You drop {look}."));
    assert!(!w.arena.items.contains_key(id), "{said:?}");
}

// C: pickup.c pickup_prinv, invent.c prinv
#[test]
fn a_pick_up_names_the_look_and_the_count() {
    let (mut w, id, look) = world(Tile::Room, false);
    let said = act(&mut w, ActionAst::PickUp);
    // the letter after the kit's four
    assert_eq!(said, [format!("e - {look}.")]);
    assert!(w.arena.items[id].obj.dknown);

    let (mut w, id, look) = world(Tile::Room, false);
    w.arena.items[id].quantity = 3;
    let said = act(&mut w, ActionAst::PickUp);
    let look = look.split_once(' ').unwrap().1;
    assert_eq!(said, [format!("e - 3 {look}s.")]);
}
