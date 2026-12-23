//! Card L2: the level files whose first command after `level_init` and `level_flags` is
//! `des.map`, replayed against C's traces up to a stub of another card. The compacted traces
//! among them have nothing to compare before their first block ends, so they are not here.

use nethacked_sim::oracle::LevelMode;

use super::levels_l4::assert_agrees;
use super::oracle_levels::replay;

/// The trace and the draws that agree, all of them or up to another card's stub or gap.
const MAPS_FIRST: [(&str, usize); 40] = [
    ("Arc-strt", 782),
    ("Bar-goal", 1020),
    ("Bar-loca", 678),
    ("Bar-strt", 1452),
    ("Cav-goal", 219),
    ("Cav-loca", 708),
    ("Cav-strt", 3),
    ("Hea-strt", 813),
    ("Kni-goal", 523),
    ("Mon-loca", 178),
    ("Mon-strt", 696),
    ("Pri-strt", 945),
    ("Ran-goal", 138),
    ("Ran-loca", 653),
    ("Rog-goal", 7),
    ("Rog-loca", 185),
    ("Rog-strt", 30),
    ("Sam-filb", 273),
    ("Sam-goal", 1013),
    ("Sam-loca", 1142),
    ("Sam-strt", 34),
    ("Wiz-goal", 239),
    ("Wiz-strt", 1841),
    ("Tou-strt", 1253),
    ("bigrm-1", 2871),
    ("fire", 2353),
    ("minend-1", 1088),
    ("minend-2", 799),
    ("minend-3", 5),
    ("minetn-5", 888),
    ("soko1-1", 150),
    ("soko2-1", 169),
    ("soko2-2", 746),
    ("soko3-1", 106),
    ("soko3-2", 86),
    ("soko4-1", 86),
    ("soko4-2", 80),
    ("tower1", 227),
    ("tower2", 206),
    ("tower3", 1527),
];

#[test]
fn files_that_begin_with_a_map_replay_up_to_a_stub() {
    for (name, least) in MAPS_FIRST {
        assert_agrees(name, least);
    }
}

/// Wiz-loca parts where no stub of the draw stands: `flood_fill_rm` (card M2) draws nothing
/// and leaves the irregular region without squares, so `create_door` counts no wall. No stub
/// excuses that. When M2 ports it, this test fails: put Wiz-loca back in `MAPS_FIRST`.
#[test]
fn wiz_loca_parts_at_the_door_of_the_region_not_filled() {
    let report = &replay("splev-Wiz-loca", LevelMode::Load)[0];
    let parted = report.parted.as_deref().unwrap_or_default();
    assert!(parted.contains("at create_door "), "{parted}");
    assert_eq!(report.compared, 748);
    let filled = report
        .stubs
        .iter()
        .any(|s| s.0 == "flood_fill_rm" && s.1 < 748);
    assert!(filled, "{:?}", report.stubs);
}
