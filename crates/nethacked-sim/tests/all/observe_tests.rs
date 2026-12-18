//! Callers that observe (M4 F2): C's `xname` and `doname` mark the object
//! seen, `killer_xname` leaves only its type encountered, `welded` makes the
//! curse known, and `food_xname` names a meal.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{create_item_record, CharacterConfig, ItemKindId as K, RoleId};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Locale, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 5);

/// A new Valkyrie at (10,5), alone, with nothing carried, 5000 HP, in a lit
/// room from (5,1) to (20,9) walled by stone.
fn hero() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    let mut gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    gone.reverse();
    for id in gone {
        w.arena.destroy_item(id);
    }
    for x in 4..=21 {
        for y in 0..=10 {
            let room = (5..=20).contains(&x) && (1..=9).contains(&y);
            let tile = if room { Tile::Room } else { Tile::Stone };
            w.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }
    w.arena.actors[pid].coord = HERE;
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (5000, 5000);
    w.hero.base_hp = 5000;
    w.hero.base_max_hp = 5000;
    w.player_luck = 0;
    w
}

/// Carries a new `kind` the hero has not looked at: a type nobody knows.
fn unseen(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = w.arena.spawn_item(create_item_record(kind, at, buc));
    let o = &mut w.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    w.set_oc_name_known(kind, false);
    id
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

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

// C: wield.c ready_weapon -> prinv -> doname -> xname_flags: observe_object
#[test]
fn wielding_an_unseen_object_marks_it_seen() {
    let mut w = hero();
    let dagger = unseen(&mut w, K::ELVEN_DAGGER, Buc::Uncursed);
    assert!(!w.arena.items[dagger].obj.dknown && !w.oc_encountered(K::ELVEN_DAGGER));
    let idx = index(&w, dagger);
    let said = act(&mut w, ActionAst::Wield(idx));
    assert!(said[0].contains("runed dagger"), "{said:?}");
    assert!(w.arena.items[dagger].obj.dknown);
    assert!(w.oc_encountered(K::ELVEN_DAGGER));
}

// C: objnam.c:627, observe_object only unless Blind
#[test]
fn a_blind_hero_marks_nothing() {
    let mut w = hero();
    let dagger = unseen(&mut w, K::ELVEN_DAGGER, Buc::Uncursed);
    w.hero.afflictions.transient.blinded = 100;
    let idx = index(&w, dagger);
    act(&mut w, ActionAst::Wield(idx));
    assert_eq!(w.uwep(), Some(dagger));
    assert!(!w.arena.items[dagger].obj.dknown);
    assert!(!w.oc_encountered(K::ELVEN_DAGGER));
}

// C: objnam.c:1942 killer_xname: the object is put back, the type stays
// encountered
#[test]
fn a_killer_name_leaves_the_object_and_marks_its_type_encountered() {
    let mut w = hero();
    let dagger = unseen(&mut w, K::ELVEN_DAGGER, Buc::Uncursed);
    let name = w.killer_xname_observe(dagger);
    assert_eq!(name, "an elven dagger");
    assert!(!w.arena.items[dagger].obj.dknown, "put back");
    assert!(w.oc_encountered(K::ELVEN_DAGGER));
}

// C: dothrow.c:1747 killer_xname(obj), KILLED_BY
#[test]
fn a_missed_aklys_kills_by_its_own_article() {
    let mut w = hero();
    let aklys = unseen(&mut w, K::AKLYS, Buc::Uncursed);
    let idx = index(&w, aklys);
    act(&mut w, ActionAst::Wield(idx));
    // a confused hero fails to catch it: rn2(2) 1 hits her arm
    w.hero.afflictions.transient.confused = 100;
    let p = w.player_id;
    (w.arena.actors[p].hp, w.arena.actors[p].max_hp) = (1, 1);
    w.hero.base_hp = 1;
    w.attach_raw(vec![1; 4096]);
    let action = ActionAst::Throw {
        item: index(&w, aklys),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    act(&mut w, action);
    assert_eq!(w.killer_text().as_deref(), Some("killed by an aklys"));
}

// C: eat.c:216 food_xname: a corpse by corpse_xname, other food by
// singular(xname)
#[test]
fn food_is_named_by_food_xname() {
    let mut w = hero();
    w.player_nutrition = 150; // hungry: no "hard time getting it down"
    let at = ItemLocation::CarriedBy(w.player_id);
    let ration = w.arena.spawn_item(create_item_record(
        K::FOOD_RATION,
        at.clone(),
        Buc::Uncursed,
    ));
    let idx = index(&w, ration);
    let mut said = act(&mut w, ActionAst::Eat(idx));
    for _ in 0..10 {
        said.extend(act(&mut w, ActionAst::Wait));
    }
    assert!(
        said.contains(&"You finish eating the food ration.".to_string()),
        "{said:?}"
    );
    let corpse = w.ruleset.create_corpse_record("newt", at).unwrap();
    let corpse = w.arena.spawn_item(corpse);
    let idx = index(&w, corpse);
    let mut said = act(&mut w, ActionAst::Eat(idx));
    for _ in 0..10 {
        said.extend(act(&mut w, ActionAst::Wait));
    }
    // C's turn makes monsters (allmain.c:162-168 maybe_generate_rnd_mon), and
    // one that comes next to her stops the meal (allmain.c:505-507
    // monster_nearby, stop_occupation: "You stop eating the newt corpse."):
    // the hero eats on
    for _ in 0..5 {
        if said.contains(&"You finish eating the newt corpse.".to_string()) {
            break;
        }
        let Some(idx) = w.invent().iter().position(|i| *i == corpse) else {
            break;
        };
        said.extend(act(&mut w, ActionAst::Eat(idx)));
        for _ in 0..10 {
            said.extend(act(&mut w, ActionAst::Wait));
        }
    }
    assert!(
        said.contains(&"You finish eating the newt corpse.".to_string()),
        "{said:?}"
    );
}

// C: wield.c:1054 welded sets bknown; pickup.c in_container asks it
#[test]
fn a_failed_unwield_learns_the_curse() {
    let mut w = hero();
    let sword = unseen(&mut w, K::TWO_HANDED_SWORD, Buc::Cursed);
    let sack = unseen(&mut w, K::SACK, Buc::Uncursed);
    let idx = index(&w, sword);
    act(&mut w, ActionAst::Wield(idx));
    w.arena.items[sword].obj.bknown = false;
    let action = ActionAst::PutInContainer {
        item_index: index(&w, sword),
        container_index: index(&w, sack),
    };
    let said = act(&mut w, action);
    assert_eq!(said, ["Your two-handed sword is welded to your hands!"]);
    assert!(w.arena.items[sword].obj.bknown);
}
