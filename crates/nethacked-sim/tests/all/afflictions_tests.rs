//! Card D2: the handlers of bodies and afflictions (C uhitm.c), the
//! statue of a petrified monster (mon.c monstone) and the hero's fatal
//! timers (potion.c make_stoned, make_sick; timeout.c nh_timeout).

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld, WornMask};
use nethacked_types::{Attack, AttackType, DamageType};

use crate::elements_tests::{carry, draw, lines, naked, replay_rows};

/// C's `adtyp` of a handler of D2.
fn d2_type(handler: &str) -> Option<DamageType> {
    Some(match handler {
        "drst" => DamageType::DrainStr,
        "drli" => DamageType::DrainLife,
        "ston" => DamageType::Stone,
        "slee" => DamageType::Sleep,
        "plys" => DamageType::Paralyze,
        "slow" => DamageType::Slow,
        "conf" => DamageType::Confuse,
        "stun" => DamageType::Stun,
        "blnd" => DamageType::Blind,
        "slim" => DamageType::Slime,
        "deth" => DamageType::Death,
        _ => return None,
    })
}

/// The rows that cannot agree yet, by case: none since Q2 ported trap.c
/// `minstapetrify` (348, 350, the hero's touch).
const UNMATCHED: [usize; 0] = [];

#[test]
fn the_mhitm_rows_of_the_eleven_handlers_agree_with_c() {
    let (n, bad) = replay_rows(d2_type);
    assert_eq!(n, 11 * 12);
    let case = |line: &String| line.split(' ').nth(1).and_then(|c| c.parse().ok());
    let cases: Vec<usize> = bad.iter().filter_map(case).collect();
    assert_eq!(
        cases,
        UNMATCHED,
        "{} of {n} rows differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

fn attack(at: AttackType, ad: DamageType) -> Attack {
    Attack { at, ad, n: 1, d: 6 }
}

fn monster(w: &mut SimulationWorld, name: &str) -> ActorId {
    let here = w.hero_coord();
    w.spawn_monster_by_name(name, here).unwrap()
}

/// Each line with the turn it came on (the last `TurnAdvanced` before it).
fn lines_by_turn(events: &[GameEvent], turn: &mut u64, out: &mut Vec<(u64, String)>) {
    for e in events {
        match e {
            GameEvent::TurnAdvanced { turn: t } => *turn = *t,
            GameEvent::LogMessage { text } => out.push((*turn, text.clone())),
            _ => {}
        }
    }
}

/// Waits until the hero dies, at most `turns` turns; the lines by turn.
/// The rests are forced (C `m.`): do.c cmd_safety_prevention refuses a
/// plain one while `danger_uprops` (stoned, slimed, strangled, sick).
fn wait_to_death(w: &mut SimulationWorld, turns: u64) -> Vec<(u64, String)> {
    let (start, mut turn, mut out) = (w.scheduler.turn, w.scheduler.turn, Vec::new());
    while !w.arena.actors[w.player_id].is_dead && w.scheduler.turn < start + turns {
        let events = w.step_menu_requested(ActionAst::Wait);
        lines_by_turn(&events, &mut turn, &mut out);
    }
    out.into_iter().map(|(t, l)| (t - start, l)).collect()
}

/// uhitm.c mhitm_ad_ston (mhitu): `rn2(3)` hisses, `rn2(10)` stones;
/// do_stone_u starts `make_stoned(5L, ...)`.
#[test]
fn a_cockatrice_hiss_starts_five_turns_of_stoning() {
    let mut w = naked();
    let pid = w.player_id;
    let cockatrice = monster(&mut w, "cockatrice");
    w.attach_tape(vec![draw("rn2", &[3], 0), draw("rn2", &[10], 0)]);
    let mut mhm = MhitmData::default();
    let mut events = Vec::new();
    let touch = attack(AttackType::Touch, DamageType::Stone);
    w.mhitm_adtyping(cockatrice, &touch, pid, &mut mhm, &mut events);
    assert_eq!(w.tape_left(), 0);
    let said = lines(&events);
    assert!(
        said.contains(&"You hear the cockatrice's hissing!".into()),
        "{said:?}"
    );
    assert_eq!(w.stoned_left(), 5);
    assert!(mhm.done);
}

/// timeout.c stoned_dialogue: `stoned_texts[SIZE - i]` while `Stoned` is
/// `i`, before nh_timeout counts it down; at 0 the hero is a statue.
#[test]
fn the_lines_of_stoning_come_on_c_turns() {
    let mut w = naked();
    let mut events = Vec::new();
    w.make_stoned(5, None, 0, None, &mut events);
    let said = wait_to_death(&mut w, 8);
    let want = [
        (1, "You are slowing down."),
        (2, "Your limbs are stiffening."),
        (3, "Your limbs have turned to stone."),
        (4, "You have turned to stone."),
        (5, "You are a statue."),
    ];
    for (turn, line) in want {
        assert!(
            said.contains(&(turn, line.to_string())),
            "{line} on turn {turn}: {said:?}"
        );
    }
    assert!(w.arena.actors[w.player_id].is_dead);
    assert_eq!(w.stoned_left(), 0);
}

/// mon.c monstone: the pack goes into the statue, made of the monster. C
/// takes the pack from the head of `minvent`, places what resists
/// (`obj_resists(obj, 0, 0)`, the invocation tools) on the floor, stacks the
/// rest on `oldminvent` and pops it into the statue: the statue keeps the
/// pack's order and the floor gets the resisting ones in it, newest on top.
#[test]
fn a_monster_turned_to_stone_leaves_a_statue_with_its_pack() {
    let mut w = naked();
    let lord = monster(&mut w, "gnome lord");
    let at = w.arena.actors[lord].coord;
    for (_, item) in w.arena.items.iter_mut() {
        if item.location == ItemLocation::CarriedBy(lord) {
            item.location = ItemLocation::Limbo;
        }
    }
    let kinds = [
        K::BELL_OF_OPENING,
        K::DAGGER,
        K::CANDELABRUM_OF_INVOCATION,
        K::ARROW,
        K::FOOD_RATION,
    ];
    let mut events = Vec::new();
    for kind in kinds {
        let obj = carry(&mut w, kind, 1);
        w.add_to_minv(lord, obj, &mut events);
    }
    let named = |w: &SimulationWorld, ids: &[nethacked_arena::ItemId]| -> Vec<Option<K>> {
        ids.iter().map(|id| w.otyp(*id)).collect()
    };
    w.monstone(lord, &mut events);
    assert!(w.arena.actors.get(lord).is_none_or(|m| m.is_dead));
    let statue = w
        .arena
        .items
        .iter()
        .find(|(id, i)| i.location == ItemLocation::Floor(at) && w.otyp(*id) == Some(K::STATUE))
        .map(|(id, _)| id)
        .expect("a statue where it stood");
    let inside = nethacked_arena::chain(&w.arena.items, &ItemLocation::InContainer(statue));
    let want = [Some(K::FOOD_RATION), Some(K::ARROW), Some(K::DAGGER)];
    assert_eq!(named(&w, &inside), want);
    let floor = nethacked_arena::chain(&w.arena.items, &ItemLocation::Floor(at));
    let fell: Vec<_> = (named(&w, &floor).into_iter())
        .filter(|k| matches!(k, Some(K::BELL_OF_OPENING | K::CANDELABRUM_OF_INVOCATION)))
        .collect();
    let want = [Some(K::BELL_OF_OPENING), Some(K::CANDELABRUM_OF_INVOCATION)];
    assert_eq!(fell, want);
}

/// C mon.c mon_to_stone, newcham (mon.c:5522-5531): a golem stoned in the
/// monsters' turn takes stock in its new form, and a scare monster scroll
/// under the hero beside it sends it fleeing for rn1(9, 2) turns.
#[test]
fn a_golem_stoned_in_the_monsters_turn_flees_a_scare_monster_scroll() {
    for mon_moving in [true, false] {
        let mut w = naked();
        let here = w.hero_coord();
        let scroll = carry(&mut w, K::SCR_SCARE_MONSTER, 1);
        w.arena.items[scroll].location = ItemLocation::Floor(here);
        let golem = monster(&mut w, "flesh golem");
        let m = &mut w.arena.actors[golem];
        (m.is_peaceful, m.is_tame) = (false, false);
        (m.mon.mux, m.mon.muy) = (here.x as i16, here.y as i16);
        w.attack.mon_moving = mon_moving;
        assert!(w.mon_to_stone(golem, &mut Vec::new()));
        let m = &w.arena.actors[golem];
        assert_eq!(m.is_fleeing, mon_moving);
        let want = if mon_moving { 2..=10 } else { 0..=0 };
        assert!(want.contains(&m.mon.mfleetim), "{}", m.mon.mfleetim);
    }
}

/// uhitm.c mhitm_mgc_atk_negated: a cloak's MC1 stops the attack when
/// `rn2(10) < 3`, three rolls of ten; else `rn2(8)` asks for the poison.
#[test]
fn a_cloak_stops_poison_as_often_as_c() {
    let mut w = naked();
    let pid = w.player_id;
    let cloak = carry(&mut w, K::ORCISH_CLOAK, 1);
    w.setworn(Some(cloak), WornMask::W_ARMC);
    let ant = monster(&mut w, "soldier ant");
    let sting = attack(AttackType::Sting, DamageType::DrainStr);
    let mut stopped = 0;
    for roll in 0..10 {
        let mut tape = vec![draw("rn2", &[10], roll)];
        if roll >= 3 {
            tape.push(draw("rn2", &[8], 1));
        } else {
            stopped += 1;
        }
        w.attach_tape(tape);
        let mut mhm = MhitmData::default();
        let mut events = Vec::new();
        w.mhitm_adtyping(ant, &sting, pid, &mut mhm, &mut events);
        assert_eq!(w.tape_left(), 0, "rn2(10)={roll}");
    }
    assert_eq!(stopped, 3);
}

/// timeout.c nh_timeout SICK: an illness (SICK_NONVOMITABLE) kills when
/// the timer runs out, with "You are at Death's door." at 3.
#[test]
fn sickness_kills_on_its_turn() {
    let mut w = naked();
    let mut events = Vec::new();
    w.make_sick(3, None, true, 2, &mut events); // C SICK_NONVOMITABLE
    assert_eq!(lines(&events), ["You feel deathly sick."]);
    let said = wait_to_death(&mut w, 6);
    assert!(
        said.contains(&(1, "You are at Death's door.".into())),
        "{said:?}"
    );
    assert!(
        said.contains(&(3, "You die from your illness.".into())),
        "{said:?}"
    );
    assert!(w.arena.actors[w.player_id].is_dead);
    assert!(!said.iter().any(|(t, _)| *t > 3), "{said:?}");
}

/// mhitu.c mpoisons_subj (F17): AT_WEAP with a poisoned `MON_WEP` is the
/// "weapon", else the "attack".
#[test]
fn a_monsters_poisoned_weapon_is_called_weapon() {
    for poisoned in [true, false] {
        let mut w = naked();
        let pid = w.player_id;
        let orc = monster(&mut w, "hill orc");
        let dagger = carry(&mut w, K::ORCISH_DAGGER, 1);
        w.arena.items[dagger].location = ItemLocation::CarriedBy(orc);
        w.arena.items[dagger].poisoned = poisoned;
        w.arena.actors[orc].mon.mw = Some(dagger);
        // the negation roll, then the poison's
        w.attach_open_tape(vec![draw("rn2", &[10], 5), draw("rn2", &[8], 0)]);
        let mut mhm = MhitmData::default();
        let mut events = Vec::new();
        let hit = attack(AttackType::Weapon, DamageType::DrainStr);
        w.mhitm_adtyping(orc, &hit, pid, &mut mhm, &mut events);
        let subj = if poisoned { "weapon" } else { "attack" };
        let want = format!("The hill orc's {subj} was poisoned!");
        let said = lines(&events);
        assert!(said.contains(&want), "{said:?}");
    }
}

/// uhitm.c mhitm_ad_phys (F153): a monster's poisoned weapon poisons the
/// hero on a to-hit roll of 5 or less, and not above.
#[test]
fn a_poisoned_blade_poisons_on_a_low_roll() {
    for (dieroll, poisons) in [(5, true), (6, false)] {
        let mut w = naked();
        let pid = w.player_id;
        let orc = monster(&mut w, "hill orc");
        let dagger = carry(&mut w, K::ORCISH_DAGGER, 1);
        w.arena.items[dagger].location = ItemLocation::CarriedBy(orc);
        w.arena.items[dagger].poisoned = true;
        w.arena.actors[orc].mon.mw = Some(dagger);
        w.attach_raw(vec![7; 64]);
        w.attack.mhitu_dieroll = dieroll;
        let (mut mhm, mut events) = (MhitmData::default(), Vec::new());
        let hit = attack(AttackType::Weapon, DamageType::Phys);
        w.mhitm_adtyping(orc, &hit, pid, &mut mhm, &mut events);
        let said = lines(&events);
        let want = "The hill orc's weapon was poisoned!".to_string();
        assert_eq!(said.contains(&want), poisons, "{said:?}");
    }
}

#[test]
fn stoning_survives_save_and_load() {
    let mut w = naked();
    let mut events = Vec::new();
    w.make_stoned(3, None, 0, None, &mut events);
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(back.stoned_left(), 3);
}
