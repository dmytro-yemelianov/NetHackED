//! What lies under the hero: `:` and the check after a step (C `invent.c
//! look_here`, `dfeature_at`; `pickup.c check_here`; `engrave.c
//! read_engr_at`). They pass no time and change nothing but the ring.
//!
//! The hero always sees here: C's blind branches (`feel`, `can_reach_floor`)
//! and gas clouds (`visible_region_at`) are not in the core, and the core
//! keeps no "read" mark on engravings.

use nethacked_core::engraving::EngravingMedium;
use nethacked_data::get_patron_deity;
use nethacked_i18n::{t_explain, Messages};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, BranchId, Coord, Tile};

use crate::look::{floor_names, terrain_lookat, trap_lookat};
use crate::session::AgentSession;

/// C `flags.pile_limit` default: from this many objects on, a step names none.
const PILE_LIMIT: usize = 5;

impl AgentSession {
    /// What lies under the hero (C `invent.c look_here`, as `:` calls it).
    pub fn look_here(&self) -> Vec<String> {
        let w = self.world();
        match self.player_coord() {
            Some(here) => look_here(w, here, 0),
            None => vec![Messages::no_objects_here(w.locale).into()],
        }
    }

    /// C `pickup.c check_here` after a step that moved the hero off `from`;
    /// its lines also go to the ring.
    pub(crate) fn check_here(&mut self, from: Option<Coord>) -> Vec<String> {
        let Some(here) = self
            .player_coord()
            .filter(|&c| Some(c) != from && from.is_some())
        else {
            return Vec::new();
        };
        let w = self.world();
        let lines = match w.arena.items_at_floor(here).len() {
            0 => read_engr_at(w, here),
            count => look_here(w, here, count),
        };
        for line in &lines {
            self.ring.push(line.clone());
        }
        lines
    }
}

/// C `look_here(obj_cnt, 0)`; `obj_cnt` is 0 for `:`. With several objects C
/// shows a window (feature line, blank line, title, objects); here its lines
/// are messages and the blank line is left out.
fn look_here(w: &SimulationWorld, here: Coord, obj_cnt: usize) -> Vec<String> {
    let loc = w.locale;
    let skip_objects = obj_cnt >= PILE_LIMIT;
    let trap = trap_lookat(w, here);
    let mut lines = Vec::new();
    if !skip_objects && !trap.is_empty() {
        lines.push(Messages::there_is_here(&trap, loc));
    }
    let feature = dfeature_at(w, here);
    lines.extend(feature.as_deref().map(|f| Messages::there_is_here(f, loc)));
    let names = floor_names(w, here);
    let engraving = read_engr_at(w, here);
    // C lists nothing in lava or in water the hero is not under.
    let sunk = matches!(
        w.level.get_tile(here),
        Tile::Lava | Tile::Moat | Tile::Pool { frozen: false }
    );
    if names.is_empty() || sunk {
        lines.extend(engraving);
        if !skip_objects && feature.is_none() {
            lines.push(Messages::no_objects_here(loc).into());
        }
    } else if skip_objects {
        lines.extend(engraving);
        lines.push(Messages::objects_here(obj_cnt, loc).into());
    } else if let [name] = names.as_slice() {
        lines.extend(engraving);
        lines.push(Messages::you_see_here(name, loc));
    } else {
        lines.push(Messages::things_that_are_here(loc).into());
        lines.extend(names);
        lines.extend(engraving);
    }
    lines
}

/// C `invent.c dfeature_at`: the dungeon feature worth naming at `c`.
fn dfeature_at(w: &SimulationWorld, c: Coord) -> Option<String> {
    match w.level.get_tile(c) {
        Tile::Altar { align } => Some(altar_to(w, c, *align, false)),
        Tile::HighAltar { align } => Some(altar_to(w, c, *align, true)),
        Tile::Stairs { up } | Tile::BranchStairs { up, .. } => Some(stairs_description(w, *up)),
        // C `is_pool` names a moat "pool of water" too.
        Tile::Moat => Some(t_explain("pool of water", w.locale)),
        Tile::Door { .. } | Tile::Drawbridge { .. } | Tile::Pool { .. } | Tile::Lava => {
            Some(terrain_lookat(w, c))
        }
        _ => None,
    }
}

/// C `dfeature_at` of an altar, with `a_gname`.
fn altar_to(w: &SimulationWorld, c: Coord, align: Alignment, high: bool) -> String {
    let god = match (align, w.role_id) {
        (Alignment::Unaligned, _) => "Moloch".to_string(),
        (_, Some(role)) => get_patron_deity(role, align).name,
        // A save that lost its role: the farlook name.
        (_, None) => return terrain_lookat(w, c),
    };
    Messages::altar_to(&god, align, high, w.locale)
}

/// C `stairs.c stairs_description(.., TRUE)`. The core keeps no traversal,
/// so no stairs are "to level N" or a known branch except the first level's
/// up stairs, which C marks traversed.
fn stairs_description(w: &SimulationWorld, up: bool) -> String {
    let loc = w.locale;
    if up && w.depth == 1 && w.current_branch == BranchId::DungeonsOfDoom {
        return Messages::stairs_out_of_dungeon(loc).into();
    }
    t_explain(if up { "staircase up" } else { "staircase down" }, loc)
}

/// C `engrave.c read_engr_at` for a hero who sees.
fn read_engr_at(w: &SimulationWorld, c: Coord) -> Vec<String> {
    let Some(e) = w.level.get_engraving(c).filter(|e| !e.text.is_empty()) else {
        return Vec::new();
    };
    let kind = match e.medium {
        EngravingMedium::Dust(_) => "dust",
        EngravingMedium::Carved(_) => "engrave",
        EngravingMedium::Burned => "burn",
        EngravingMedium::Marked(_) => "mark",
    };
    let ice = matches!(w.level.get_tile(c), Tile::Pool { frozen: true });
    let loc = w.locale;
    vec![
        Messages::engraving_here(kind, surface(w, c), ice, loc),
        Messages::you_read(&e.text, loc),
    ]
}

/// C `dungeon.c surface` for a hero on the level (not engulfed, not under water).
fn surface(w: &SimulationWorld, c: Coord) -> &'static str {
    match w.level.get_tile(c) {
        Tile::Moat | Tile::Pool { frozen: false } => "water",
        Tile::Pool { frozen: true } => "ice",
        Tile::Lava => "lava",
        Tile::Drawbridge { open: true } => "bridge",
        Tile::Altar { .. } | Tile::HighAltar { .. } => "altar",
        Tile::Stairs { .. } | Tile::BranchStairs { .. } => "stairs",
        // C DBWALL is a wall.
        Tile::Wall { .. } | Tile::SecretDoor { .. } | Tile::Drawbridge { open: false } => "wall",
        Tile::Door { .. } => "doorway",
        Tile::Room | Tile::Pit { .. } => "floor",
        Tile::Stone | Tile::Corr => "ground",
    }
}
