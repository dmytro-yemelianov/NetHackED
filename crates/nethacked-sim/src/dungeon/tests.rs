use nethacked_arena::DLevel;

use super::{Branch, Dungeon, DungeonDef};
use crate::world::SimulationWorld;

fn lev(dnum: i16, dlevel: i16) -> DLevel {
    DLevel { dnum, dlevel }
}

/// A main dungeon of five levels and a tower of three that climbs from its third.
fn tower() -> Dungeon {
    let def = |depth_start, entry_lev, num_dunlevs| DungeonDef {
        depth_start,
        entry_lev,
        num_dunlevs,
        ..DungeonDef::default()
    };
    Dungeon {
        dungeons: vec![def(1, 1, 5), def(1, 3, 3)],
        branches: vec![Branch {
            end1: lev(0, 3),
            end2: lev(1, 3),
            end1_up: true,
            ..Branch::default()
        }],
        ..Dungeon::default()
    }
}

#[test]
fn queries_read_a_made_dungeon() {
    let mut sim = SimulationWorld::new_with_seed(1);
    assert_eq!(sim.depth(lev(0, 3)), 3);
    assert!(!sim.dungeon.is_made());
    sim.dungeon = tower();
    // C dungeon.c depth, builds_up, Is_branchlev
    assert_eq!(sim.depth(lev(1, 1)), 1);
    assert!(sim.builds_up(lev(1, 2)) && !sim.builds_up(lev(0, 2)));
    assert!(sim.dungeon.branch_at(lev(1, 3)).is_some());
    // get_level: a depth above this dungeon is looked for in its parent
    sim.dungeon.dungeons[1].depth_start = 3;
    assert_eq!(sim.dungeon.get_level(lev(1, 2), 2), lev(0, 2));
    assert_eq!(sim.dungeon.get_level(lev(1, 2), 9), lev(1, 3));
}
