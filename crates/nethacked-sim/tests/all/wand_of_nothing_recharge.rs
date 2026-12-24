//! X1b (GR0 R10): the recharge limit reads this game's `oc_dir` of the wand
//! of nothing (read.c:737-741: `lim = oc_dir != NODIR ? 8 : 15`).

use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId as I;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::Buc;

/// Charges after a blessed scroll of charging on an empty wand of nothing.
fn recharged_charges(dir: u8, seed: u64) -> i8 {
    let mut w = SimulationWorld::new_with_seed(seed);
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.set_uquiver(None);
    w.set_wan_nothing_dir(dir);
    let loc = ItemLocation::CarriedBy(w.player_id);
    let mut wand = w
        .ruleset
        .create_item_record_by_id(I::WAN_NOTHING, loc.clone(), Buc::Uncursed)
        .unwrap();
    wand.enchantment = 0;
    let wid = w.arena.spawn_item(wand);
    let scroll = w
        .ruleset
        .create_item_record_by_id(I::SCR_CHARGING, loc, Buc::Blessed)
        .unwrap();
    let sid = w.arena.spawn_item(scroll);
    let idx = w
        .arena
        .items_carried_by(w.player_id)
        .iter()
        .position(|&i| i == sid)
        .unwrap();
    w.step_player_action(ActionAst::Read(idx));
    let letter = nethacked_core::Reply::Text(w.inv_letter(wid).to_string());
    w.step_player_action(ActionAst::Answer(letter));
    w.arena.items.get(wid).unwrap().enchantment
}

#[test]
fn recharge_limit_follows_the_wand_of_nothing_direction() {
    for seed in 0..20 {
        // blessed: spe = max(spe + 1, rn1(5, lim - 4)); lim 8 gives 4..=8, lim 15 gives 11..=15
        assert!(
            (4..=8).contains(&recharged_charges(2, seed)),
            "IMMEDIATE, seed {seed}"
        );
        assert!(
            (11..=15).contains(&recharged_charges(1, seed)),
            "NODIR, seed {seed}"
        );
    }
}
