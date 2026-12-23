//! Damage to a shop and its repair (card S2, C shk.c): `add_damage`, the list
//! `level.damagelist`, `shk_fixes_damage` and `fix_shop_damage`. The submodules: `repair`
//! mends one square, `pay` asks the hero for the cost, `dig` holds `shopdig` and dig.c
//! `watch_dig`, `drop` dokick.c `impact_drop`.

mod dig;
mod drop;
mod pay;
mod repair;

use nethacked_arena::ActorId;
use nethacked_dungeon::level::Damage;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, BOLT_LIM};

use super::query::after;
use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::vault::typ::{is_room, typ_of};
use crate::walls::SVALL;
use crate::world::{say, SimulationWorld};

/// C `REPAIR_DELAY` (mextra.h:113): the least delay between shop damage and its repair.
const REPAIR_DELAY: i64 = 5;

impl SimulationWorld {
    /// C `add_damage(x, y, cost)`: the square `at` waits for its shopkeeper's repair, and
    /// the hero may be asked for `cost`. A door counts only if it is a shop's entrance.
    // C: shk.c add_damage
    pub fn add_damage(&mut self, at: Coord, cost: i64) {
        if matches!(self.level.get_tile(at), Tile::Door { .. }) {
            // Don't schedule for repair unless it's a real shop entrance
            let shops = self.in_rooms(at, SHOPBASE);
            let entrance = shops.into_iter().any(|rmno| {
                let shkp = self.shop_keeper(rmno);
                let shd = shkp.and_then(|m| self.eshk(m)).map(|e| e.shd);
                shd.is_some_and(|d| i32::from(d.x) == at.x as i32 && i32::from(d.y) == at.y as i32)
            });
            if !entrance {
                return;
            }
        }
        let when = self.scheduler.turn as i64;
        let mut list = self.level.damagelist.iter_mut();
        if let Some(dam) = list.find(|d| d.place == at) {
            dam.cost += cost;
            dam.when = when; // needed by pay_for_damage()
            return;
        }
        let (typ, flags) = (typ_of(self.level.get_tile(at)).0, self.rm_flags(at));
        let dam = Damage {
            when,
            cost,
            place: at,
            typ,
            flags,
        };
        self.level.damagelist.insert(0, dam);
        // If player saw damage, display walls post-repair as walls, not stone
        if self.cansee(at) {
            self.level.set_seenv(at, SVALL);
        }
    }

    /// C `repairable_damage(dam, shkp)`: `shkp` can mend `dam` now: it is his, old enough,
    /// and no one is in the way.
    // C: shk.c repairable_damage
    fn repairable_damage(&self, dam: &Damage, shkp: ActorId) -> bool {
        if self.shk_impaired(Some(shkp)) {
            return false;
        }
        let at = dam.place;
        // too soon to fix it?
        if self.scheduler.turn as i64 - dam.when < REPAIR_DELAY {
            return false;
        }
        let u_at = self.hero_coord() == at;
        let mtmp = self.m_at(at);
        // is it a wall? don't fix if anyone is in the way
        if !is_room(dam.typ) {
            let through = |m| {
                self.mdat(m)
                    .is_some_and(nethacked_data::mondata::passes_walls)
            };
            if (u_at && !self.passes_walls())
                || self.arena.actors[shkp].coord == at
                || mtmp.is_some_and(|m| !through(m))
            {
                return false;
            }
        }
        // is it a trap? don't fix if hero or monster is in it
        if self.trap_at(at).is_some()
            && (u_at || mtmp.is_some_and(|m| self.arena.actors[m].mon.mtrapped))
        {
            return false;
        }
        self.damage_is_of(at, shkp)
    }

    /// C `strchr(in_rooms(x, y, SHOPBASE), ESHK(shkp)->shoproom)`: `at` is of `shkp`'s shop.
    pub(crate) fn damage_is_of(&self, at: Coord, shkp: ActorId) -> bool {
        let shoproom = self.eshk(shkp).map_or(0, |e| e.shoproom) as u8;
        self.in_rooms(at, SHOPBASE).contains(&shoproom)
    }

    /// C `find_damage(shkp)`: the first damage `shkp` could repair.
    // C: shk.c find_damage
    fn find_damage(&self, shkp: ActorId) -> Option<Damage> {
        if self.shk_impaired(Some(shkp)) {
            return None;
        }
        let mut list = self.level.damagelist.iter();
        list.find(|dam| self.repairable_damage(dam, shkp)).copied()
    }

    /// C `discard_damage_struct(dam)`: `dam` leaves the list, which holds one for a square.
    // C: shk.c discard_damage_struct
    fn discard_damage_struct(&mut self, dam: &Damage) {
        self.level.damagelist.retain(|d| d.place != dam.place);
    }

    /// C `discard_damage_owned_by(shkp)`: the damage to `shkp`'s shop is forgotten.
    // C: shk.c discard_damage_owned_by
    pub fn discard_damage_owned_by(&mut self, shkp: ActorId) {
        let mut list = std::mem::take(&mut self.level.damagelist);
        list.retain(|dam| !self.damage_is_of(dam.place, shkp));
        self.level.damagelist = list;
    }

    /// C `shk_fixes_damage(shkp)`: the shopkeeper mends one piece of his shop.
    // C: shk.c shk_fixes_damage
    pub fn shk_fixes_damage(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let Some(dam) = self.find_damage(shkp) else {
            return;
        };
        let m = &self.arena.actors[shkp];
        let near = i64::from((BOLT_LIM / 2) * (BOLT_LIM / 2));
        let shk_closeby = dist2(m.coord, self.hero_coord()) <= near;
        if self.canseemon(m) {
            let shk = self.shknam_cap(shkp);
            say(
                events,
                &Messages::shk_whispers(&shk, shk_closeby, self.locale),
            );
        } else if !self.deaf() && shk_closeby {
            if let Some(you) = self.you_hear() {
                say(events, &Messages::shk_mutters_unseen(you, self.locale));
            }
        }
        self.repair_damage(shkp, &dam, false, events);
        self.discard_damage_struct(&dam);
    }

    /// C `fix_shop_damage()`: on a level the hero comes back to, the shopkeepers catch up
    /// with their repairs, silently.
    // C: shk.c fix_shop_damage
    pub fn fix_shop_damage(&mut self, events: &mut Vec<GameEvent>) {
        // if this level has no shop damage, there's nothing to do
        if self.level.damagelist.is_empty() {
            return;
        }
        let fmon = self.fmon();
        let mut chain = fmon.as_slice();
        while let Some(shkp) = self.next_shkp(chain, false) {
            chain = after(chain, shkp);
            // if this shopkeeper isn't in his shop or can't move, skip
            if self.shk_impaired(Some(shkp)) {
                continue;
            }
            for dam in self.level.damagelist.clone() {
                if self.repair_damage(shkp, &dam, true, events) != 0 {
                    self.discard_damage_struct(&dam);
                }
            }
        }
    }
}
