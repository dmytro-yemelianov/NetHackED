//! The boomerang's flight (C `zap.c boomhit`) and its hit on the hero
//! (C `mthrowu.c thitu`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use super::drawn::FlightDraw;
use super::flight::{closed_door, isok, zap_pos};
use super::Shot;
use crate::events::GameEvent;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// The boomerang's curved path: `Some(None)` when the hero catches it,
    /// `Some(Some(mon))` for the monster it stops at, `None` when it falls.
    /// Not modelled: the left-handed hero's clockwise path (handedness).
    // C: zap.c boomhit
    pub(super) fn boomhit(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> Option<Option<ActorId>> {
        let spe = self
            .arena
            .items
            .get(obj)
            .map_or(0, |i| i32::from(i.enchantment));
        // C shows S_boomleft and S_boomright by turns, not the object
        let mut draw = self.flight_draw(obj, false, events);
        let met = self.boomhit_walk((obj, spe), shot, &mut draw, events);
        draw.end(events);
        met
    }

    /// `boomhit`'s loop.
    // C: zap.c boomhit
    fn boomhit_walk(
        &mut self,
        (obj, spe): (ItemId, i32),
        shot: &mut Shot,
        draw: &mut FlightDraw,
        events: &mut Vec<GameEvent>,
    ) -> Option<Option<ActorId>> {
        const XDIR: [isize; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];
        const YDIR: [isize; 8] = [0, -1, -1, -1, 0, 1, 1, 1];
        let mut nhits = (spe + 1).max(1);
        shot.bhitpos = self.hero_coord();
        let mut i = (0..8)
            .find(|&k| XDIR[k] == shot.dx && YDIR[k] == shot.dy)
            .unwrap_or(0) as isize;
        // URIGHTY: counterclockwise
        for ct in 0..10 {
            i = i.rem_euclid(8);
            let (dx, dy) = (XDIR[i as usize], YDIR[i as usize]);
            let x = shot.bhitpos.x as isize + dx;
            let y = shot.bhitpos.y as isize + dy;
            let Some(next) = isok(x, y) else {
                break;
            };
            shot.bhitpos = next;
            if let Some(m) = self.actor_at(next).filter(|m| *m != self.player_id) {
                self.m_respond(m, events);
                let was = nhits;
                nhits -= 1;
                if was < 0 {
                    return Some(Some(m));
                }
                if self.thitmonst(m, obj, shot, events) {
                    shot.thrown = None;
                }
                if shot.thrown.is_none() {
                    break;
                }
            }
            let tile = self.level.get_tile(next);
            if !zap_pos(tile) || closed_door(tile) {
                shot.bhitpos = isok(x - dx, y - dy).unwrap_or(next);
                break;
            }
            let back = next == self.hero_coord();
            if back && self.boomerang_caught(obj, spe, shot, events) {
                return Some(None);
            }
            if back {
                break;
            }
            self.draw_flight_at(draw, next);
            if self.boomerang_klonks(next, events) {
                break;
            }
            if ct % 5 != 0 {
                i -= 1; // C DIR_LEFT
            }
        }
        None
    }

    /// The boomerang falls on a sink, if one is at `at`.
    // C: zap.c boomhit
    fn boomerang_klonks(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let sink = matches!(self.level.get_tile(at), Tile::Sink { .. });
        if sink {
            if !self.deaf() {
                say(events, Messages::boomerang_klonk(self.locale));
            }
            self.wake_nearto(at, 20, events);
        }
        sink
    }

    /// The boomerang is back at the hero (zap.c boomhit): caught, or it
    /// hits a fumbling or unlucky catcher. Returns whether it was caught.
    fn boomerang_caught(
        &mut self,
        obj: ItemId,
        spe: i32,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let fumbling = self.uprop(Prop::Fumbling);
        let fumbles = fumbling.intrinsic != 0 || fumbling.extrinsic != 0;
        if fumbles || self.rn2(20) as i32 >= self.acurr(Attr::Dex) {
            // we hit ourselves
            let me = self.hero_target();
            let dam = self
                .weapon_obj(obj)
                .map_or(0, |wobj| self.dmgval(&wobj, &me));
            let dam = maybe_half_phys(dam, self.half_physical_damage());
            self.thitu(10 + spe, dam, &mut Some(obj), Some("boomerang"), events);
            self.endmultishot(shot, true, events);
            return false;
        }
        say(events, Messages::boomerang_line(true, self.locale));
        true
    }
}
