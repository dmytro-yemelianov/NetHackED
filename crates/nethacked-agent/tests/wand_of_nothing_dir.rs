//! X1b (GR0 R10): the zap direction prompt reads this game's `oc_dir` of the
//! wand of nothing (o_init.c:234, zap.c:2644 `need_dir`), not the catalog's.

use nethacked_agent::{AgentSession, Answer, Command, Reply};
use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId as I;
use nethacked_sim::SimulationWorld;
use nethacked_types::Buc;

fn zap_nothing(dir: u8) -> Reply {
    let mut w = SimulationWorld::new_with_seed(7);
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.set_uquiver(None);
    w.set_wan_nothing_dir(dir);
    let loc = ItemLocation::CarriedBy(w.player_id);
    let wand = w
        .ruleset
        .create_item_record_by_id(I::WAN_NOTHING, loc, Buc::Uncursed)
        .unwrap();
    w.arena.spawn_item(wand);
    let mut s = AgentSession::new_with_world(w).unwrap();
    s.command(Command::Zap, &[Answer::Item('a')])
}

#[test]
fn nodir_wand_of_nothing_asks_no_direction() {
    // objects.h: NODIR 1; C asks nothing for a NODIR wand
    assert!(matches!(zap_nothing(1), Reply::Done { .. }));
}

#[test]
fn immediate_wand_of_nothing_asks_a_direction() {
    // IMMEDIATE 2 (the catalog's value)
    match zap_nothing(2) {
        Reply::Ask(p) => assert_eq!(p.id, "getdir:zap"),
        other => panic!("expected the direction prompt, got {other:?}"),
    }
}
