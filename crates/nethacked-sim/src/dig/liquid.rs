//! Liquid that flows into a hole (dig.c `liquid_flow`), card D1.

use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// The liquid of a C terrain number; `None` for any other.
pub(super) fn liquid_tile(typ: i32) -> Option<Tile> {
    [Tile::Lava, Tile::Moat, Tile::Pool]
        .into_iter()
        .find(|t| i32::from(t.typ()) == typ)
}

impl SimulationWorld {
    /// C `liquid_flow(x, y, typ, ttmp, fillmsg)`: the pool, moat or lava that
    /// `at` has become takes the trap (at `trap`), frees what was buried and
    /// harms who is there. `fillmsg` is the whole line, liquid and all.
    // C: dig.c liquid_flow
    pub(crate) fn liquid_flow(
        &mut self,
        at: Coord,
        typ: i32,
        trap: Option<Coord>,
        fillmsg: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) {
        // caller should have changed levl[x][y].typ to POOL, MOAT, or LAVA
        let tile = self.level.get_tile(at);
        if !tile.is_pool() && !tile.is_lava() {
            // C's impossible() names the trap; no play comes here
            // C: trap.c trapname
            return;
        }
        if let Some(trap) = trap {
            self.delfloortrap(trap, events); // will untrap monster if one is here
        }
        // if any objects were frozen here, they're released now
        self.obj_ice_effects(at, true);
        self.unearth_objs(at, events);
        if let Some(line) = fillmsg {
            say(events, line);
        }
        // handle object damage before hero damage; affects potential bones
        let pile = self.arena.items_at_floor(at);
        if !pile.is_empty() {
            if liquid_tile(typ).is_some_and(|t| t.is_lava()) {
                self.fire_damage_chain(&pile, true, true, at, events);
            } else {
                self.water_damage_chain(&pile, true, events);
            }
        }
        if at == self.hero_coord() {
            self.pooleffects(false, events);
        } else if let Some(mon) = self.m_at(at) {
            self.minliquid(mon, self.attack.mon_moving, events);
        }
    }
}
