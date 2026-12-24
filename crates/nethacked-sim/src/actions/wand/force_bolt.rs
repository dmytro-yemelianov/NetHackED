//! The path of the force bolt that the hero casts, until `spelleffects` goes
//! through `weffects`.

use nethacked_types::{Coord, Direction};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::throw::{closed_door, zap_pos};
use crate::world::SimulationWorld;

use super::BridgeMagic;

impl SimulationWorld {
    /// The squares that a force bolt comes to, up to the first monster on
    /// it: a drawbridge breaks as the bolt reaches it, before whoever stands
    /// there is struck.
    // not modelled: the range rn1(8, 6) of the spell, and bhitm and bhito of
    // what it meets (S1)
    // C: part of zap.c bhit
    pub(crate) fn force_bolt_path(
        &mut self,
        dir: Direction,
        events: &mut Vec<GameEvent>,
    ) -> Vec<Coord> {
        const RANGE: usize = 6;
        let (magic, mut path) = (BridgeMagic::Striking, Vec::new());
        let mut at = self.hero_coord();
        let dz = super::weffects::dz(dir);
        if dz != 0 {
            self.strikes_updown(at, magic, dz, events);
            return path;
        }
        let (dx, dy) = dir.delta();
        while path.len() < RANGE && (dx, dy) != (0, 0) {
            let Some(next) = isok(at.x as i32 + dx as i32, at.y as i32 + dy as i32) else {
                break;
            };
            self.zap_map_bridge(next, magic, events);
            let tile = self.level.get_tile(next);
            if self.ending.game.is_some() || !zap_pos(tile) || closed_door(tile) {
                break;
            }
            path.push(next);
            if self.m_at(next).is_some() {
                break;
            }
            at = next;
        }
        path
    }
}
