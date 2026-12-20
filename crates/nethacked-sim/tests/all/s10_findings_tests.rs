//! S10, the findings left on M5b's cards: F162 `nh_timeout`'s order, F163
//! `u.usleep`'s turn, F164 a xan's wound and its healing, F165 the nurse's
//! `touch_petrifies`, F166 the ray's `burn_away_slime` and `erode_armor`.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{AttackType, DamageType, PetrificationState, PolymorphForm, SlimingState};

use crate::theft_tests::{attacker, carry, heroine};

fn lines(events: &[GameEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn alone() -> SimulationWorld {
    let mut world = one_hero::new(100);
    let player_id = world.player_id;
    world.arena.actors.retain(|id, _| id == player_id);
    world
}

/// C timeout.c:624 `stoned_dialogue()` comes before the loop over
/// `u.uprops` (timeout.c:670), where STUNNED's case says make_stunned's
/// end line (potion.c:116): the stoning line first.
#[test]
fn the_stoning_line_comes_before_the_end_of_a_stun() {
    let mut world = alone();
    world.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 2 });
    world.hero.afflictions.transient.stunned = 1;
    let events = world.step_menu_requested(ActionAst::Wait);
    assert_eq!(
        lines(&events),
        ["You have turned to stone.", "You feel a bit steadier now."]
    );
    assert_eq!(world.hero.afflictions.transient.stunned, 0);
    assert_eq!(world.stoned_left(), 1);
}

/// Hits on a sleeping heroine for `rounds` turns; `slept` gives `u.usleep`
/// from the turn. Whether "The combat suddenly awakens you." is said.
fn woken(slept: fn(u64) -> u64, rounds: usize) -> bool {
    let mut w = heroine();
    let biter = attacker(&mut w, M::JACKAL, AttackType::Bite, DamageType::Phys);
    let pid = w.player_id;
    for _ in 0..rounds {
        (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
        w.hero.afflictions.transient.helpless = 5;
        w.moveloop.usleep = slept(w.scheduler.turn);
        w.moveloop.nomovemsg = None;
        w.arena.actors[biter].movement = 12;
        let events = w.step_menu_requested(ActionAst::Wait);
        if lines(&events).contains(&"The combat suddenly awakens you.") {
            return true;
        }
    }
    false
}

/// C mhitu.c:940 `if (u.usleep && u.usleep < svm.moves && !rn2(10))`:
/// `u.usleep` is the turn of `fall_asleep` (timeout.c:972), so a hit wakes
/// only a heroine put to sleep before this turn.
#[test]
fn a_hit_wakes_only_a_hero_asleep_since_an_earlier_turn() {
    assert!(woken(|turn| turn.max(2) - 1, 300));
    assert!(!woken(|turn| turn, 300));
}

/// C uhitm.c:4311 mhitm_ad_heal: `if (magr->mcan || (Upolyd &&
/// touch_petrifies(pd))) { hitmsg(magr, mattk); return; }`; mondata.h:200
/// touch_petrifies is the cockatrice and the chickatrice.
#[test]
fn a_nurse_only_hits_a_hero_whose_touch_petrifies() {
    let healed = "The nurse hits!  (I hope you don't mind.)";
    for (form, heals) in [
        (M::CHICKATRICE, false),
        (M::COCKATRICE, false),
        (M::GOBLIN, true),
    ] {
        let mut w = heroine();
        w.hero.polymorph = Some(PolymorphForm {
            monster_id: usize::from(form.0),
            hp: 30,
            max_hp: 30,
            duration: 100,
        });
        let nurse = attacker(&mut w, M::NURSE, AttackType::Claw, DamageType::Heal);
        w.arena.actors[nurse].movement = 12;
        let said = lines(&w.step_menu_requested(ActionAst::Wait)).join("|");
        assert_eq!(said.contains(healed), heals, "{said}");
        assert!(said.contains("The nurse hits!"), "{said}");
    }
}

/// C uhitm.c:4475 mhitm_ad_legs: `set_wounded_legs(side, rnd(60 -
/// ACURR(A_DEX)))` (do.c:2426); timeout.c:774-777 WOUNDED_LEGS:
/// `heal_legs(0)`, "Your leg feels better." for one leg (do.c heal_legs).
#[test]
fn a_xans_sting_wounds_a_leg_that_heals_in_time() {
    let mut w = heroine();
    let xan = attacker(&mut w, M::XAN, AttackType::Sting, DamageType::Legs);
    let pid = w.player_id;
    let wounded = |w: &SimulationWorld| w.hero_props.get(Prop::WoundedLegs).intrinsic != 0;
    for _ in 0..200 {
        (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
        w.arena.actors[xan].movement = 12;
        w.step_menu_requested(ActionAst::Wait);
        if wounded(&w) {
            break;
        }
    }
    assert!(wounded(&w));
    w.arena.actors.remove(xan);
    let mut said = Vec::new();
    for _ in 0..60 {
        said.extend(
            lines(&w.step_menu_requested(ActionAst::Wait))
                .iter()
                .map(|l| l.to_string()),
        );
    }
    assert!(!wounded(&w));
    assert_eq!(
        said.iter()
            .filter(|l| l.as_str() == "Your leg feels better.")
            .count(),
        1,
        "{said:?}"
    );
}

/// C zap.c:4432 zhitu's ZT_FIRE: `burn_away_slime()` (timeout.c:451, "The
/// slime that covers you is burned away!"); zap.c:4545 ZT_ACID: `if
/// (!rn2(6)) erode_armor(&gy.youmonst, ERODE_CORRODE)`; uhitm.c:126
/// erode_armor always takes the body armor on its case 2.
#[test]
fn a_fire_ray_burns_the_slime_and_an_acid_ray_corrodes_the_suit() {
    const ZT_FIRE: i32 = 1; // zap.c:46, AD_FIRE - 1
    const ZT_ACID: i32 = 7; // zap.c:52, AD_ACID - 1
    let mut w = heroine();
    let pid = w.player_id;
    let at = w.hero_coord();
    w.hero.afflictions.sliming = Some(SlimingState { turns_remaining: 9 });
    w.arena.actors[pid].hp = 500;
    let mut events = Vec::new();
    w.zhitu(ZT_FIRE, 2, "bolt of fire", at, &mut events);
    assert!(lines(&events).contains(&"The slime that covers you is burned away!"));
    assert!(w.hero.afflictions.sliming.is_none());

    let suit = carry(&mut w, K::PLATE_MAIL, true);
    for _ in 0..300 {
        w.arena.actors[pid].hp = 500;
        w.zhitu(ZT_ACID, 2, "bolt of acid", at, &mut Vec::new());
    }
    assert!(w.arena.items[suit].obj.oeroded2 > 0);
}
