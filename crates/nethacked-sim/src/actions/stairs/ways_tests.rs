//! The ways between the dungeons that a walk by levels does not take: the portals of the Quest
//! and of Fort Ludios, the stairs up into Sokoban and Vlad's Tower, the Castle's hole into the
//! Valley and the stairs back, the Wizard's Tower.

use super::walk_tests::{faults, hardy, stays};
use super::*;
use crate::mklev::coord_of;
use nethacked_arena::DLevel;
use nethacked_core::ActionAst;
use nethacked_types::{Coord, TrapType};

/// She is on `level`, brought there by a level teleport.
fn put(w: &mut SimulationWorld, level: DLevel) {
    hardy(w);
    let (branch, depth) = (
        crate::teleport::goto::branch_of(level.dnum),
        level.dlevel as usize,
    );
    w.goto_level_by(branch, depth, Arrival::default(), &mut Vec::new());
    arrives(w, level, "teleport");
}

/// She is on `level`, whole, and it can be saved.
fn arrives(w: &mut SimulationWorld, level: DLevel, how: &str) {
    assert_eq!(w.u_uz(), level, "{how}");
    let wrong = faults(w);
    assert!(wrong.is_empty(), "{how} {level:?}: {wrong:?}");
    stays(w, true);
    assert_eq!(w.u_uz(), level, "{how}: a few turns later");
}

fn said(events: &[GameEvent]) -> Vec<&str> {
    let line = |e: &GameEvent| matches!(e, GameEvent::LogMessage { .. });
    let texts = events.iter().filter(|e| line(e));
    texts
        .map(|e| match e {
            GameEvent::LogMessage { text } => text.as_str(),
            _ => "",
        })
        .collect()
}

/// She stands at `at`, held by nothing.
fn stands(w: &mut SimulationWorld, at: Coord) {
    hardy(w);
    if let Some(mon) = w.mon_at(at) {
        w.mongone(mon, &mut Vec::new());
    }
    w.set_ustuck(None);
    w.reset_utrap(false, &mut Vec::new());
    w.u_on_newpos(at);
}

fn portal(w: &SimulationWorld) -> Coord {
    let mut traps = w.level.traps.values();
    let found = traps.find(|t| t.trap_type == TrapType::MagicPortal);
    found.expect("a portal").coord
}

/// The Castle's trap doors are at its east end.
fn trap_door(w: &SimulationWorld) -> Coord {
    let mut traps = w.level.traps.values();
    let found = traps.find(|t| matches!(t.trap_type, TrapType::Hole | TrapType::TrapDoor));
    found.expect("a trap door").coord
}

/// Through the portal of the level she is on, to the one of `to`.
fn by_portal(w: &mut SimulationWorld, to: DLevel) -> Vec<GameEvent> {
    let at = portal(w);
    stands(w, at);
    let mut events = Vec::new();
    w.domagicportal(at, &mut events);
    w.goto_if_scheduled(&mut events);
    let (here, other) = (w.hero_coord(), portal(w));
    // C `u_collide_m`: a monster on the portal, and she steps aside
    let aside = w.mon_at(other).is_some() && here.chebyshev_distance(other) == 1;
    assert!(here == other || aside, "at the other portal: {here:?}");
    arrives(w, to, "portal");
    events
}

/// By the stairs or the ladder, `up` or down, to another dungeon or level `to`.
fn by_stairs(w: &mut SimulationWorld, up: bool, to: DLevel) -> Vec<GameEvent> {
    let leads = |s: &&nethacked_dungeon::Stairway| s.tolev == (to.dnum, to.dlevel) && s.up == up;
    let stway = *w.level.stairs.iter().find(leads).expect("stairs there");
    let mut events = Vec::new();
    for _ in 0..40 {
        stands(w, coord_of(&stway));
        let action = if up {
            ActionAst::Ascend
        } else {
            ActionAst::Descend
        };
        events = w.step_player_action(action);
        if w.u_uz() == to {
            break;
        }
    }
    arrives(w, to, "stairs");
    events
}

fn seeds() -> std::ops::RangeInclusive<u64> {
    let from = |name: &str| std::env::var(name).map_or(1, |n| n.parse().unwrap());
    from("WALK_FROM")..=from("WALK_SEEDS")
}

// C: teleport.c domagicportal; do.c goto_level (portal, Is_knox)
#[test]
fn she_goes_through_the_portals_of_the_quest_and_of_fort_ludios() {
    for seed in seeds() {
        let mut w = SimulationWorld::new_with_seed(seed);
        let quest = *w.dungeon_branch("The Quest");
        put(&mut w, quest.end1);
        by_portal(&mut w, quest.end2);
        by_portal(&mut w, quest.end1);
        // the vault that holds the other portal is on a level C chooses by chance
        let ludios = w.dungeon.topology.knox_level;
        let mut source = w.dungeon_branch("Fort Ludios").end1;
        if usize::try_from(source.dnum).map_or(true, |d| d >= w.dungeon.dungeons.len()) {
            let medusa = w.dungeon.topology.medusa_level;
            for dlevel in 11..medusa.dlevel {
                put(
                    &mut w,
                    DLevel {
                        dnum: medusa.dnum,
                        dlevel,
                    },
                );
                let at = w.hero_coord();
                (0..100).for_each(|_| w.mk_knox_portal(at));
                source = w.dungeon_branch("Fort Ludios").end1;
                if source == w.u_uz() {
                    break;
                }
            }
        }
        put(&mut w, source);
        let events = by_portal(&mut w, ludios);
        let alarm = "You have penetrated a high security area!";
        assert!(said(&events).contains(&alarm), "{:?}", said(&events));
        by_portal(&mut w, source);
        // Croesus lives: the alarm sounds again, and wakes all
        let asleep =
            |w: &SimulationWorld| w.fmon().iter().any(|m| w.arena.actors[*m].mon.msleeping);
        let at = portal(&w);
        stands(&mut w, at);
        let mut events = Vec::new();
        w.domagicportal(at, &mut events);
        w.goto_if_scheduled(&mut events);
        assert!(said(&events).contains(&"An alarm sounds!") && !asleep(&w));
        // and no more once he is dead
        w.ending
            .died
            .insert(nethacked_data::MonsterSpeciesId::CROESUS, 1);
        by_portal(&mut w, source);
        let events = by_portal(&mut w, ludios);
        assert!(!said(&events).contains(&alarm));
    }
}

// C: do.c goto_level (at_stairs, newdungeon: u_on_sstairs)
#[test]
fn she_climbs_into_sokoban_and_vlads_tower_and_back() {
    for seed in seeds() {
        let mut w = SimulationWorld::new_with_seed(seed);
        for name in ["Sokoban", "Vlad's Tower"] {
            let br = *w.dungeon_branch(name);
            put(&mut w, br.end1);
            by_stairs(&mut w, true, br.end2);
            // each level of the branch, to its top, and down again
            for dlevel in (1..br.end2.dlevel).rev() {
                by_stairs(&mut w, true, DLevel { dlevel, ..br.end2 });
            }
            for dlevel in 2..=br.end2.dlevel {
                by_stairs(&mut w, false, DLevel { dlevel, ..br.end2 });
            }
            by_stairs(&mut w, false, br.end1);
        }
    }
}

// C: trap.c fall_through (Is_stronghold: find_hell); do.c goto_level (Inhell)
#[test]
fn she_falls_from_the_castle_into_the_valley_and_climbs_back() {
    for seed in seeds() {
        let mut w = SimulationWorld::new_with_seed(seed);
        let t = w.dungeon.topology;
        put(&mut w, t.stronghold_level);
        assert!(
            w.stairway_find_type_dir(false, false).is_none(),
            "no stairs down"
        );
        let at = trap_door(&w);
        stands(&mut w, at);
        let mut events = Vec::new();
        w.fall_through(true, 0, &mut events);
        w.goto_if_scheduled(&mut events);
        let lines = said(&events);
        let at = lines
            .iter()
            .position(|l| *l == "You arrive at the Valley of the Dead...");
        let odor = "The odor of burnt flesh and decay pervades the air.";
        let at = at.unwrap_or_else(|| panic!("{lines:?}"));
        assert_eq!(
            lines[at + 1..at + 3],
            [odor, "You hear groans and moans everywhere."]
        );
        arrives(&mut w, t.valley_level, "hole");
        by_stairs(&mut w, true, t.stronghold_level);
        // the Castle has no stairs down: she stands where C's u_on_rndspot puts her
        let events = {
            let mut events = Vec::new();
            w.schedule_goto((t.valley_level.dnum, t.valley_level.dlevel), 0, None, None);
            w.goto_if_scheduled(&mut events);
            events
        };
        assert!(
            said(&events).contains(&"You arrive at the Valley of the Dead..."),
            "again"
        );
        // past the Valley no line of its is said
        let below = DLevel {
            dlevel: 2,
            ..t.valley_level
        };
        by_stairs(&mut w, false, below);
        assert_eq!(w.dungeon.dungeons[below.dnum as usize].dunlev_ureached, 2);
        let events = by_stairs(&mut w, true, t.valley_level);
        assert!(!said(&events).contains(&"You arrive at the Valley of the Dead..."));
    }
}

// C: dungeon.c u_on_rndspot; do.c goto_level (was_in_W_tower)
#[test]
fn a_level_teleport_leads_her_beside_the_wizards_tower_or_within_it() {
    for seed in seeds() {
        let mut w = SimulationWorld::new_with_seed(seed);
        let t = w.dungeon.topology;
        for level in [t.wiz1_level, t.wiz2_level, t.wiz3_level] {
            put(&mut w, level);
            assert!(!w.in_w_tower_at(w.hero_coord()), "outside: {level:?}");
        }
        // from within it she stays within
        let up = w.level.stairs.iter().find(|s| s.isladder);
        let at = coord_of(up.expect("the tower's ladder"));
        stands(&mut w, at);
        assert!(w.in_w_tower_at(at));
        put(&mut w, t.wiz2_level);
        assert!(w.in_w_tower_at(w.hero_coord()));
    }
}
