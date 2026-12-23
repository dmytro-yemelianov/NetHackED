//! The engine's steps of a replay: what `makelevel` does around `load_special` and `makemaz`
//! until its port calls them (C2).

use nethacked_arena::DLevel;
use nethacked_types::{COLNO, ROWNO};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// `makelevel`'s start: the level of rock, in the making.
fn begin(w: &mut SimulationWorld) {
    w.in_mklev = true;
    w.oinit();
    w.clear_level_structures();
}

/// `load_special(file)`, or `makemaz`'s own maze for a level without a file.
pub(super) fn load(w: &mut SimulationWorld, file: &str, events: &mut Vec<GameEvent>) {
    begin(w);
    if file == "-" {
        w.makemaz("", events);
    } else {
        w.load_special(file, events);
    }
}

/// What `makelevel` makes at `place`.
enum Kind {
    /// `makemaz(<this>)`.
    Maze(String),
    Rooms {
        rogue: bool,
    },
}

// C: mklev.c makelevel, the choice of level (mklev.c:1266-1297)
fn kind(w: &mut SimulationWorld, place: DLevel) -> Kind {
    let d = &w.dungeon;
    let special = d.sp_levchn.iter().find(|l| l.dlevel == place);
    if let Some(s) = special.filter(|s| !s.flags.rogue_like) {
        return Kind::Maze(s.proto.clone());
    }
    let rogue = special.is_some();
    let def = d.def(place);
    if !def.proto.is_empty() {
        return Kind::Maze(String::new());
    }
    if !def.fill_lvl.is_empty() {
        return Kind::Maze(def.fill_lvl.clone());
    }
    let in_quest = place.dnum == d.topology.quest_dnum;
    if in_quest {
        let loc = d.topology.qlocate_level;
        let loca = d.sp_levchn.iter().find(|l| l.dlevel == loc);
        let code = loca
            .and_then(|l| l.proto.split_once('-'))
            .map_or("", |p| p.0);
        let half = if place.dlevel < loc.dlevel { "a" } else { "b" };
        return Kind::Maze(format!("{code}-fil{half}"));
    }
    let medusa = d.topology.medusa_level;
    let below = d.depth(place) > d.depth(medusa);
    let hell = def.flags.hellish;
    if hell || (w.rn2(5) != 0 && place.dnum == medusa.dnum && below) {
        return Kind::Maze(String::new());
    }
    Kind::Rooms { rogue }
}

/// The Rogue level's `makelevel` to `skip0` (mklev.c:1294-1310), then from it.
fn rogue_rooms(w: &mut SimulationWorld, events: &mut Vec<GameEvent>) {
    w.makeroguerooms(events);
    w.makerogueghost(events);
    w.sort_rooms();
    w.generate_stairs();
    let branchp = w.Is_branchlev(w.u_uz());
    w.place_branch_and_fill(branchp, events);
}

/// `mklev` from `getbones` to the end of `level_finalize_topology`, by the steps of the
/// card: an ordinary level is the world's own `makelevel` (`LevelMode::Mklev`).
pub(super) fn whole(
    w: &mut SimulationWorld,
    place: DLevel,
    themes: bool,
    events: &mut Vec<GameEvent>,
) {
    // C's getbones draws rn2(3), then finds no bones file
    let _ = w.rn2(3);
    begin(w);
    match kind(w, place) {
        Kind::Maze(proto) => w.makemaz(&proto, events),
        Kind::Rooms { rogue: true } => rogue_rooms(w, events),
        Kind::Rooms { rogue: false } => panic!("an ordinary level: replay it with Mklev"),
    }
    for i in 0..w.level.rooms.len() {
        w.fill_special_room(i, events);
    }
    if themes {
        // C: mklev.c themerooms_post_level_generate, its wallification (the Lua is C2's)
        w.wallification(1, 0, COLNO as i32 - 1, ROWNO as i32 - 1);
    }
    w.level_finalize_topology();
}
