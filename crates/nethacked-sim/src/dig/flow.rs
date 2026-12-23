//! Pits a ray of digging opens beside the hero's own (dig.c
//! `adj_pit_checks`, `pit_flow`), card D1. `zap_dig` calls both (M7).
#![allow(dead_code)] // zap_dig's (M7)

use nethacked_i18n::{AdjPit, Messages};
use nethacked_types::{Coord, Tile, TrapVl};

use super::liquid::liquid_tile;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::trap::pits::DIRS;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `adj_pit_checks(cc, msg)`: whether a pit may open at `at`, beside
    /// the pit the hero is in; else C's `msg`, if it has one.
    // C: dig.c adj_pit_checks
    pub(crate) fn adj_pit_checks(&mut self, at: Coord) -> Result<(), Option<AdjPit>> {
        // C clears `room->flags`, W_NONDIGGABLE among them, before it reads
        // that bit: the rock never glows
        if let Some(sq) = self.level.sq.get_mut(&at) {
            sq.nondiggable = false;
        }
        let why = match self.level.get_tile(at) {
            // this is handled by the caller
            t if t.is_pool() || t.is_lava() => return Err(None),
            // dighole() isn't prepared to deal with this case
            t if t.is_closed_door() || t.is_wall() => AdjPit::Foundation,
            Tile::SecretDoor { .. } => AdjPit::Foundation,
            Tile::Tree { .. } => AdjPit::Roots,
            Tile::Stone | Tile::SecretCorr => return Ok(()),
            Tile::IronBars => AdjPit::Bars,
            Tile::Sink { .. } => AdjPit::Plumbing,
            _ if self.on_ladder(at) => AdjPit::Ladder,
            Tile::Fountain { .. } => AdjPit::Supporting("fountain"),
            Tile::Throne { .. } => AdjPit::Supporting("throne"),
            Tile::Altar { .. } | Tile::HighAltar { .. } => AdjPit::Supporting("altar"),
            Tile::Stairs { .. } | Tile::BranchStairs { .. } => AdjPit::Supporting("stairs"),
            Tile::Drawbridge { open: true } => AdjPit::Supporting("drawbridge"),
            _ => return Ok(()),
        };
        Err(Some(why))
    }

    /// C `pit_flow(trap, filltyp)`: the pit at `at` and all that join it
    /// fill up with the liquid.
    // C: dig.c pit_flow
    pub(crate) fn pit_flow(&mut self, at: Coord, filltyp: i32, events: &mut Vec<GameEvent>) {
        let Some(liquid) = liquid_tile(filltyp) else {
            return;
        };
        let Some(trap) = self.level.traps.get(&at).filter(|t| is_pit(t.trap_type)) else {
            return;
        };
        let joins = match trap.vl {
            TrapVl::Conjoined(sides) => sides,
            _ => 0,
        };
        let line = (at == self.hero_coord())
            .then(|| Messages::flows_from_the_adjacent_pit(liquid.is_lava(), self.locale));
        self.level.set_tile(at, liquid);
        self.liquid_flow(at, filltyp, Some(at), line.as_deref(), events);
        for (idx, (dx, dy)) in DIRS.into_iter().enumerate() {
            if joins & (1 << idx) != 0 {
                if let Some(next) = isok(at.x as i32 + dx, at.y as i32 + dy) {
                    self.pit_flow(next, filltyp, events);
                }
            }
        }
    }
}
