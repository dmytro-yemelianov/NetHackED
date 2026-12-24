//! The flight of an IMMEDIATE wand or spell (zap.c `bhit`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_types::{Coord, Direction, DoorState, Tile};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::throw::{closed_door, zap_pos};
use crate::world::SimulationWorld;

use super::BridgeMagic;

impl SimulationWorld {
    /// C `bhit(ddx, ddy, range, ZAPPED_WAND, bhitm, bhito, &obj)`: the wand
    /// `obj` flies `range` squares, and three fewer for each monster it hits.
    /// Its place is `bhitpos`, which the debris of a bridge moves (`scatter`):
    /// the wand flies on from where the last of it fell.
    /// C does not come back from the hero's death; here the flight ends.
    // C: part of zap.c bhit
    pub(super) fn bhit_zapped(
        &mut self,
        obj: ItemId,
        dir: Direction,
        mut range: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let (dx, dy) = dir.delta();
        let mut shopdoor = false;
        let (start, mut path) = (events.len(), Vec::new());
        self.attack.bhitpos = Some(self.hero_coord());
        while range > 0 {
            range -= 1;
            let Some(at) = self.attack.bhitpos else {
                break;
            };
            let Some(next) = isok(at.x as i32 + dx as i32, at.y as i32 + dy as i32) else {
                break;
            };
            self.attack.bhitpos = Some(next);
            path.push(next);
            self.zap_map(next, obj, 0, events);
            if self.ending.game.is_some() {
                break;
            }
            // terrain might have changed
            let tile = self.level.get_tile(next).clone();
            if self.bhit_strikes(obj, next, &mut range, events) {
                break;
            }
            if matches!(tile, Tile::Door { .. } | Tile::SecretDoor { .. }) {
                shopdoor |= self.bolt_at_door(obj, next, events);
            }
            if self.ending.game.is_some() {
                break;
            }
            if !zap_pos(&tile) || closed_door(self.level.get_tile(next)) {
                self.bhitpos_back(dx as i32, dy as i32);
                break;
            }
        }
        events.insert(start, GameEvent::BeamPropagated { path });
        if shopdoor && self.ending.game.is_none() {
            self.pay_for_damage("destroy", false, events);
        }
    }

    /// `bhit` at who and what is on a square; true when `bhitm` ends the
    /// flight there.
    // C: part of zap.c bhit
    fn bhit_strikes(
        &mut self,
        obj: ItemId,
        at: Coord,
        range: &mut i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if let Some(mtmp) = self.m_at(at) {
            if self.bhitm(mtmp, obj, events) {
                return true;
            }
            *range -= 3;
        } else if self.otyp(obj) == Some(K::WAN_PROBING) {
            self.level.remembered_unseen.remove(&at);
        }
        if self.ending.game.is_none() && self.bhitpile(obj, at, 0, events) != 0 {
            *range -= 1;
        }
        false
    }

    /// C `gb.bhitpos.x -= ddx; gb.bhitpos.y -= ddy`.
    pub(crate) fn bhitpos_back(&mut self, dx: i32, dy: i32) {
        let back = |c: Coord| Coord::new((c.x as i32 - dx) as usize, (c.y as i32 - dy) as usize);
        self.attack.bhitpos = self.attack.bhitpos.and_then(back);
    }

    /// `bhit` at a door: whether the hero broke a shop's.
    // C: part of zap.c bhit
    fn bolt_at_door(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let otyp = self.otyp(obj);
        if otyp.and_then(BridgeMagic::of).is_none() || !self.doorlock(obj, at, events) {
            return false;
        }
        let striking = otyp == Some(K::WAN_STRIKING);
        if self.cansee(at) || (striking && !self.deaf()) {
            self.learnwand(obj);
        }
        let state = DoorState::Broken;
        let broken = matches!(self.level.get_tile(at), Tile::Door { state: s, .. } if *s == state);
        if !broken || self.in_rooms(at, SHOPBASE).is_empty() {
            return false;
        }
        self.add_damage(at, crate::shk::SHOP_DOOR_COST);
        true
    }
}
