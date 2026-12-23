//! The branch an entry of the overview remembers.

use nethacked_arena::DLevel;
use nethacked_types::Coord;

use crate::teleport::goto::branch_of;
use crate::world::SimulationWorld;

/// The overview's line of the way from `lev` to another dungeon.
fn way(w: &mut SimulationWorld, lev: DLevel) -> Option<String> {
    let rows = w.overview_rows(-1, 0);
    let at = rows.iter().position(|r| r.level == Some(lev))?;
    let of_level = rows[at + 1..].iter().take_while(|r| r.level.is_none());
    let mut texts = of_level.map(|r| r.text.trim_start().to_string());
    texts.find(|t| t.contains(" to "))
}

/// C keeps a pointer to the branch, so Fort Ludios's, taken from the end of the list and put
/// among the others, changes no entry.
// C: dungeon.c recbranch_mapseen, insert_branch; mklev.c mk_knox_portal
#[test]
fn a_branch_remembered_stays_the_same_when_ludios_is_placed() {
    // the first seed whose Quest leaves room above it for the portal's level
    let quest = |w: &SimulationWorld| w.dungeon_branch("The Quest").end1;
    let mut w = (1..).map(SimulationWorld::new_with_seed);
    let mut w = w.find(|w| quest(w).dlevel > 12).expect("a seed");
    let gehennom = *w.dungeon_branch("Gehennom");
    let to_quest = *w.dungeon_branch("The Quest");
    for br in [gehennom, to_quest] {
        w.init_mapseen(br.end1);
        w.recbranch_mapseen(br.end1, br.end2);
    }
    let told = |w: &mut SimulationWorld| [gehennom, to_quest].map(|br| way(w, br.end1));
    let before = told(&mut w);
    assert!(
        before[1].as_ref().is_some_and(|t| t.contains("The Quest")),
        "{before:?}"
    );
    assert!(
        before[0].as_ref().is_some_and(|t| t.contains("Gehennom")),
        "{before:?}"
    );

    let free = (11..to_quest.end1.dlevel).map(|dlevel| DLevel { dnum: 0, dlevel });
    let free = free.into_iter().find(|l| w.dungeon.branch_at(*l).is_none());
    let free = free.expect("a level without a branch");
    (w.current_branch, w.depth) = (branch_of(free.dnum), free.dlevel as usize);
    let at = |w: &SimulationWorld| w.dungeon_branch("Fort Ludios").end1;
    for _ in 0..100 {
        w.mk_knox_portal(Coord::new_unchecked(40, 10));
    }
    assert_eq!(at(&w), free, "one time in three");
    assert_eq!(told(&mut w), before);

    let save = w.to_save_json().unwrap();
    let loaded = SimulationWorld::from_save_json(&save, w.ruleset.clone(), &w.ruleset_ref);
    assert_eq!(told(&mut loaded.unwrap()), before);
}
