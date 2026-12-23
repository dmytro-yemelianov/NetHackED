//! Card L2: the level files whose first command after `level_init` and `level_flags` is
//! `des.map`, replayed against C's traces up to a stub of another card. The compacted traces
//! among them have nothing to compare before their first block ends, so they are not here.

use nethacked_sim::oracle::LevelMode;

use super::oracle_levels::{assert_replays, replay};

/// The trace and the draws that agree before another card's stub.
const MAPS_FIRST: [(&str, usize); 40] = [
    ("Arc-strt", 3),
    ("Bar-goal", 3),
    ("Bar-loca", 3),
    ("Bar-strt", 3),
    ("Cav-goal", 3),
    ("Cav-loca", 3),
    ("Cav-strt", 3),
    ("Hea-strt", 3),
    ("Kni-goal", 3),
    ("Mon-loca", 3),
    ("Mon-strt", 3),
    ("Pri-strt", 3),
    ("Ran-goal", 3),
    ("Ran-loca", 3),
    ("Rog-goal", 3),
    ("Rog-loca", 3),
    ("Rog-strt", 3),
    ("Sam-filb", 3),
    ("Sam-goal", 4),
    ("Sam-loca", 3),
    ("Sam-strt", 3),
    ("Tou-strt", 3),
    ("Wiz-goal", 3),
    ("Wiz-strt", 3),
    ("bigrm-1", 6),
    ("fire", 3),
    ("minend-1", 9),
    ("minend-2", 8),
    ("minend-3", 5),
    ("minetn-5", 6),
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
