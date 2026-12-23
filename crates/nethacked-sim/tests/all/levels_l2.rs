//! Card L2: the level files whose first command after `level_init` and `level_flags` is
//! `des.map`, replayed against C's traces up to a stub of another card. The compacted traces
//! among them have nothing to compare before their first block ends, so they are not here.

use super::levels_l4::assert_agrees;

/// The trace and the draws that agree, all of them or up to another card's stub or gap.
const MAPS_FIRST: [(&str, usize); 41] = [
    ("Arc-strt", 784),
    ("Bar-goal", 1020),
    ("Bar-loca", 678),
    ("Bar-strt", 1454),
    ("Cav-goal", 219),
    ("Cav-loca", 708),
    ("Cav-strt", 462),
    ("Hea-strt", 813),
    ("Kni-goal", 523),
    ("Mon-loca", 178),
    ("Mon-strt", 696),
    ("Pri-strt", 947),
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
    ("Wiz-loca", 882),
    ("Wiz-strt", 1843),
    ("Tou-strt", 1255),
    ("bigrm-1", 2873),
    ("fire", 2355),
    ("minend-1", 1088),
    ("minend-2", 799),
    ("minend-3", 2521),
    ("minetn-5", 888),
    ("soko1-1", 150),
    ("soko2-1", 169),
    ("soko2-2", 746),
    ("soko3-1", 106),
    ("soko3-2", 86),
    ("soko4-1", 88),
    ("soko4-2", 82),
    ("tower1", 227),
    ("tower2", 206),
    ("tower3", 1529),
];

#[test]
fn files_that_begin_with_a_map_replay_up_to_a_stub() {
    for (name, least) in MAPS_FIRST {
        assert_agrees(name, least);
    }
}
