//! Card Q1: the texts of `quest.lua` where the engine tells of the Quest (C quest.c, questpgr.c).

use nethacked_core::QuestProgress;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::Draw;
use nethacked_sim::SimulationWorld;
use nethacked_types::Coord;

use crate::elements_tests::lines;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;

/// A valkyrie whose Quest stands at `progress` kills `n` nemeses, one after the other: what she
/// is told, and where her Quest stands then.
fn nemeses_die(n: usize, progress: QuestProgress) -> (Vec<Vec<String>>, QuestProgress) {
    let mut w = SimulationWorld::new_with_seed(5);
    w.quest_state.progress = progress;
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|m| m.id == Some(M::LORD_SURTUR));
    let hero = w.arena.actors[w.player_id].coord;
    let one = |_| {
        let at = Coord::new_unchecked(hero.x + 1, hero.y);
        let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
        let mut events = Vec::new();
        w.xkilled(mon.unwrap(), 0, &mut events);
        lines(&events)
    };
    let told = (0..n).map(one).collect();
    (told, w.quest_state.progress)
}

// C: quest.c nemdead: qt_pager("killed_nemesis"), once
#[test]
fn a_nemesis_dies_with_the_words_of_quest_lua_once() {
    let (told, _) = nemeses_die(2, QuestProgress::Assigned);
    let words = [
        "A look of surprise and horror appears on Lord Surtur's face.",
        "    \"No!!!  the Orb of Fate has lied to me!  I have been misled!\"",
        "Suddenly, Lord Surtur grasps his head and screams in agony, then dies.",
    ];
    let of_quest = |l: &&String| words.contains(&l.as_str());
    let first: Vec<_> = told[0].iter().filter(of_quest).collect();
    assert_eq!(first, words);
    assert_eq!(told[1].iter().filter(of_quest).count(), 0);
}

// C: quest.c nemdead sets killed_nemesis whatever the leader said; got_quest stays as it was
#[test]
fn a_nemesis_dies_once_for_a_hero_without_the_quest() {
    let (told, progress) = nemeses_die(2, QuestProgress::Unassigned);
    let dies = |l: &&String| l.ends_with("and screams in agony, then dies.");
    let times: Vec<_> = { told.iter() }
        .map(|t| t.iter().filter(dies).count())
        .collect();
    assert_eq!(times, [1, 0]);
    assert_eq!(progress, QuestProgress::Unassigned);
}

// C: mon.c xkilled: artifact_exists(otmp, safe_oname(otmp), FALSE, ONAME_NO_FLAGS), then delobj
#[test]
fn an_artifact_too_big_for_the_dead_can_be_made_again() {
    let mut w = pack::hero();
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|m| m.id == Some(M::JACKAL));
    let at = Coord::new_unchecked(pack::HERE.x + 1, pack::HERE.y);
    let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
    let class = nethacked_data::objclass_of(K::LONG_SWORD).class;
    let before = nethacked_data::ObjIdx::all().take_while(|&i| i != K::LONG_SWORD.obj_index());
    let of_class = before.filter(|&i| nethacked_data::objclass(i).class == class);
    let sword = of_class.map(|i| i64::from(w.oc_prob_at(i))).sum::<i64>() + 1;
    let draws = [
        ("rn2", 6, 0),   // a gift,
        ("rnd", 100, 1), // a weapon,
        ("rnd", 1002, sword),
        ("rnd", 2, 1),
        ("rn2", 11, 1),
        ("rn2", 10, 1),
        ("rn2", 10, 1),
        ("rn2", 20, 0), // an artifact
    ];
    let draw = |(func, arg, result): (&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test mon.c:0".into(),
    };
    w.attach_open_tape(draws.map(draw).into());
    w.xkilled(mon.unwrap(), 0, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
    assert!(w.arena.items.values().all(|i| i.artifact_id.is_none()));
    assert!(w.arena.artifact_history.is_empty());
}
