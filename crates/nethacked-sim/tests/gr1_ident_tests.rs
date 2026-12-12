//! The repairs of the first M4 gate review, part "ident" (GR1-5 to GR1-12):
//! what reading, drinking, tripping and recharging say of an object whose
//! type the hero does not know, and what they teach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::{ActionAst, Attr, Buc, Coord, SimulationWorld, WornMask};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index, new_object, EAST};

const DISAPPEARS: &str = "As you read the scroll, it disappears.";

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
}

fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Read(item))
}

fn quaff(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Quaff(item))
}

fn gone(w: &SimulationWorld, id: ItemId) -> bool {
    w.arena.items.get(id).is_none()
}

// ---- GR1-7: the end of timed blindness shows the pack ----

#[test]
fn sight_that_comes_back_by_itself_shows_the_pack() {
    let mut w = hero();
    let potion = carry(&mut w, K::POT_SLEEPING, Buc::Uncursed);
    w.arena.items[potion].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 2;
    act(&mut w, ActionAst::Wait);
    assert!(w.blind() && !w.arena.items[potion].obj.dknown);
    let lines = act(&mut w, ActionAst::Wait);
    assert_eq!(lines, ["You can see again."]);
    assert!(w.arena.items[potion].obj.dknown && w.oc_encountered(K::POT_SLEEPING));
}

#[test]
fn sight_that_stays_covered_shows_nothing() {
    let mut w = hero();
    let blindfold = carry(&mut w, K::BLINDFOLD, Buc::Uncursed);
    w.setworn(Some(blindfold), WornMask::W_TOOL);
    let potion = carry(&mut w, K::POT_SLEEPING, Buc::Uncursed);
    w.arena.items[potion].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 1;
    act(&mut w, ActionAst::Wait);
    assert!(w.blind() && !w.arena.items[potion].obj.dknown);
}

// ---- GR1-10: tripping over an object shows it ----

#[test]
fn tripping_over_an_object_names_its_look() {
    let mut w = hero();
    let at = ItemLocation::Floor(Coord::new_unchecked(11, 5));
    let first = new_object(&mut w, K::POT_SLEEPING, at.clone(), Buc::Uncursed, 0);
    let second = new_object(&mut w, K::POT_SLEEPING, at, Buc::Uncursed, 0);
    for id in [first, second] {
        w.arena.items[id].obj.dknown = false;
    }
    w.set_itimeout(Prop::Fumbling, 1);
    let lines = act(&mut w, EAST);
    let trip = lines.iter().find(|l| l.starts_with("You trip over "));
    let trip = trip.unwrap_or_else(|| panic!("{lines:?}"));
    assert!(!trip.contains("sleeping"), "{trip}");
    let over = [first, second].map(|id| format!("You trip over {}.", w.doname(id)));
    assert!(over.contains(trip), "{trip}");
    assert!([first, second]
        .iter()
        .any(|id| w.arena.items[*id].obj.dknown));
    assert!(w.oc_encountered(K::POT_SLEEPING) && !w.oc_name_known(K::POT_SLEEPING));
}
