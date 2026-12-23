//! A fountain that overflows (fountain.c `dogushforth`).

use nethacked_data::ItemKindId as K;
use nethacked_i18n::FountainLine as Line;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;

use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dogushforth(drinking)`: pools along the hero's line of sight.
    // C: fountain.c dogushforth
    pub(crate) fn dogushforth(&mut self, drinking: i32, events: &mut Vec<GameEvent>) {
        let mut madepool = 0;
        let here = self.hero_coord();
        for at in self.do_clear_area(here, 7) {
            self.gush(at, &mut madepool, events);
        }
        if madepool == 0 {
            let line = match drinking != 0 {
                true => Line::ThirstQuenched,
                false => Line::Sprays,
            };
            say(events, line.text(self.locale));
        }
    }

    /// C `gush(x, y, poolcnt)`: every second square, the seldomer the
    /// farther, becomes a pool.
    // C: fountain.c gush
    fn gush(&mut self, at: Coord, poolcnt: &mut i32, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        if (at.x + at.y) % 2 != 0
            || at == here
            || self.rn2(1 + here.chebyshev_distance(at) as u32) != 0
            || !matches!(self.level.get_tile(at), Tile::Room)
            || self.sobj_at(K::BOULDER, at)
            || self.nexttodoor(at)
        {
            return;
        }
        if self.trap_at(at).is_some() && !self.delfloortrap(at, events) {
            return;
        }
        if *poolcnt == 0 {
            say(events, Line::Gushes.text(self.locale));
        }
        *poolcnt += 1;
        // Put a pool at x, y; no kelp!
        self.set_levltyp(at, Tile::Pool);
        self.level.remove_engraving(at);
        let chain = self.arena.items_at_floor(at);
        self.water_damage_chain(&chain, true, events);
        if let Some(mon) = self.m_at(at) {
            self.minliquid(mon, self.attack.mon_moving, events);
        }
    }

    /// C `nexttodoor(sx, sy)`: a door, or a hidden one, on the square or on
    /// one of its eight neighbours.
    // C: mkroom.c nexttodoor
    pub(crate) fn nexttodoor(&self, at: Coord) -> bool {
        let (x, y) = (at.x as i32, at.y as i32);
        (-1..=1).any(|dx| {
            (-1..=1).any(|dy| {
                crate::monmove::isok(x + dx, y + dy).is_some_and(|c| {
                    matches!(
                        self.level.get_tile(c),
                        Tile::Door { .. } | Tile::SecretDoor { .. }
                    )
                })
            })
        })
    }
}
