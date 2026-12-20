//! S10, gate 3's review (GR12): `monster_nearby` asks C's `onscary`
//! (GR12-2); the curse's laughter goes through C's `You_hear` (GR12-13).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, GameEvent};
use nethacked_types::{AttackType, DamageType};

use crate::theft_tests::{attacker, heroine, wait};

use walk::{drop_at, room, spawn};

const REFUSED: &str = "Are you waiting to get hit?  Use 'm' prefix to force a no-op (to rest).";

fn refused(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == REFUSED))
}

// C: hack.c:4123 monster_nearby: `!onscary(u.ux, u.uy, mtmp)`; monmove.c
// onscary: the scroll of scare monster scares a jackal
#[test]
fn a_hero_on_a_scare_monster_scroll_rests_next_to_a_hostile() {
    let mut w = room();
    w.vision_recalc();
    let here = w.hero_coord();
    spawn(&mut w, M::JACKAL, walk::at(here.x + 1, here.y));
    assert!(w.monster_nearby());
    let mut plain = w.clone();
    assert!(refused(&plain.step_player_action(ActionAst::Wait)));
    // a counted rest (C's timed occupation) is stopped by it
    let mut counted = w.clone();
    counted.moveloop.multi = 5;
    counted.step_player_action(ActionAst::Wait);
    assert!(counted.interrupted());
    // on the scroll she rests, and her rest goes on
    drop_at(&mut w, here, K::SCR_SCARE_MONSTER);
    assert!(!w.monster_nearby());
    assert!(!refused(&w.clone().step_player_action(ActionAst::Wait)));
    w.moveloop.multi = 5;
    w.step_player_action(ActionAst::Wait);
    assert!(!w.interrupted());
    assert_eq!(w.moveloop.multi, 0);
}

// C: uhitm.c:3043-3046 mhitm_ad_curs: `if (!Deaf) { if (Blind)
// You_hear("laughter."); }`; pline.c:441 You_hear: "You dream that you
// hear" when Unaware
#[test]
fn a_blind_sleeping_hero_dreams_of_the_cursers_laughter() {
    let mut w = heroine();
    let curser = attacker(&mut w, M::GNOME, AttackType::Claw, DamageType::Curse);
    let pid = w.player_id;
    let mut said = Vec::new();
    for _ in 0..300 {
        (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
        w.hero.afflictions.transient.blinded = 100;
        (w.hero.afflictions.transient.helpless, w.moveloop.usleep) = (5, 1);
        w.arena.actors[curser].movement = 12;
        said.extend(wait(&mut w));
        if said.iter().any(|l| l.contains("laughter")) {
            break;
        }
    }
    let laughs: Vec<_> = said.iter().filter(|l| l.contains("laughter")).collect();
    assert_eq!(laughs, ["You dream that you hear laughter."], "{said:?}");
}
