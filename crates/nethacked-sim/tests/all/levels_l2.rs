//! Card L2: the level files whose first command after `level_init` and `level_flags` is
//! `des.map`, replayed against C's traces up to a stub of another card. The compacted traces
//! among them have nothing to compare before their first block ends, so they are not here.

use nethacked_sim::oracle::LevelMode;

use super::oracle_levels::assert_replays;

/// The trace and the draws that agree before another card's stub. Not here, as they part after
/// the stub and not at it: Cav-loca, Ran-loca, Sam-filb, bigrm-1 and minend-3, where C's place
/// of an object agrees with that of the engine's next trap (lspo_object, E1), and Wiz-loca,
/// where a door is put on a room without its bounds (flood_fill_rm). Tou-strt and
/// minetn-5 are not here until card L4 fills `create_monster`: the draw after that stub is
/// find_montype's `rn2(2)`, which the flip's `rn2(2)` meets by accident, so that the replay
/// parts one draw late.
const MAPS_FIRST: [(&str, usize); 33] = [
    ("Arc-strt", 3),
    ("Bar-goal", 3),
    ("Bar-loca", 3),
    ("Bar-strt", 3),
    ("Cav-goal", 3),
    ("Cav-strt", 3),
    ("Hea-strt", 3),
    ("Kni-goal", 3),
    ("Mon-loca", 3),
    ("Mon-strt", 3),
    ("Pri-strt", 3),
    ("Ran-goal", 3),
    ("Rog-goal", 3),
    ("Rog-loca", 3),
    ("Rog-strt", 3),
    ("Sam-goal", 4),
    ("Sam-loca", 3),
    ("Sam-strt", 3),
    ("Wiz-goal", 3),
    ("Wiz-strt", 3),
    ("fire", 3),
    ("minend-1", 9),
    ("minend-2", 8),
    ("soko1-1", 3),
    ("soko2-1", 3),
    ("soko2-2", 3),
    ("soko3-1", 3),
    ("soko3-2", 3),
    ("soko4-1", 3),
    ("soko4-2", 3),
    ("tower1", 8),
    ("tower2", 12),
    ("tower3", 3),
];

#[test]
fn files_that_begin_with_a_map_replay_up_to_a_stub() {
    for (name, least) in MAPS_FIRST {
        assert_replays(&format!("splev-{name}"), LevelMode::Load, false, least);
    }
}
