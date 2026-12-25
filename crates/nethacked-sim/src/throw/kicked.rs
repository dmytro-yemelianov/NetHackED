//! The flight of a kicked object (C zap.c `bhit` for `KICKED_WEAPON`) and
//! whom it reaches.

use nethacked_arena::{ActorId, ItemId, ItemLocation, MApType};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, ItemClass, Tile, TrapType};

use super::flight::{closed_door, isok, zap_pos};
use super::Shot;
use crate::events::GameEvent;
use crate::throw::drawn::FlightDraw;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

/// What stopped a kicked object.
enum Met {
    Nothing,
    Monster(ActorId),
    /// It is gone, or a shopkeeper has caught it.
    Gone,
}

impl SimulationWorld {
    /// The kicked `obj`, which is on no list, flies from the square next to
    /// the hero toward `dir` for `range`, and may hit a monster: the square
    /// it ends on, or `None` when it is gone.
    // C: part of dokick.c really_kick_object
    pub(crate) fn kicked_flies(
        &mut self,
        obj: ItemId,
        dir: Direction,
        range: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        let mut shot = Shot::new(dir, self.hero_coord());
        shot.kicked = true;
        let mut draw = self.flight_draw(obj, false, events);
        let met = self.bhit_kicked(obj, &mut shot, range, &mut draw, events);
        draw.end(events);
        self.transient_light_cleanup(events);
        let mon = match met {
            Met::Gone => return None,
            Met::Nothing => return Some(shot.bhitpos),
            Met::Monster(mon) => mon,
        };
        self.attack.bhitpos = Some(shot.bhitpos);
        self.attack.notonhead = self.arena.actors[mon].coord != shot.bhitpos;
        let gone = if self.arena.items[obj].class == ItemClass::Coin {
            self.ghitm(mon, obj, events) // caught?
        } else {
            self.thitmonst(mon, obj, &mut shot, events) // hit && used up?
        };
        let there = !gone && self.arena.items.contains_key(obj);
        there.then_some(shot.bhitpos)
    }

    /// `bhit`: a missile keeps going through a shade that it does not harm,
    /// and past a mimic posing as an object, which she is likely aiming to
    /// throw over, unless she knows that a monster is there.
    // C: part of `bhit` (zap.c)
    pub(super) fn flies_past(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let glyph = self.glyph_at(at);
        let known = matches!(glyph, Shown::Monster(_) | Shown::Warning | Shown::Invisible);
        self.shade_miss((self.player_id, mon), Some(obj), true, true, events)
            || (self.arena.actors[mon].mon.m_ap_type == MApType::Object && !known)
    }

    /// C `bhit(u.dx, u.dy, range, KICKED_WEAPON, ...)`: the object starts one
    /// square in front of the hero.
    // C: zap.c bhit
    fn bhit_kicked(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        range: i32,
        draw: &mut FlightDraw,
        events: &mut Vec<GameEvent>,
    ) -> Met {
        let step = |c: Coord, s: &Shot| isok(c.x as isize + s.dx, c.y as isize + s.dy);
        let Some(start) = step(shot.bhitpos, shot) else {
            return Met::Nothing;
        };
        shot.bhitpos = start;
        for _ in 1..range {
            let from = shot.bhitpos;
            let Some(next) = step(from, shot) else {
                break;
            };
            shot.bhitpos = next;
            if self.shkcatch_pick(obj, next, events).is_some() {
                return Met::Gone; // alert shk caught it
            }
            let tile = self.level.get_tile(next).clone();
            if matches!(tile, Tile::Water | Tile::LavaWall) {
                break;
            }
            self.shines_in_flight(obj, next, events);
            if let Some(met) = self.kicked_at_bars(obj, (start, from, next), events) {
                shot.bhitpos = from;
                return met;
            }
            let mon = self.m_at(next);
            if mon.is_none() && self.stuck_in_web(obj, next, events) {
                break;
            }
            let mon = mon.filter(|&m| !self.flies_past(m, obj, next, events));
            if let Some(mon) = mon {
                if self.cansee(next) && !self.canspotmon(&self.arena.actors[mon]) {
                    self.map_invisible(next);
                }
                return Met::Monster(mon);
            }
            if let Some(met) = self.kicked_drops(obj, next, events) {
                return met;
            }
            if !zap_pos(&tile) || closed_door(&tile) {
                shot.bhitpos = from;
                break;
            }
            if self.cansee(next) {
                self.unmap_invisible(next);
            }
            self.draw_flight_at(draw, next);
            // kicked objects fall in pools, physical objects fall onto sink
            if self.is_pool_or_lava(next) || matches!(tile, Tile::Sink { .. }) {
                break;
            }
        }
        Met::Nothing
    }

    /// `bhit`: iron bars at `next` stop the object, or it passes; never on a
    /// point-blank kick, from `start`, unless it is too big.
    // C: zap.c bhit
    fn kicked_at_bars(
        &mut self,
        obj: ItemId,
        (start, from, next): (Coord, Coord, Coord),
        events: &mut Vec<GameEvent>,
    ) -> Option<Met> {
        if *self.level.get_tile(next) != Tile::IronBars {
            return None;
        }
        let always = i32::from(from != start && self.rn2(5) == 0);
        let mut left = Some(obj);
        self.hits_bars(&mut left, from, next, always, 1, events)
            .then(|| left.map_or(Met::Gone, |_| Met::Nothing))
    }

    /// `bhit`: gold stops at the first pile, and any object may fall down the
    /// stairs or the hole at `at`.
    // C: zap.c bhit
    fn kicked_drops(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> Option<Met> {
        let coins = self.arena.items[obj].class == ItemClass::Coin;
        if coins && !self.arena.items_at_floor(at).is_empty() {
            return Some(Met::Nothing);
        }
        let costly = self.costly_spot(at);
        if !self.ship_object(obj, at, costly, events) {
            return None;
        }
        // ship_object() will have taken care of shop billing
        let item = self.arena.items.get(obj);
        let gone = item.is_none_or(|i| i.location == ItemLocation::Migrating);
        Some(if gone { Met::Gone } else { Met::Nothing })
    }

    /// `bhit`: whether a web at `at` holds the object in flight.
    // C: zap.c bhit
    fn stuck_in_web(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.trap_at(at) != Some(TrapType::Web) || self.rn2(3) != 0 {
            return false;
        }
        if self.cansee(at) {
            let name = self.yname2_observe(obj);
            say(events, &Messages::stuck_in_web(&name, self.locale));
            if let Some(trap) = self.level.traps.get_mut(&at) {
                trap.tseen = true;
            }
        }
        true
    }
}
