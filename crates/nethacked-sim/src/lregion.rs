//! Putting the hero somewhere, on her level or on another by other means than
//! stairs, and what is above and below her: C dungeon.c u_on_newpos,
//! u_on_rndspot, ceiling, surface; mkmaze.c place_lregion, put_lregion_here,
//! bad_location; mklev.c occupied.

use std::collections::HashSet;

use nethacked_data::mondata::{digests, enfolds, is_animal};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE, VAULT};
use nethacked_dungeon::Rect;
use nethacked_types::{BranchId, Coord, Tile, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::trap::undestroyable_trap;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `ceiling(x, y)`: what the hero at `c` would rise through. The
    /// engine has no Planes of Water, Fire or Air, air or being underwater,
    /// so those forms never come up.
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
        if self.current_branch == BranchId::Quest {
            return "expanse above";
        }
        let tile = self.level.get_tile(c);
        if tile.is_air() {
            return "sky";
        }
        // IS_ROOM, IS_WALL, IS_DOOR or SDOOR
        let under = tile.is_room()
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
    /// animal that engulfed her. The engine has no Water or Earth level, and
    /// no hallucinated liquids (`hliquid`).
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
        match under.as_ref().unwrap_or(self.level.get_tile(c)) {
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
            tile if tile.is_room() => "floor",
            _ => "ground",
        }
    }

    /// The hero comes to `c` (or stays there) on the level she is on: every
    /// step, swap and teleport within a level. Coming closer she sees what
    /// lies near. A hero who comes from another level sees nothing by it: her
    /// arrival writes the place itself, and the map does the rest.
    // C: part of `u_on_newpos` (dungeon.c)
    pub(crate) fn u_on_newpos(&mut self, c: Coord) {
        // not modelled: uundetected (M7), earth_sense (M7); the steed, which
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

    /// C `u_on_rndspot(up)`: the hero lands in the level's destination
    /// region for arrivals from below (`updest`) or from above (`dndest`), the
    /// whole level when it has none.
    // not modelled: a hero who was inside the Wizard's Tower stays inside (M6b)
    // C: dungeon.c u_on_rndspot
    pub(crate) fn u_on_rndspot(&mut self, up: bool, events: &mut Vec<GameEvent>) {
        self.place_lregion_hero(up, events);
        // might have just left solid rock and unblocked levitation
        self.switch_terrain(events);
    }

    /// C `place_lregion(.., LR_UPTELE or LR_DOWNTELE, (d_level *) 0)`.
    // the hero's arm alone; the whole function is M6b's
    fn place_lregion_hero(&mut self, up: bool, events: &mut Vec<GameEvent>) {
        let dest = match up {
            true => self.level.updest,
            false => self.level.dndest,
        };
        let (lx, ly, hx, hy) = dest.map_or((1, 0, COLNO - 1, ROWNO - 1), |d| {
            let r = d.area;
            (r.x1.max(1), r.y1, r.x2.min(COLNO - 1), r.y2.min(ROWNO - 1))
        });
        let not = dest.and_then(|d| d.exclude);
        let oneshot = lx == hx && ly == hy;
        for _ in 0..200 {
            let x = self.rn1((hx - lx + 1) as u32, lx as i32) as usize;
            let y = self.rn1((hy - ly + 1) as u32, ly as i32) as usize;
            if self.put_lregion_here(Coord::new_unchecked(x, y), not, oneshot, events) {
                return self.switch_terrain(events);
            }
        }
        for x in lx..=hx {
            for y in ly..=hy {
                if self.put_lregion_here(Coord::new_unchecked(x, y), not, true, events) {
                    return self.switch_terrain(events);
                }
            }
        }
    }

    /// C `put_lregion_here` for the hero (LR_UPTELE, LR_DOWNTELE): a bad
    /// spot is refused, or with no other choice cleared of its trap; a
    /// monster there makes C try again, or with no other choice is moved
    /// away (`rloc`).
    // the hero's arm alone; the whole function is M6b's
    fn put_lregion_here(
        &mut self,
        c: Coord,
        not: Option<Rect>,
        oneshot: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.bad_location(c, not) {
            if !oneshot {
                return false;
            }
            // avoid failure due to a misplaced trap
            if self.trap_at(c).is_some_and(|t| !undestroyable_trap(t)) {
                if let Some(mtmp) = self.m_at(c) {
                    self.arena.actors[mtmp].mon.mtrapped = false;
                }
                self.deltrap(c, events);
            }
            if self.bad_location(c, not) {
                return false;
            }
        }
        if let Some(mon) = self.actor_at(c).filter(|&id| id != self.player_id) {
            if !oneshot {
                return false;
            }
            self.rloc(mon, crate::mtravel::RLOC_NOMSG, &mut Vec::new());
        }
        self.u_on_arrival(c); // C u_on_newpos, from another level
        true
    }

    /// C `bad_location`: `occupied` (a trap, furniture, lava or water), in the
    /// region `not` that takes nobody, or not plain floor.
    // not modelled: the corridors of a maze level, is_exclusion_zone (M6b)
    // C: mklev.c occupied
    fn bad_location(&self, c: Coord, not: Option<Rect>) -> bool {
        let _ = self.occupied(c);
        self.level.traps.contains_key(&c)
            || not.is_some_and(|n| n.within(c))
            || !matches!(self.level.get_tile(c), Tile::Room | Tile::Air)
    }
}
