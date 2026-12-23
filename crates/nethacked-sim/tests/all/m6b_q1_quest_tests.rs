//! Card Q1: the texts of `quest.lua` where the engine tells of the Quest (C quest.c, questpgr.c).

use nethacked_core::QuestProgress;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::SimulationWorld;
use nethacked_types::Coord;

use crate::elements_tests::lines;

/// A valkyrie who has the Quest kills `n` nemeses, one after the other: what she is told.
fn nemeses_die(n: usize) -> Vec<Vec<String>> {
    let mut w = SimulationWorld::new_with_seed(5);
    w.quest_state.progress = QuestProgress::Assigned;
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
    (0..n).map(one).collect()
}

// C: quest.c nemdead: qt_pager("killed_nemesis"), once
#[test]
fn a_nemesis_dies_with_the_words_of_quest_lua_once() {
    let told = nemeses_die(2);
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
