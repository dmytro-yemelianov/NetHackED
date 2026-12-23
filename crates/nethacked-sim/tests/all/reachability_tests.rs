//! The monsters of a new level stand each on a square of its own.

use nethacked_sim::SimulationWorld;
use nethacked_types::BranchId;

#[test]
fn spawned_monsters_are_never_stacked() {
    let cases = [
        (BranchId::GnomishMines, 1usize),
        (BranchId::GnomishMines, 5),
        (BranchId::Gehennom, 1),
        (BranchId::Gehennom, 3),
        (BranchId::Gehennom, 5),
        (BranchId::Quest, 2),
        (BranchId::Gehennom, 6),
        (BranchId::GnomishMines, 3),
        (BranchId::Quest, 1),
        (BranchId::Quest, 3),
        (BranchId::DungeonsOfDoom, 2),
    ];
    for seed in 0..50u64 {
        for (branch, depth) in cases {
            let mut sim = SimulationWorld::new_with_seed(seed);
            let pre: Vec<_> = sim.arena.actors.keys().collect();
            sim.current_branch = branch;
            sim.depth = depth;
            sim.unpack_or_generate_level(branch, depth);
            let mut seen = std::collections::HashSet::new();
            for (id, a) in sim.arena.actors.iter() {
                if pre.contains(&id) {
                    continue;
                }
                assert!(
                    seen.insert(a.coord),
                    "{branch:?} d{depth} seed {seed}: stacked at {:?}",
                    a.coord
                );
            }
        }
    }
}
