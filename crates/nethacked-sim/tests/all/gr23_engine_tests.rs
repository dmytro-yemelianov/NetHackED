//! The engine after the gate 1 review of M6b (GR23), against C.

use nethacked_sim::oracle::Draw;
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{Coord, Tile};

/// An empty world with `text` run as a level file, `rolls` its first draws after nhlib.lua's.
fn load(text: &str, rolls: &[(&str, i64, i64)]) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(5);
    let hero = w.player_id;
    w.arena.items.clear();
    w.arena.actors.retain(|id, _| id == hero);
    w.in_mklev = true;
    w.clear_level_structures();
    let shuffle = [("rn2", 3, 2), ("rn2", 2, 1)];
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "sp_lev.c".into(),
    };
    w.attach_open_tape(shuffle.iter().chain(rolls).map(draw).collect());
    let loaded = w.load_level_text("t.lua", Some(text), &mut Vec::new());
    loaded.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(w.tape_left(), 0, "{text}");
    w
}

// C: zap.c:5051 melt_ice makes a pool of ICED_POOL alone; sp_lev.c:4625 sel_set_ter writes
// `icedpool` only after des.level_init, lspo_replace_terrain (sp_lev.c:5128) never does
#[test]
fn ice_of_a_file_melts_to_a_moat_unless_the_file_iced_pools() {
    let floor = r#"des.level_init({ style = "solidfill", fg = ".", lit = 1 })"#;
    let pools = r#"des.level_init({ style = "mines", fg = ".", bg = ".", lit = 1, joined = false }) des.level_flags("icedpools")"#;
    let set = r#"des.terrain(10, 5, "I")"#;
    let replaced =
        r#"des.replace_terrain({ region = {10,5, 10,5}, fromterrain = ".", toterrain = "I" })"#;
    let at = Coord::new_unchecked(11, 5);
    for (file, was_moat) in [
        (set.to_string(), true),
        (format!("{floor} {replaced}"), true),
        (format!("{floor} {set}"), true),
        (format!("{pools} {set}"), false),
    ] {
        let text = format!(r#"des.level_flags("noflip") {file}"#);
        let w = load(&text, &[]);
        assert_eq!(*w.level.get_tile(at), Tile::Ice { was_moat }, "{file}");
    }
}
