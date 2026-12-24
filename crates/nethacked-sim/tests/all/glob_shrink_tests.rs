//! C1: a glob shrinks until nothing is left of it (C mkobj.c shrink_glob).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;
use nethacked_sim::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Buc, Locale};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;

/// A glob of `owt` in `at`, which shrinks at the end of the next turn.
fn glob(w: &mut SimulationWorld, at: ItemLocation, owt: u32) -> ItemId {
    let id = pack_hero::new_object(w, K::GLOB_OF_GRAY_OOZE, at, Buc::Uncursed, 0);
    w.arena.items[id].weight = owt;
    shrinks_soon(w, id);
    id
}

fn shrinks_soon(w: &mut SimulationWorld, id: ItemId) {
    let target = ObjectTimerTarget::Active(id);
    w.stop_object_timer(target, ObjectTimerKind::ShrinkGlob);
    let started = w.start_object_timer(target, ObjectTimerKind::ShrinkGlob, 1);
    started.expect("one timer");
}

fn hero() -> SimulationWorld {
    let mut w = pack_hero::hero();
    w.set_locale(Locale::En);
    w
}

/// The one in her pack is told of at 20 and at its end; one between is not.
#[test]
fn a_glob_in_the_pack_shrinks_and_dissolves() {
    let mut w = hero();
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = glob(&mut w, at, 20);
    let said = pack_hero::act(&mut w, ActionAst::Wait);
    assert_eq!(said, ["Your small glob of gray ooze shrinks."]);
    assert_eq!(w.arena.items[id].weight, 19);
    shrinks_soon(&mut w, id);
    assert!(pack_hero::act(&mut w, ActionAst::Wait).is_empty());
    w.arena.items[id].weight = 1;
    shrinks_soon(&mut w, id);
    let said = pack_hero::act(&mut w, ActionAst::Wait);
    assert_eq!(said, ["Your small glob of gray ooze dissolves completely."]);
    assert!(w.arena.items.get(id).is_none());
}

/// A sack in the pack gets lighter with the glob in it.
#[test]
fn a_sack_gets_lighter_with_its_glob() {
    let mut w = hero();
    let sack = pack_hero::carry_spe(&mut w, K::SACK, Buc::Uncursed, 0);
    let id = glob(&mut w, ItemLocation::InContainer(sack), 1);
    let said = pack_hero::act(&mut w, ActionAst::Wait);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].ends_with(" becomes lighter."), "{said:?}");
    assert!(w.arena.items.get(id).is_none());
}
