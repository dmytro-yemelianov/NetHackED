//! Card I1: every level file of the game loaded at its own place in the dungeons of 20 games,
//! the way between the stairs where C makes one, and the errors of a broken file.

use std::collections::{HashSet, VecDeque};

use nethacked_data::level_files::LEVEL_FILES;
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{BranchId, Coord, Tile};

/// The files that are no level: the dungeon, the libraries and the quest's texts.
const NO_LEVEL: [&str; 5] = [
    "dungeon.lua",
    "nhcore.lua",
    "nhlib.lua",
    "quest.lua",
    "themerms.lua",
];

/// The `(dnum, dlevel)` where the game loads `file`: its special level, or, for a fill file,
/// a level of the dungeon that C fills with it.
// C: mkmaze.c makemaz, mklev.c makelevel
fn place_of(w: &SimulationWorld, file: &str) -> Option<(usize, i16)> {
    let d = &w.dungeon;
    let stem = file.strip_suffix(".lua").expect("a lua file");
    // the quest's files are the hero's role's, and every role's lie at the same places
    let role = d
        .sp_levchn
        .iter()
        .find_map(|l| l.proto.strip_suffix("-strt"));
    let role = role.expect("the quest's start");
    let quest = stem.get(3..4) == Some("-") && stem.as_bytes()[0].is_ascii_uppercase();
    let stem = match quest {
        true => format!("{role}{}", &stem[3..]),
        false => stem.to_string(),
    };
    let special = |name: &str| {
        let of = |proto: &str, n: u8| {
            let variant = || {
                name.strip_prefix(proto)?
                    .strip_prefix('-')?
                    .parse::<u8>()
                    .ok()
            };
            name == proto || (n > 0 && variant().is_some_and(|v| (1..=n).contains(&v)))
        };
        let at = d.sp_levchn.iter().find(|l| of(&l.proto, l.rndlevs))?;
        Some((at.dlevel.dnum as usize, at.dlevel.dlevel))
    };
    if let Some(place) = special(&stem) {
        return Some(place);
    }
    let below = |name: String| special(&name).map(|(dnum, dlevel)| (dnum, dlevel + 1));
    let filled = |fill: &str| {
        let dnum = d.dungeons.iter().position(|x| x.fill_lvl == fill)?;
        let taken = |n: &i16| {
            let here = |l: &nethacked_sim::dungeon::SLevel| {
                (l.dlevel.dnum as usize, l.dlevel.dlevel) == (dnum, *n)
            };
            !d.sp_levchn.iter().any(here)
        };
        let free = (1..=d.dungeons[dnum].num_dunlevs).find(taken)?;
        Some((dnum, free))
    };
    match stem.split_once('-') {
        Some((_, "fila")) => below(format!("{role}-strt")),
        Some((_, "filb")) => below(format!("{role}-loca")),
        _ => filled(&stem),
    }
}

/// The squares that a way reaches from `from`, as C's flood fill of the accessible: in all
/// eight directions, through secret doors and corridors.
// C: sp_lev.c floodfillchk_match_accessible, selvar.c selection_floodfill
fn reached(w: &SimulationWorld, from: &[Coord]) -> HashSet<Coord> {
    let mut seen: HashSet<Coord> = from.iter().copied().collect();
    let mut next: VecDeque<Coord> = from.iter().copied().collect();
    while let Some(c) = next.pop_front() {
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            let (x, y) = (c.x as i32 + dx, c.y as i32 + dy);
            if !w.floodfillchk_match_accessible(x, y) {
                continue;
            }
            let near = Coord::new_unchecked(x as usize, y as usize);
            if seen.insert(near) {
                next.push_back(near);
            }
        }
    }
    seen
}

fn stair(w: &SimulationWorld, up: bool) -> Option<Coord> {
    let s = w.level.stairs.iter().find(|s| s.up == up)?;
    Some(Coord::new_unchecked(s.sx as usize, s.sy as usize))
}

/// Where C makes a way itself: `des.level_flags("inaccessibles")` (`ensure_way_out`, to
/// every square), and from stair to stair the fill files of the Mines and the quest, whose
/// caves are joined (`joinmap`) or whose rooms all get corridors (`makecorridors`).
/// `hellfill.lua` is not among them: its variants lay lava and water over their caves and
/// mazes, so C makes no way there.
// C: sp_lev.c ensure_way_out, mkmap.c joinmap, mklev.c makecorridors
fn assert_way(w: &SimulationWorld, file: &str, what: &str) {
    if file == "minetn-6.lua" {
        let from: Vec<Coord> = [true, false].iter().filter_map(|&u| stair(w, u)).collect();
        let traps = w.level.traps.keys().copied();
        let from: Vec<Coord> = from.into_iter().chain(traps).collect();
        let seen = reached(w, &from);
        for x in 1..nethacked_types::COLNO {
            for y in 0..nethacked_types::ROWNO {
                let c = Coord::new_unchecked(x, y);
                let open = w.level.get_tile(c).accessible();
                assert!(!open || seen.contains(&c), "{what}: {x},{y} is cut off");
            }
        }
    }
    let caves = ["-fila.lua", "-filb.lua", "minefill.lua"];
    if caves.iter().any(|g| file.ends_with(g)) {
        let (Some(up), Some(down)) = (stair(w, true), stair(w, false)) else {
            // a stair stands in the contents of a room, which C does not run for a room it
            // found no place for (sp_lev.c build_room, create_room)
            let rooms = LEVEL_FILES
                .iter()
                .find(|f| f.0 == file)
                .expect("a level file");
            let asked = rooms.1.matches("des.room(").count();
            assert!(w.level.rooms.len() < asked, "{what}: a stair is missing");
            return;
        };
        assert!(reached(w, &[up]).contains(&down), "{what}: no way down");
    }
}

/// How many games load each file.
const GAMES: usize = 20;

/// The world of a new game's dungeon, with nothing of its own on the level.
fn game(seed: u64) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(seed);
    w.init_dungeons();
    let hero = w.player_id;
    w.arena.items.clear();
    w.arena.actors.retain(|id, _| id == hero);
    w
}

/// `file` loaded at `(dnum, dlevel)` of `base`'s dungeon.
fn load(base: &SimulationWorld, file: &str, (dnum, dlevel): (usize, i16), what: &str) {
    let mut w = base.clone();
    w.current_branch = BranchId::ALL[dnum];
    w.depth = dlevel as usize;
    w.in_mklev = true;
    w.oinit();
    w.clear_level_structures();
    let mut events = Vec::new();
    assert!(w.load_special(file, &mut events), "{what}: {events:?}");
    let squares = (1..nethacked_types::COLNO)
        .flat_map(|x| (0..nethacked_types::ROWNO).map(move |y| Coord::new_unchecked(x, y)));
    let mut squares = squares.into_iter();
    let made = squares.any(|c| *w.level.get_tile(c) != Tile::Stone);
    assert!(made, "{what}: nothing made");
    assert_way(&w, file, what);
}

/// Every fourth level file, from the `part`th, each in the first [`GAMES`] games that have
/// its level: a level with a chance is not in every dungeon.
fn load_each(part: usize) {
    let levels = LEVEL_FILES.iter().filter(|f| !NO_LEVEL.contains(&f.0));
    let mut games = Vec::new();
    for (file, _) in levels.skip(part).step_by(4) {
        let mut loaded = 0;
        for seed in 1..=200 {
            if games.len() < seed {
                games.push(game(seed as u64));
            }
            let base = &games[seed - 1];
            let Some(place) = place_of(base, file) else {
                continue;
            };
            load(base, file, place, &format!("{file}, seed {seed}"));
            loaded += 1;
            if loaded == GAMES {
                break;
            }
        }
        assert_eq!(loaded, GAMES, "{file}: too few games have it");
    }
}

#[test]
fn every_file_loads_at_its_place_part_1_of_4() {
    load_each(0);
}

#[test]
fn every_file_loads_at_its_place_part_2_of_4() {
    load_each(1);
}

#[test]
fn every_file_loads_at_its_place_part_3_of_4() {
    load_each(2);
}

#[test]
fn every_file_loads_at_its_place_part_4_of_4() {
    load_each(3);
}

/// Each kind of mistake is an error that names the file and what is wrong, not a panic and not
/// a hang.
// C: nhlua.c nhl_loadlua, nhl_pcall_handle
#[test]
fn a_broken_file_is_a_clear_error() {
    for (mistake, text, told) in [
        (
            "a wrong value",
            r#"des.object({ id = "no such thing" })"#,
            "Unknown object id",
        ),
        (
            "a wrong option",
            r#"des.stair("sideways")"#,
            "invalid option 'sideways'",
        ),
        (
            "a missing field",
            "des.terrain({ x = 3, y = 3 })",
            "string expected, got nil",
        ),
        (
            "a bad type",
            r#"des.object({ id = "dagger", x = "a", y = 3 })"#,
            "number expected, got string",
        ),
        (
            "a bad argument",
            "des.room(5)",
            "table expected, got number",
        ),
        ("no such function", "des.nothing()", "field 'nothing'"),
        ("a syntax error", "des.object(", "unexpected symbol"),
        (
            "an endless loop",
            "while true do end",
            "step limit exceeded",
        ),
        (
            "an endless recursion",
            "local function f() return f() end f()",
            "stack overflow",
        ),
    ] {
        let mut w = SimulationWorld::new_with_seed(5);
        w.in_mklev = true;
        w.clear_level_structures();
        let head = r#"des.level_init({ style = "solidfill", fg = "." })"#;
        let file = format!("{head}\n{text}");
        let loaded = w.load_level_text("broken.lua", Some(&file), &mut Vec::new());
        let why = loaded.expect_err(mistake).to_string();
        assert!(
            why.starts_with("Lua error: ") && why.contains("broken.lua"),
            "{mistake}: {why}"
        );
        assert!(why.contains(told), "{mistake}: {why}");
    }
}

#[test]
fn a_file_that_is_not_there_is_an_error() {
    let mut w = SimulationWorld::new_with_seed(5);
    let loaded = w.load_level_text("none.lua", None, &mut Vec::new());
    let why = loaded.expect_err("no file").to_string();
    assert_eq!(why, "nhl_loadlua: Error opening (none.lua)");
}
