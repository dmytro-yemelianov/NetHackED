//! What the far look names at a square that is no object and no monster: a
//! trap, the terrain, the hero (C pager.c `lookat`, `trap_description`,
//! `self_lookat`). `look_here` and the agent's look ask here.

use nethacked_data::symbols::cmap::{S_altar, S_ndoor, S_pool};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_dungeon::Posed;
use nethacked_i18n::{t_explain, Messages};
use nethacked_types::{Alignment, Coord, DoorState, Tile};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `trap_description`: the trap the hero has seen at `c`, or "".
    // C: pager.c trap_description
    pub fn trap_lookat(&self, c: Coord) -> String {
        self.seen_trap_sym(c)
            .map_or_else(String::new, |s| t_explain(MAP_SYMS[s].explain, self.locale))
    }

    /// C `lookat` for the map symbol of the terrain at `c`.
    // C: pager.c lookat
    pub fn terrain_lookat(&self, c: Coord) -> String {
        if let Some(Posed::Furniture(sym)) = self.remembered_pose(c) {
            // a mimic's altar that is not there has no god (altarmask_at)
            let sym = sym as usize;
            let en = if sym == S_altar {
                altar(Alignment::Unaligned, false)
            } else {
                MAP_SYMS[sym].explain
            };
            return t_explain(en, self.locale);
        }
        let sym = self.terrain_sym(c);
        if sym == S_ndoor && self.is_drawbridge_wall(c).is_some() {
            return Messages::portcullis(self.locale).into();
        }
        let en = match self.level.get_tile(c) {
            Tile::Altar {
                align,
                sanctum: false,
                ..
            } => altar(*align, false),
            Tile::Altar {
                align,
                sanctum: true,
                ..
            } => altar(*align, true),
            Tile::Door { state, .. } if sym == S_ndoor && *state == DoorState::Broken => {
                "broken door"
            }
            // C waterbody_name asks SURFACE_AT: a raised bridge is what it spans
            tile if sym == S_pool && tile.is_moat() => "moat",
            _ if sym == S_pool => "pool of water",
            _ => MAP_SYMS[sym].explain,
        };
        t_explain(en, self.locale)
    }

    /// C `self_lookat`, without the race (not kept by the world).
    // C: pager.c self_lookat
    pub fn self_lookat(&self) -> String {
        let hero = self.arena.actors.get(self.player_id);
        let name = hero.map_or("", |h| h.name.as_str());
        let form = self.youmonst_data().map_or(name, |d| d.name.as_str());
        let cloud = hero.and_then(|h| self.cloud_at(h.coord));
        let cloud = cloud.map_or("", |poison| Messages::in_a_cloud(poison, self.locale));
        Messages::called(form, name, self.locale) + cloud
    }
}

/// C `lookat` "%s %saltar" with `align_str`.
fn altar(align: Alignment, high: bool) -> &'static str {
    match (align, high) {
        (Alignment::Lawful, false) => "lawful altar",
        (Alignment::Neutral, false) => "neutral altar",
        (Alignment::Chaotic, false) => "chaotic altar",
        (Alignment::Unaligned, false) => "unaligned altar",
        (Alignment::Lawful, true) => "lawful high altar",
        (Alignment::Neutral, true) => "neutral high altar",
        (Alignment::Chaotic, true) => "chaotic high altar",
        (Alignment::Unaligned, true) => "unaligned high altar",
    }
}
