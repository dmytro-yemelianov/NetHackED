//! Card C2: the game's own `makelevel`. Every level of C's own `mklev` is made again from C's
//! draws, and the whole of it must be C's: the themed rooms, and ordinary levels at their place
//! in C's dungeon.

use nethacked_sim::events::GameEvent;
use nethacked_sim::oracle::{replay_level_with, LevelMode, Reach};
use nethacked_sim::world::SimulationWorld;

use super::oracle_levels::{names, raws, trace};

/// What the script of a trace asked C's `nh.debug_themerm` for: the room, or the filling.
fn asked(name: &str, key: &str) -> Option<String> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/oracle/scenarios"
    );
    let script = std::fs::read_to_string(format!("{dir}/{name}.script")).expect("the script");
    let key = format!("@{key} ");
    let mut lines = script.lines();
    lines.find_map(|l| l.strip_prefix(&key).map(str::to_string))
}

/// The two traces with a lamp that burns: the oil it has used up is `begin_burn`'s (M7).
const BURNING: [&str; 2] = [
    "themed-fill-light-source",
    "themed-unlit-room-with-themed-fill",
];

/// The trace whose game had made an artifact on a level before this one, which no line of it
/// says: the first `rn2(40 + 10 * nartifact_exist())` (mkobj.c mksobj_init) is of 50.
const ONE_ARTIFACT: &str = "themed-fill-buried-treasure";

/// The game's `mklev`, with the themed room of the script, makes C's level from C's draws.
fn assert_whole(name: &str) {
    let t = trace(name);
    let (room, fill) = (asked(name, "themerm"), asked(name, "themermfill"));
    let mut engine = |w: &mut SimulationWorld, events: &mut Vec<GameEvent>| {
        let making = w.making_mut();
        (making.themerm, making.themermfill) = (room.clone(), fill.clone());
        if name == ONE_ARTIFACT {
            w.arena.artifact_history.insert("ART_CLEAVER".into());
        }
        w.mklev(events);
    };
    for i in 0..t.levels.len() {
        let mut report = replay_level_with(&t, i, LevelMode::Mklev, &raws(&t, i), &mut engine);
        if BURNING.contains(&name) {
            assert_eq!(report.diffs.len(), 1, "{name}: {:?}", report.diffs);
            report.diffs.retain(|d| !d.contains(" pile[0].age: "));
        }
        assert_eq!(report.verdict(), Ok(Reach::Whole), "{name}");
    }
}

macro_rules! whole {
    ($($test:ident: $name:literal;)*) => {
        const REPLAYED: &[&str] = &[$($name),*];
        $(
            #[test]
            fn $test() {
                assert_whole($name);
            }
        )*
    };
}

whole! {
    level_real_01: "level-real-01";
    level_real_02: "level-real-02";
    level_real_03: "level-real-03";
    level_real_04: "level-real-04";
    level_real_05: "level-real-05";
    level_real_06: "level-real-06";
    level_real_07: "level-real-07";
    level_real_08: "level-real-08";
    level_real_09: "level-real-09";
    level_real_10: "level-real-10";
    level_real_11: "level-real-11";
    level_real_12: "level-real-12";
    level_real_13: "level-real-13";
    level_real_14: "level-real-14";
    level_real_15: "level-real-15";
    level_real_16: "level-real-16";
    level_real_17: "level-real-17";
    level_real_18: "level-real-18";
    level_real_19: "level-real-19";
    level_real_20: "level-real-20";
    level_real_21: "level-real-21";
    level_real_branch: "level-real-branch";
    level_real_second: "level-real-second";
    level_real_vault: "level-real-vault";
    themed_blocked_center: "themed-blocked-center";
    themed_circular_big: "themed-circular-big";
    themed_circular_medium: "themed-circular-medium";
    themed_circular_small: "themed-circular-small";
    themed_cross: "themed-cross";
    themed_default: "themed-default";
    themed_default_room_with_themed_fill: "themed-default-room-with-themed-fill";
    themed_fake_delphi: "themed-fake-delphi";
    themed_fill_boulder_room: "themed-fill-boulder-room";
    themed_fill_buried_treasure: "themed-fill-buried-treasure";
    themed_fill_buried_zombies: "themed-fill-buried-zombies";
    themed_fill_cloud_room: "themed-fill-cloud-room";
    themed_fill_garden: "themed-fill-garden";
    themed_fill_ghost_of_an_adventurer: "themed-fill-ghost-of-an-adventurer";
    themed_fill_ice_room: "themed-fill-ice-room";
    themed_fill_light_source: "themed-fill-light-source";
    themed_fill_massacre: "themed-fill-massacre";
    themed_fill_spider_nest: "themed-fill-spider-nest";
    themed_fill_statuary: "themed-fill-statuary";
    themed_fill_storeroom: "themed-fill-storeroom";
    themed_fill_teleportation_hub: "themed-fill-teleportation-hub";
    themed_fill_temple_of_the_gods: "themed-fill-temple-of-the-gods";
    themed_fill_trap_room: "themed-fill-trap-room";
    themed_four_leaf_clover: "themed-four-leaf-clover";
    themed_huge_room_with_another_room_inside: "themed-huge-room-with-another-room-inside";
    themed_l_shaped: "themed-l-shaped";
    themed_l_shaped_rot_1: "themed-l-shaped-rot-1";
    themed_l_shaped_rot_2: "themed-l-shaped-rot-2";
    themed_l_shaped_rot_3: "themed-l-shaped-rot-3";
    themed_mausoleum: "themed-mausoleum";
    themed_nesting_rooms: "themed-nesting-rooms";
    themed_pillars: "themed-pillars";
    themed_random_dungeon_feature_in_the_middle_of_an_odd_sized_room: "themed-random-dungeon-feature-in-the-middle-of-an-odd-sized-room";
    themed_room_in_a_room: "themed-room-in-a-room";
    themed_room_with_both_normal_contents_and_themed_fill: "themed-room-with-both-normal-contents-and-themed-fill";
    themed_s_shaped: "themed-s-shaped";
    themed_s_shaped_rot_1: "themed-s-shaped-rot-1";
    themed_t_shaped: "themed-t-shaped";
    themed_t_shaped_rot_1: "themed-t-shaped-rot-1";
    themed_t_shaped_rot_2: "themed-t-shaped-rot-2";
    themed_t_shaped_rot_3: "themed-t-shaped-rot-3";
    themed_unlit_room_with_themed_fill: "themed-unlit-room-with-themed-fill";
    themed_water_surrounded_vault: "themed-water-surrounded-vault";
    themed_z_shaped: "themed-z-shaped";
    themed_z_shaped_rot_1: "themed-z-shaped-rot-1";
}

#[test]
fn no_trace_of_an_ordinary_level_is_left_out() {
    let traces = [names("level-real-"), names("themed-")].concat();
    assert_eq!(traces, REPLAYED);
}
