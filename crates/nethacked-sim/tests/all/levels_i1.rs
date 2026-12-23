//! Card I1, the gate tests of wave 1: every `splev-*`, `maze-*` and `zoo-*` trace replayed
//! whole, a test for each file; every level file of the game loaded at its own place; and the
//! errors of a broken file.

use nethacked_sim::oracle::LevelMode;

use super::levels_l4::assert_agrees;
use super::levels_m2::assert_ransacked;
use super::oracle_levels::{assert_replays, names, replay};

/// A test for each level file's trace: C's draws, `least` of them at least, and C's level,
/// by the one check of the levels tests.
macro_rules! files {
    ($($test:ident: $name:literal, $least:literal;)*) => {
        const FILES: &[&str] = &[$($name),*];
        $(
            #[test]
            fn $test() {
                assert_agrees($name, $least);
            }
        )*
    };
}

/// Orcish Town: `makemaz` ransacks it before `load_special`.
macro_rules! ransacked {
    ($($test:ident: $name:literal;)*) => {
        const RANSACKED: &[&str] = &[$($name),*];
        $(
            #[test]
            fn $test() {
                assert_ransacked($name);
            }
        )*
    };
}

/// A test for each maze (`makemaz`'s own) and each special room (`mklev`), whole.
macro_rules! whole {
    ($list:ident, $mode:expr, $($test:ident: $name:literal;)*) => {
        const $list: &[&str] = &[$($name),*];
        $(
            #[test]
            fn $test() {
                assert_replays($name, $mode, true, 0);
            }
        )*
    };
}

macro_rules! mazes {
    ($($t:tt)*) => { whole!(MAZES, LevelMode::Steps, $($t)*); };
}

macro_rules! rooms {
    ($($t:tt)*) => { whole!(ROOMS, LevelMode::Mklev, $($t)*); };
}

files! {
    splev_arc_fila: "Arc-fila", 3209;
    splev_arc_filb: "Arc-filb", 115;
    splev_arc_goal: "Arc-goal", 132;
    splev_arc_loca: "Arc-loca", 128;
    splev_arc_strt: "Arc-strt", 784;
    splev_bar_fila: "Bar-fila", 1417;
    splev_bar_filb: "Bar-filb", 1942;
    splev_bar_goal: "Bar-goal", 1020;
    splev_bar_loca: "Bar-loca", 678;
    splev_bar_strt: "Bar-strt", 1454;
    splev_cav_fila: "Cav-fila", 2101;
    splev_cav_filb: "Cav-filb", 2250;
    splev_cav_goal: "Cav-goal", 219;
    splev_cav_loca: "Cav-loca", 708;
    splev_cav_strt: "Cav-strt", 462;
    splev_hea_fila: "Hea-fila", 2193;
    splev_hea_filb: "Hea-filb", 1993;
    splev_hea_goal: "Hea-goal", 1887;
    splev_hea_loca: "Hea-loca", 1960;
    splev_hea_strt: "Hea-strt", 813;
    splev_kni_fila: "Kni-fila", 1983;
    splev_kni_filb: "Kni-filb", 2173;
    splev_kni_goal: "Kni-goal", 523;
    splev_kni_loca: "Kni-loca", 2481;
    splev_kni_strt: "Kni-strt", 2043;
    splev_mon_fila: "Mon-fila", 621;
    splev_mon_filb: "Mon-filb", 186;
    splev_mon_goal: "Mon-goal", 1978;
    splev_mon_loca: "Mon-loca", 178;
    splev_mon_strt: "Mon-strt", 696;
    splev_pri_fila: "Pri-fila", 942;
    splev_pri_filb: "Pri-filb", 700;
    splev_pri_goal: "Pri-goal", 2219;
    splev_pri_loca: "Pri-loca", 1411;
    splev_pri_strt: "Pri-strt", 947;
    splev_ran_fila: "Ran-fila", 2084;
    splev_ran_filb: "Ran-filb", 2100;
    splev_ran_goal: "Ran-goal", 138;
    splev_ran_loca: "Ran-loca", 653;
    splev_ran_strt: "Ran-strt", 3854;
    splev_rog_fila: "Rog-fila", 1620;
    splev_rog_filb: "Rog-filb", 703;
    splev_rog_goal: "Rog-goal", 7;
    splev_rog_loca: "Rog-loca", 185;
    splev_rog_strt: "Rog-strt", 30;
    splev_sam_fila: "Sam-fila", 1936;
    splev_sam_filb: "Sam-filb", 273;
    splev_sam_goal: "Sam-goal", 1013;
    splev_sam_loca: "Sam-loca", 1142;
    splev_sam_strt: "Sam-strt", 34;
    splev_tou_fila: "Tou-fila", 2399;
    splev_tou_filb: "Tou-filb", 1792;
    splev_tou_goal: "Tou-goal", 79;
    splev_tou_loca: "Tou-loca", 170;
    splev_tou_strt: "Tou-strt", 1255;
    splev_val_fila: "Val-fila", 1993;
    splev_val_filb: "Val-filb", 2193;
    splev_val_goal: "Val-goal", 2488;
    splev_val_loca: "Val-loca", 2228;
    splev_val_strt: "Val-strt", 590;
    splev_wiz_fila: "Wiz-fila", 849;
    splev_wiz_filb: "Wiz-filb", 194;
    splev_wiz_goal: "Wiz-goal", 239;
    splev_wiz_loca: "Wiz-loca", 882;
    splev_wiz_strt: "Wiz-strt", 1843;
    splev_air: "air", 2064;
    splev_asmodeus: "asmodeus", 1684;
    splev_astral: "astral", 2223;
    splev_baalz: "baalz", 3207;
    splev_bigrm_1: "bigrm-1", 2873;
    splev_bigrm_10: "bigrm-10", 3497;
    splev_bigrm_11: "bigrm-11", 7029;
    splev_bigrm_12: "bigrm-12", 3520;
    splev_bigrm_13: "bigrm-13", 3483;
    splev_bigrm_2: "bigrm-2", 3542;
    splev_bigrm_3: "bigrm-3", 3289;
    splev_bigrm_4: "bigrm-4", 3438;
    splev_bigrm_5: "bigrm-5", 3479;
    splev_bigrm_6: "bigrm-6", 3624;
    splev_bigrm_7: "bigrm-7", 3728;
    splev_bigrm_7_flip1: "bigrm-7-flip1", 3856;
    splev_bigrm_7_flip2: "bigrm-7-flip2", 3568;
    splev_bigrm_7_flip3: "bigrm-7-flip3", 3782;
    splev_bigrm_8: "bigrm-8", 3310;
    splev_bigrm_9: "bigrm-9", 2805;
    splev_castle: "castle", 11926;
    splev_castle_flip2: "castle-flip2", 7218;
    splev_earth: "earth", 1469;
    splev_fakewiz1: "fakewiz1", 3489;
    splev_fakewiz2: "fakewiz2", 6822;
    splev_fire: "fire", 2355;
    splev_hellfill: "hellfill", 4017;
    splev_juiblex: "juiblex", 433;
    splev_knox: "knox", 1719;
    splev_medusa_1: "medusa-1", 4736;
    splev_medusa_1_flip1: "medusa-1-flip1", 5293;
    splev_medusa_1_flip2: "medusa-1-flip2", 5215;
    splev_medusa_1_flip3: "medusa-1-flip3", 8971;
    splev_medusa_2: "medusa-2", 6138;
    splev_medusa_3: "medusa-3", 3406;
    splev_medusa_4: "medusa-4", 4441;
    splev_minefill: "minefill", 2485;
    splev_minend_1: "minend-1", 1088;
    splev_minend_2: "minend-2", 799;
    splev_minend_3: "minend-3", 2521;
    splev_minetn_2: "minetn-2", 1322;
    splev_minetn_3: "minetn-3", 1159;
    splev_minetn_4: "minetn-4", 1610;
    splev_minetn_5: "minetn-5", 888;
    splev_minetn_6: "minetn-6", 3477;
    splev_minetn_7: "minetn-7", 1302;
    splev_oracle: "oracle", 1985;
    splev_orcus: "orcus", 4710;
    splev_sanctum: "sanctum", 814;
    splev_soko1_1: "soko1-1", 150;
    splev_soko1_1_flip1: "soko1-1-flip1", 134;
    splev_soko1_1_flip2: "soko1-1-flip2", 276;
    splev_soko1_1_flip3: "soko1-1-flip3", 152;
    splev_soko1_2: "soko1-2", 157;
    splev_soko2_1: "soko2-1", 169;
    splev_soko2_2: "soko2-2", 746;
    splev_soko3_1: "soko3-1", 106;
    splev_soko3_2: "soko3-2", 86;
    splev_soko4_1: "soko4-1", 88;
    splev_soko4_2: "soko4-2", 82;
    splev_tower1: "tower1", 227;
    splev_tower2: "tower2", 206;
    splev_tower3: "tower3", 1529;
    splev_valley: "valley", 53;
    splev_water: "water", 737;
    splev_wizard1: "wizard1", 3190;
    splev_wizard2: "wizard2", 2942;
    splev_wizard3: "wizard3", 4001;
}

ransacked! {
    splev_minetn_1: "minetn-1";
    splev_minetn_1_flip1: "minetn-1-flip1";
    splev_minetn_1_flip2: "minetn-1-flip2";
    splev_minetn_1_flip3: "minetn-1-flip3";
}

mazes! {
    maze_01: "maze-01";
    maze_02: "maze-02";
    maze_03: "maze-03";
    maze_04: "maze-04";
    maze_05: "maze-05";
    maze_06: "maze-06";
    maze_07: "maze-07";
    maze_08: "maze-08";
}

rooms! {
    zoo_anthole: "zoo-anthole";
    zoo_barracks: "zoo-barracks";
    zoo_beehive: "zoo-beehive";
    zoo_cocknest: "zoo-cocknest";
    zoo_leprehall: "zoo-leprehall";
    zoo_morgue: "zoo-morgue";
    zoo_shop: "zoo-shop";
    zoo_swamp: "zoo-swamp";
    zoo_temple: "zoo-temple";
}

/// A special room whose level parts from C: at draw `at`, where C has `c` and the engine
/// `rust`. These are findings, with the owner of the gap.
#[track_caller]
fn assert_parts(name: &str, at: usize, rust: &str) {
    for report in replay(name, LevelMode::Mklev) {
        let why = report.parted.expect("the finding is gone: take it out");
        assert!(report.panic.is_none(), "{name}");
        assert_eq!(report.compared, at, "{name}: {why}");
        assert!(why.contains(rust), "{name}: {why}");
    }
}

/// C draws `random_engraving` (engrave.c:57) for the graffiti of an ordinary room
/// (mklev.c fill_ordinary_room), the engine does not (mklev/ordinary.rs, M7).
#[test]
fn zoo_court() {
    assert_parts("zoo-court", 880, "random_engraving");
}

/// The same; the trace holds it in a hashed run, a recording without it names it.
#[test]
fn zoo_zoo() {
    assert_parts("zoo-zoo", 992, "mklev/ordinary.rs");
}

#[test]
fn every_trace_of_a_level_file_a_maze_and_a_special_room_has_its_test() {
    let mut files: Vec<String> = FILES
        .iter()
        .chain(RANSACKED)
        .map(|n| format!("splev-{n}"))
        .collect();
    files.sort();
    assert_eq!(files, names("splev-"));
    assert_eq!(MAZES, names("maze-"));
    let mut rooms: Vec<&str> = ROOMS
        .iter()
        .copied()
        .chain(["zoo-court", "zoo-zoo"])
        .collect();
    rooms.sort_unstable();
    assert_eq!(rooms, names("zoo-"));
}
