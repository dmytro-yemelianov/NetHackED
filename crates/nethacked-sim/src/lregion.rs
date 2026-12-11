//! Arriving on a level by other means than stairs, and what is above and
//! below the hero: C dungeon.c u_on_rndspot, ceiling, surface; mkmaze.c place_lregion,
//! put_lregion_here, bad_location; mklev.c occupied.

use nethacked_dungeon::room::RoomType;
use nethacked_types::{BranchId, Coord, Tile, COLNO, ROWNO};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `ceiling(x, y)`: what the hero at `c` would rise through. The
    /// engine has no vaults, Planes of Water, Fire or Air, air or being
    /// underwater, so those forms never come up.
    // C: dungeon.c ceiling
    pub(crate) fn ceiling(&self, c: Coord) -> &'static str {
        let room = self
            .level
            .rooms
            .iter()
            .find(|r| (r.x1..=r.x2).contains(&c.x) && (r.y1..=r.y2).contains(&c.y));
        match room.map(|r| r.room_type) {
            Some(RoomType::Temple { .. }) => return "temple's ceiling",
            Some(RoomType::Shop) => return "shop's ceiling",
            _ => {}
        }
        if self.current_branch == BranchId::Quest {
            return "expanse above";
        }
        match self.level.get_tile(c) {
            Tile::Room
            | Tile::Pit { .. }
            | Tile::Stairs { .. }
            | Tile::BranchStairs { .. }
            | Tile::Altar { .. }
            | Tile::HighAltar { .. }
            | Tile::Drawbridge { open: true }
            | Tile::Pool { frozen: true }
            | Tile::Wall { .. }
            | Tile::Door { .. }
            | Tile::SecretDoor { .. } => "ceiling",
            _ => "rock cavern",
        }
    }

    /// C `surface(x, y)`: what the hero at `c` stands on. The engine has no
    /// engulfing maw, air or clouds, graves, fountains or Earth level, and
    /// no hallucinated liquids (`hliquid`).
    // C: dungeon.c surface
    pub(crate) fn surface(&self, c: Coord) -> &'static str {
        match self.level.get_tile(c) {
            Tile::Moat | Tile::Pool { frozen: false } => "water",
            Tile::Pool { frozen: true } => "ice",
            Tile::Lava => "lava",
            Tile::Drawbridge { open: true } => "bridge",
            Tile::Altar { .. } | Tile::HighAltar { .. } => "altar",
            Tile::Stairs { .. } | Tile::BranchStairs { .. } => "stairs",
            Tile::Wall { .. } | Tile::SecretDoor { .. } => "wall",
            Tile::Door { .. } => "doorway",
            Tile::Room | Tile::Pit { .. } => "floor",
            // A raised drawbridge's moat (C DB_UNDER) is not modelled.
            Tile::Stone | Tile::Corr | Tile::Drawbridge { open: false } => "ground",
        }
    }

    /// C `u_on_rndspot(up)`: the hero lands in the level's destination
    /// region for arrivals from below (`updest`; the engine keeps no
    /// `dndest` yet, so from above it is anywhere), the whole level when
    /// it has none. The Wizard's Tower case is not modelled.
    // C: dungeon.c u_on_rndspot
    pub(crate) fn u_on_rndspot(&mut self, up: bool) {
        let region = self.level.updest.filter(|_| up);
        let (lx, ly, hx, hy) = region.map_or((1, 0, COLNO - 1, ROWNO - 1), |r| {
            (r.x1.max(1), r.y1, r.x2.min(COLNO - 1), r.y2.min(ROWNO - 1))
        });
        let oneshot = lx == hx && ly == hy;
        for _ in 0..200 {
            let x = self.rn1((hx - lx + 1) as u32, lx as i32) as usize;
            let y = self.rn1((hy - ly + 1) as u32, ly as i32) as usize;
            if self.put_lregion_here(Coord::new_unchecked(x, y), oneshot) {
                return;
            }
        }
        for x in lx..=hx {
            for y in ly..=hy {
                if self.put_lregion_here(Coord::new_unchecked(x, y), true) {
                    return;
                }
            }
        }
    }

    /// C `put_lregion_here` for the hero (LR_UPTELE, LR_DOWNTELE): a bad
    /// spot is refused, or with no other choice cleared of its trap; a
    /// monster there makes C try again, or with no other choice is moved
    /// away (`rloc`).
    // C: mkmaze.c put_lregion_here
    fn put_lregion_here(&mut self, c: Coord, oneshot: bool) -> bool {
        if self.bad_location(c) {
            if !oneshot {
                return false;
            }
            self.level.traps.remove(&c); // no undestroyable traps in the engine
            if self.bad_location(c) {
                return false;
            }
        }
        if let Some(mon) = self.actor_at(c).filter(|&id| id != self.player_id) {
            if !oneshot {
                return false;
            }
            self.teleport_theft_attacker(mon, &mut Vec::new()); // C rloc(RLOC_NOMSG)
        }
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            p.coord = c; // C u_on_newpos
        }
        self.place_steed_with_hero();
        true
    }

    /// C `bad_location` with no exclusion area: `occupied` (a trap,
    /// furniture, lava or water) or not plain floor (maze corridors and
    /// air do not occur in the engine).
    // C: mkmaze.c bad_location, mklev.c occupied
    fn bad_location(&self, c: Coord) -> bool {
        self.level.traps.contains_key(&c) || !matches!(self.level.get_tile(c), Tile::Room)
    }
}
