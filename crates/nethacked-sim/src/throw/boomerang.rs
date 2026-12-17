//! The boomerang's flight (C `zap.c boomhit`) and its hit on the hero
//! (C `mthrowu.c thitu`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::Prop;
use nethacked_i18n::Messages;

use super::flight::{closed_door, isok, zap_pos};
use super::Shot;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// The boomerang's curved path: `Some(None)` when the hero catches it,
    /// `Some(Some(mon))` for the monster it stops at, `None` when it falls.
    /// Not modelled: the left-handed hero's clockwise path (handedness),
    /// sinks.
    // C: zap.c boomhit
    pub(super) fn boomhit(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> Option<Option<ActorId>> {
        const XDIR: [isize; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];
        const YDIR: [isize; 8] = [0, -1, -1, -1, 0, 1, 1, 1];
        let spe = self
            .arena
            .items
            .get(obj)
            .map_or(0, |i| i32::from(i.enchantment));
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
                // not modelled: m_respond (a shrieker's shriek, M5b)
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
            if next == self.hero_coord() {
                if self.boomerang_caught(obj, spe, shot, events) {
                    return Some(None);
                }
                break;
            }
            if ct % 5 != 0 {
                i -= 1; // C DIR_LEFT
            }
        }
        None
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
            self.boomerang_hits_hero(obj, spe, shot, events);
            return false;
        }
        say(events, Messages::boomerang_line(true, self.locale));
        true
    }

    /// C `thitu(10 + obj->spe, dmgval(obj, &youmonst), &obj, "boomerang")`
    /// from `boomhit`, then `endmultishot(TRUE)`.
    fn boomerang_hits_hero(
        &mut self,
        obj: ItemId,
        spe: i32,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(wobj) = self.weapon_obj(obj) else {
            return;
        };
        let me = self.hero_target();
        let dam = self.dmgval(&wobj, &me);
        let dam = if self.half_physical_damage() {
            (dam + 1) / 2
        } else {
            dam
        };
        // C thitu (mthrowu.c:75): u.uac + tlev <= rnd(20) misses
        let ac = self.arena.actors.get(self.player_id).map_or(10, |p| p.ac);
        let tlev = 10 + spe;
        let dieroll = self.rnd(20) as i32;
        if ac + tlev <= dieroll {
            let close = ac + tlev > dieroll - 2;
            say(
                events,
                &Messages::thitu_miss("a boomerang", close, self.locale),
            );
        } else {
            say(
                events,
                &Messages::thitu_hit("a boomerang", dam, self.locale),
            );
            self.losehp(dam, Killer::an("boomerang"), events);
        }
        self.endmultishot(shot, true, events);
    }
}
