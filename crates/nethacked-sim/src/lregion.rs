//! Putting the hero somewhere, on her level or on another by other means than
//! stairs, and what is above and below her: C dungeon.c u_on_newpos,
//! u_on_rndspot, ceiling, surface.

use std::collections::HashSet;

use nethacked_data::mondata::{digests, enfolds, is_animal};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE, VAULT};
use nethacked_types::{Coord, LevelRegionType, Tile};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `ceiling(x, y)`: what the hero at `c` would rise through.
    // C: dungeon.c ceiling
    pub(crate) fn ceiling(&self, c: Coord) -> &'static str {
        let of = [
            (VAULT, "vault's ceiling"),
            (TEMPLE, "temple's ceiling"),
            (SHOPBASE, "shop's ceiling"),
        ];
        if let Some((_, what)) = of.iter().find(|(t, _)| !self.in_rooms(c, *t).is_empty()) {
            return what;
        }
        if self.is_waterlevel() {
            // water plane has no surface; its air bubbles aren't below sky
            return "water above";
        }
        let tile = self.level.get_tile(c);
        if tile.is_air() {
            return "sky";
        }
        if self.is_firelevel() {
            return "flames above";
        }
        if self.In_quest(self.u_uz()) {
            return "expanse above";
        }
        if self.plight.uinwater {
            return "water's surface"; // C Underwater
        }
        // IS_ROOM, IS_WALL, IS_DOOR or SDOOR
        let under = tile.is_room() && !self.is_earthlevel()
            || matches!(
                tile,
                Tile::Wall { .. }
                    | Tile::DrawbridgeWall
                    | Tile::Door { .. }
                    | Tile::SecretDoor { .. }
            );
        match under {
            true => "ceiling",
            false => "rock cavern",
        }
    }

    /// C `surface(x, y)`: what the hero at `c` stands on, the inside of an
    /// animal that engulfed her. There are no hallucinated
    /// liquids (`hliquid`).
    // C: dungeon.c surface
    pub fn surface(&self, c: Coord) -> &'static str {
        let inside = self.engulfer().filter(|_| c == self.hero_coord());
        if let Some(ptr) = inside.and_then(|m| self.mdat(m)).filter(|d| is_animal(d)) {
            // 'husk' is iffy but maw is wrong for 't' class
            return match (digests(ptr), enfolds(ptr)) {
                (true, _) => "maw",
                (false, true) => "husk",
                (false, false) => "nonesuch", // can't happen
            };
        }
        // C SURFACE_AT: a raised drawbridge is what it spans
        let under = self.db_under_typ(c);
        let t = &self.dungeon.topology;
        match under.as_ref().unwrap_or(self.level.get_tile(c)) {
            Tile::Cloud | Tile::Air if self.u_uz() == t.water_level => "air bubble",
            Tile::Cloud => "cloud",
            Tile::Air => "air",
            tile if tile.is_pool() => "water",
            tile if tile.is_ice() => "ice",
            tile if tile.is_lava() => "lava",
            Tile::Drawbridge { open: true, .. } => "bridge",
            Tile::Altar { .. } => "altar",
            Tile::Grave { .. } => "headstone",
            Tile::Fountain { .. } => "fountain",
            Tile::Stairs { .. } | Tile::BranchStairs { .. } | Tile::Ladder { .. } => "stairs",
            Tile::Wall { .. } | Tile::DrawbridgeWall | Tile::SecretDoor { .. } => "wall",
            Tile::Door { .. } => "doorway",
            tile if tile.is_room() && self.u_uz() != t.earth_level => "floor",
            _ => "ground",
        }
    }

    /// The hero comes to `c` (or stays there) on the level she is on: every
    /// step, swap and teleport within a level. Coming closer she sees what
    /// lies near. A hero who comes from another level sees nothing by it: her
    /// arrival writes the place itself, and the map does the rest.
    // C: part of `u_on_newpos` (dungeon.c)
    pub(crate) fn u_on_newpos(&mut self, c: Coord) {
        // not modelled: uundetected (M7); the steed, which
        // only `teleds` and the teleports move with her (M7); jump (M7),
        // which will come through here
        let looks =
            self.observes() && !self.plight.uswallow && !self.unseen_objects_near(c).is_empty();
        // C has not looked round yet (`vision_recalc` comes after): `cansee`
        // is that of the square she leaves
        let cansee = match looks {
            true => self.compute_perception().0,
            false => HashSet::new(),
        };
        if let Some(hero) = self.arena.actors.get_mut(self.player_id) {
            hero.coord = c;
        }
        if looks {
            self.see_nearby_objects(&cansee);
        }
    }

    /// C `u_on_rndspot(upflag)`: the hero lands in the level's destination region for
    /// arrivals from below (`updest`) or from above (`dndest`), the whole level when it has
    /// none; one who was in the Wizard's Tower (`was_in_w_tower`) stays inside it if this
    /// level has it, in the region that the others are kept from.
    // C: dungeon.c u_on_rndspot
    pub(crate) fn u_on_rndspot(
        &mut self,
        up: bool,
        was_in_w_tower: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let level = &self.level;
        let dest = if up { level.updest } else { level.dndest };
        if was_in_w_tower && self.On_W_tower_level(self.u_uz()) {
            // up vs down doesn't matter: both specify the same exclusion area
            let tower = self.level.dndest.and_then(|d| d.exclude);
            self.place_hero_in(tower, None, LevelRegionType::DownTele, events);
        } else {
            let rtype = match up {
                true => LevelRegionType::UpTele,
                false => LevelRegionType::DownTele,
            };
            let exclude = dest.and_then(|d| d.exclude);
            self.place_hero_in(dest.map(|d| d.area), exclude, rtype, events);
        }
        // might have just left solid rock and unblocked levitation
        self.switch_terrain(events);
    }
}
