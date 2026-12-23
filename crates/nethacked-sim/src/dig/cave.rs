//! Caves that open or fall in as a hero digs on the Plane of Earth (dig.c
//! `mkcavearea`), card D1.

use nethacked_arena::ItemId;
use nethacked_data::mondata::passes_walls;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::mtravel::RLOC_NOMSG;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `Is_earthlevel(&u.uz)`.
    // not modelled: the elemental planes (M6c)
    pub(super) fn is_earthlevel(&self) -> bool {
        false
    }

    /// `dig` on the Plane of Earth: a blessed tool may open a cave, another
    /// may bring the ceiling down. Whether either happened.
    // C: dig.c dig
    pub(super) fn dig_makes_cave(&mut self, uwep: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let bcsign = self.bcsign(uwep);
        if bcsign > 0 && self.rn2(3) == 0 {
            self.mkcavearea(false, events);
        } else if (bcsign < 0 && self.rn2(4) == 0) || (bcsign <= 0 && self.rn2(6) == 0) {
            self.mkcavearea(true, events);
        } else {
            return false;
        }
        true
    }

    /// C `mkcavepos(x, y, dist, waslit, rockit)`: one square becomes stone
    /// (`rockit`) or floor.
    // not modelled: `rm_waslit` and the `waslit` it hands down, which the
    // engine's squares do not remember (M6c)
    // C: dig.c mkcavepos, rm_waslit
    fn mkcavepos(&mut self, (x, y): (i32, i32), rockit: bool, events: &mut Vec<GameEvent>) {
        let Some(at) = isok(x, y) else { return };
        let tile = self.level.get_tile(at);
        if rockit {
            // don't cover the portal
            if tile.is_obstructed() || self.trap_at(at).is_some() {
                return;
            }
            // make sure crucial monsters survive
            if let Some(mtmp) = self.m_at(at) {
                if !self.mdat(mtmp).is_some_and(passes_walls) {
                    self.rloc(mtmp, RLOC_NOMSG, events);
                }
            }
        } else if *tile == Tile::Room {
            return;
        }
        self.level.set_seenv(at, 0);
        self.level.set_wall_info(at, 0); // C's doormask
        self.level.set_lit(at, !rockit); // dist < 3 always holds
        let new = if rockit { Tile::Stone } else { Tile::Room };
        self.level.set_tile(at, new);
        self.unblock_point(at);
    }

    /// C `mkcavearea(rockit)`: the squares around the hero.
    // C: dig.c mkcavearea
    fn mkcavearea(&mut self, rockit: bool, events: &mut Vec<GameEvent>) {
        let here: Coord = self.hero_coord();
        let corridor = *self.level.get_tile(here) == Tile::Corr;
        say(events, Messages::cave_area(rockit, corridor, self.locale));
        let (ux, uy) = (here.x as i32, here.y as i32);
        // the area is wider than it is high
        for dist in 1..=2 {
            let (xmin, xmax, ymin, ymax) = (ux - dist, ux + dist, uy - 1, uy + 1);
            if dist < 2 {
                for x in xmin + 1..xmax {
                    self.mkcavepos((x, ymin), rockit, events);
                    self.mkcavepos((x, ymax), rockit, events);
                }
            }
            for y in ymin..=ymax {
                self.mkcavepos((xmin, y), rockit, events);
                self.mkcavepos((xmax, y), rockit, events);
            }
        }
        if !rockit && corridor {
            self.level.set_tile(here, Tile::Room);
        }
        self.vision.full_recalc = true; // everything changed
    }

    /// `dig` on the Plane of Earth: the debris comes to life.
    // C: dig.c dig
    pub(super) fn debris_alive(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let pm = match self.rn2(2) {
            0 => M::XORN,
            _ => M::EARTH_ELEMENTAL,
        };
        let mndx = self.species_index(pm);
        if self
            .makemon(mndx, Some(at), MmFlags::NOMSG, events)
            .is_some()
        {
            say(events, Messages::debris_comes_to_life(self.locale));
        }
    }
}
