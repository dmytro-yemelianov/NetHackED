//! M5b's globals that X1 left out (card X3): they default to today's behaviour
//! and ride in the save.

use nethacked_sim::attack_state::AttackSlot;
use nethacked_sim::SimulationWorld;
use nethacked_types::{AttackType, Coord};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

#[test]
fn the_attack_globals_default_to_todays_behaviour() {
    let w = one_hero::new(11);
    assert_eq!(w.attack, Default::default());
    let g = &w.attack;
    assert!(!g.vis && !g.skipdrin && !g.notonhead && !g.zombify && !g.stoned);
    assert!(!g.far_noise && !g.zap_oseen);
    assert_eq!(
        (g.hitmsg_mid, g.hitmsg_prev, g.corpsenm_digested),
        (0, None, None)
    );
    assert!(g.buzzer.is_none() && g.current_wand.is_none() && g.thrownobj.is_none());
    assert!(g.kickedobj.is_none() && g.bhitpos.is_none());
    assert_eq!((g.noisetime, g.were_changes), (0, 0));
    assert_eq!((g.trapx, g.trapy, g.tbx, g.tby), (0, 0, 0, 0));
}

#[test]
fn the_attack_globals_survive_save() {
    let mut w = one_hero::new(11);
    w.attack.vis = true;
    w.attack.hitmsg_mid = 7;
    w.attack.hitmsg_prev = Some((AttackSlot { form: 9, slot: 2 }, AttackType::Bite));
    w.attack.hitmsg_cur = Some(AttackSlot { form: 9, slot: 3 });
    w.attack.noisetime = 99;
    w.attack.were_changes = 3;
    w.attack.tbx = -4;
    w.attack.trapx = 12;
    w.attack.corpsenm_digested = Some(0); // PM_GIANT_ANT, not NON_PM
    w.attack.bhitpos = Some(Coord::new(3, 4).unwrap());
    let json = w.to_save_json().unwrap();
    let r = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(r.attack, w.attack);
}
