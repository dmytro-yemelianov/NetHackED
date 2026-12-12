//! C objnam.c `doname`'s phrase for worn armor: "(being donned)" while
//! `W`'s delay runs, "(being doffed)" while `T`'s does (`doffing` is
//! tested before `donning`), else "(being worn)".

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::ActionAst;
use nethacked_data::{CharacterConfig, ItemKindId as K, RoleId};
use nethacked_types::{Buc, Locale};

use crate::world::SimulationWorld;
use crate::worn::ALL_WORN;

/// A naked Valkyrie alone who carries plate mail.
fn with_plate() -> (SimulationWorld, ItemId) {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(11, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    let at = ItemLocation::CarriedBy(pid);
    let item = w
        .ruleset
        .create_item_record_by_id(K::PLATE_MAIL, at, Buc::Uncursed);
    let plate = w.arena.spawn_item(item.unwrap());
    (w, plate)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn finish(w: &mut SimulationWorld) {
    while w.dressing().is_some() {
        w.step_player_action(ActionAst::Wait);
    }
}

#[test]
fn plate_mail_is_being_donned_then_worn_then_doffed() {
    let (mut w, plate) = with_plate();
    w.step_player_action(ActionAst::Wear(index(&w, plate)));
    assert_eq!(w.doname(plate), "an uncursed +0 plate mail (being donned)");
    finish(&mut w);
    assert_eq!(w.doname(plate), "an uncursed +0 plate mail (being worn)");
    w.step_player_action(ActionAst::TakeOff(index(&w, plate)));
    assert_eq!(w.doname(plate), "an uncursed +0 plate mail (being doffed)");
    finish(&mut w);
    assert_eq!(w.doname(plate), "an uncursed +0 plate mail");
}
