//! An object that is launched and rolls or flies over the level: a rolling
//! boulder trap's boulder (trap.c), card T3.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{mondata, ItemKindId as K};
use nethacked_i18n::{Crash, Messages, Rumbling};
use nethacked_types::{Coord, DoorState, Tile, TrapType};

use crate::carry_over::{migr, DigInfo, LaunchPlace};
use crate::dig::{MAY_DESTROY, MAY_FRACTURE, MAY_HIT, VIS_EFFECTS};
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::props::effects::dist2;
use crate::throw::closed_door;
use crate::throw::drawn::FlightDraw;
use crate::vault::typ::is_stwall;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// C hack.h:1347: `launch_obj`'s `style`.
pub(crate) const ROLL: i32 = 0x01;
pub(crate) const LAUNCH_UNSEEN: i32 = 0x40;
pub(crate) const LAUNCH_KNOWN: i32 = 0x80;

/// The object on its way, C's `singleobj` with the variables of the loop.
#[derive(Debug, Clone, Copy)]
struct Launched {
    obj: ItemId,
    /// C `otyp == BOULDER`; another boulder may take its place.
    boulder: bool,
    /// C `style == ROLL`.
    rolls: bool,
    at: Coord,
    /// C `dx`, `dy`.
    way: (i32, i32),
    /// The squares left after this one.
    dist: i32,
    /// C `x2`, `y2`: where it comes to rest.
    end: Coord,
}

impl Launched {
    fn next(&self) -> Option<Coord> {
        isok(self.at.x as i32 + self.way.0, self.at.y as i32 + self.way.1)
    }
}

/// What a square does to the object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flight {
    /// It goes on.
    On,
    /// It comes to rest at `end`.
    Stops,
    /// C `used_up`.
    UsedUp,
}

impl SimulationWorld {
    /// C `launch_drop_spot(obj, x, y)`: where a bones file puts the object
    /// that is on its way; `None` when none is.
    // C: trap.c launch_drop_spot
    fn launch_drop_spot(&mut self, obj: Option<(ItemId, Coord)>) {
        self.carry.launchplace = obj.map(|(item, at)| LaunchPlace { item, at });
    }

    /// C `launch_in_progress`.
    // C: trap.c launch_in_progress
    pub(crate) fn launch_in_progress(&self) -> bool {
        self.carry.launchplace.is_some()
    }

    /// C `force_launch_placement`: the hero died while the object was on its
    /// way.
    // C: trap.c force_launch_placement
    pub(crate) fn force_launch_placement(&mut self, events: &mut Vec<GameEvent>) {
        let Some(LaunchPlace { item, at }) = self.carry.launchplace else {
            return;
        };
        // C keeps the pointer of an object that a mine has blown up
        let Some(obj) = self.arena.items.get_mut(item) else {
            return;
        };
        obj.trapped = false;
        self.place_object_with(item, at, events);
    }

    /// C `launch_obj(otyp, x1, y1, x2, y2, style)`: moves an object of type
    /// `otyp` from `from` to `to`. 0 if there was none, 1 if it was launched
    /// and placed, 2 if it was used up.
    // not modelled: curs_on_u and nh_delay_output, the terminal's own (M8)
    // C: trap.c launch_obj
    pub(crate) fn launch_obj(
        &mut self,
        otyp: i32,
        from: Coord,
        to: Coord,
        style: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let otyp = K(otyp as u16);
        let Some((obj, from, to)) = self.take_launched(otyp, from, to, events) else {
            return 0;
        };
        let way = (
            (to.x as i32 - from.x as i32).signum(),
            (to.y as i32 - from.y as i32).signum(),
        );
        let mut l = Launched {
            obj,
            boulder: otyp == K::BOULDER,
            rolls: style & ROLL != 0,
            at: from,
            way,
            dist: from.chebyshev_distance(to) as i32,
            end: to,
        };
        self.attack.bhitpos = Some(from);
        if style & LAUNCH_UNSEEN != 0 && l.boulder {
            self.boulder_starts(l, events);
        } else if style & LAUNCH_KNOWN != 0 {
            // use otrapped as a flag to ohitmon
            self.arena.items[obj].trapped = true;
        }
        // the starting spot, so that a rolling boulder will still launch
        self.launch_drop_spot(Some((obj, from)));
        let mut draw = self.flight_draw(obj, false, events);
        let flight = self.launched_way(&mut l, &mut draw, events);
        let ended = self.ending.game.is_some();
        if flight != Flight::UsedUp && !ended {
            self.draw_flight_at(&mut draw, l.end); // it lies there next
        }
        draw.end(events);
        if ended {
            return 2; // really_done has placed it
        }
        self.launch_drop_spot(None);
        if flight == Flight::UsedUp {
            return 2;
        }
        self.arena.items[l.obj].trapped = false;
        self.lay_down(l.obj, l.end, events);
        1
    }

    /// `launch_obj`'s loop, until the object stops or the game is over.
    // C: trap.c launch_obj
    fn launched_way(
        &mut self,
        l: &mut Launched,
        draw: &mut FlightDraw,
        events: &mut Vec<GameEvent>,
    ) -> Flight {
        let mut flight = Flight::On;
        while l.dist > 0 && flight == Flight::On && self.ending.game.is_none() {
            l.dist -= 1;
            self.draw_flight_at(draw, l.at);
            flight = self.launched_step(l, events);
        }
        flight
    }

    /// `launch_obj`'s object off the floor of `from`, or for a boulder of
    /// `to`, and the two ends in the order it goes.
    // C: trap.c launch_obj
    fn take_launched(
        &mut self,
        otyp: K,
        from: Coord,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<(ItemId, Coord, Coord)> {
        // try the other side too, for rolling boulder traps
        let (otmp, from, to) = match self.sobj_here(otyp, from) {
            Some(otmp) => (otmp, from, to),
            None if otyp == K::BOULDER => (self.sobj_here(otyp, to)?, to, from),
            None => return None,
        };
        let single = if self.arena.items[otmp].quantity == 1 {
            self.take_off_floor(otmp, from);
            self.maybe_unhide_at(from, events);
            otmp
        } else {
            let single = self.splitobj(otmp, 1);
            self.take_off_floor(single, from);
            single
        };
        // in case you're using a pick-axe to chop the boulder that's being
        // launched, the next dig attempt is a new effort
        if matches!(otyp, K::BOULDER | K::STATUE) && self.carry.digging.pos == Some(from) {
            self.carry.digging = DigInfo::default();
        }
        Some((single, from, to))
    }

    /// C `obj_extract_self(obj)` of an object on the floor of `at`.
    // C: mkobj.c remove_object
    pub(crate) fn take_off_floor(&mut self, obj: ItemId, at: Coord) {
        self.arena.set_location(obj, ItemLocation::Limbo);
        if self.otyp(obj) == Some(K::BOULDER) {
            self.recalc_block_point(at);
        }
    }

    /// C `place_object(obj, x, y)` with what a boulder does to the view.
    // C: mkobj.c place_object
    pub(crate) fn lay_down(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        self.place_object_with(obj, at, events);
        if self.otyp(obj) == Some(K::BOULDER) {
            self.recalc_block_point(at);
        }
    }

    /// `launch_obj`'s line of a boulder whose trap the hero did not trigger.
    // not modelled: Soundeffect (M8)
    // C: trap.c launch_obj
    fn boulder_starts(&mut self, l: Launched, events: &mut Vec<GameEvent>) {
        if self.cansee(l.at) {
            let what = self.xname_observe(l.obj);
            let line = Messages::boulder_starts_to_roll(self.you_see(), &what, self.locale);
            say(events, &line);
            return;
        }
        let what = if self.hallucination() {
            Rumbling::Bowling
        } else if dist2(l.at, self.hero_coord()) <= 4 * 4 {
            Rumbling::Nearby
        } else {
            Rumbling::Distant
        };
        if let Some(hears) = self.you_hear() {
            say(events, &Messages::rumbling(hears, what, self.locale));
        }
    }

    /// One turn of `launch_obj`'s loop: the object comes to the next square.
    // C: trap.c launch_obj
    fn launched_step(&mut self, l: &mut Launched, events: &mut Vec<GameEvent>) -> Flight {
        let Some(at) = l.next() else {
            l.end = l.at; // use current spot for final boulder placement
            return Flight::Stops;
        };
        l.at = at;
        self.attack.bhitpos = Some(at);
        let mut flight = self.launched_at_someone(*l, events);
        if flight == Flight::On && l.rolls {
            flight = self.rolls_over(l, events);
        }
        if flight != Flight::On || self.ending.game.is_some() {
            return flight;
        }
        if l.boulder {
            self.boulder_breaks_door(*l, events);
        }
        self.launched_at_wall(l, events)
    }

    /// `launch_obj`: the object meets a monster or the hero.
    // C: trap.c launch_obj
    fn launched_at_someone(&mut self, l: Launched, events: &mut Vec<GameEvent>) -> Flight {
        if let Some(mon) = self.m_at(l.at) {
            let giant = self.mdat(mon).is_some_and(mondata::throws_rocks);
            if l.boulder && giant && self.rn2(3) != 0 {
                if self.cansee(l.at) {
                    let who = self.monster_view(mon);
                    say(events, &Messages::snatches_the_boulder(&who, self.locale));
                }
                self.arena.items[l.obj].trapped = false;
                let _ = self.mpickobj(mon, l.obj, events);
                return Flight::UsedUp;
            }
            let range = if l.rolls { -1 } else { l.dist };
            if self.ohitmon(mon, l.obj, range, false, events) {
                return Flight::UsedUp;
            }
        } else if l.at == self.hero_coord() {
            let target = self.hero_target();
            let weapon = self.weapon_obj(l.obj);
            let dam = weapon.map_or(0, |o| self.dmgval(&o, &target));
            if self.moveloop.multi != 0 {
                self.nomul();
            }
            let dam = maybe_half_phys(dam, self.half_physical_damage());
            let tlev = 9 + i32::from(self.arena.items[l.obj].enchantment);
            let mut obj = Some(l.obj);
            if self.thitu(tlev, dam, &mut obj, None, events) {
                self.stop_occupation(events);
            }
            if obj.is_none() {
                return Flight::UsedUp;
            }
        }
        Flight::On
    }

    /// `launch_obj`: what lies on the square a rolling object comes to.
    // C: trap.c launch_obj
    fn rolls_over(&mut self, l: &mut Launched, events: &mut Vec<GameEvent>) -> Flight {
        if self.ending.game.is_some() {
            return Flight::Stops;
        }
        if self.down_gate(l.at) != -1 && self.ship_object(l.obj, l.at, false, events) {
            return Flight::UsedUp;
        }
        if l.boulder {
            let flight = self.boulder_on_trap(l, events);
            if flight != Flight::On {
                return flight;
            }
        }
        if self.flooreffects(l.obj, l.at, "fall", events) {
            return Flight::UsedUp;
        }
        if l.boulder {
            self.boulder_sets_another_rolling(l, events);
        }
        Flight::On
    }

    /// `launch_obj`: the boulder rolls onto a trap.
    // C: trap.c launch_obj
    fn boulder_on_trap(&mut self, l: &mut Launched, events: &mut Vec<GameEvent>) -> Flight {
        match self.trap_at(l.at) {
            Some(TrapType::Landmine) if self.rn2(10) > 2 => {
                self.boulder_on_mine(*l, events);
                Flight::UsedUp
            }
            Some(TrapType::LevelTeleport) => {
                // 20% chance of picking current level; 100% chance for that
                // if in single-level branch (Knox) or in endgame
                let newlev = self.random_teleport_level();
                // if trap doesn't work, skip "disappears" message
                if newlev == self.cur_depth() {
                    return Flight::On;
                }
                self.boulder_teleports(*l, Some(newlev), events);
                Flight::UsedUp
            }
            Some(TrapType::Teleport) => {
                self.boulder_teleports(*l, None, events);
                Flight::UsedUp
            }
            Some(TrapType::Pit | TrapType::SpikedPit | TrapType::Hole | TrapType::TrapDoor) => {
                // the boulder won't be used up if there is a monster in the
                // trap; stop rolling anyway
                l.end = l.at;
                match self.flooreffects(l.obj, l.at, "fall", events) {
                    true => Flight::UsedUp,
                    false => Flight::Stops,
                }
            }
            _ => Flight::On,
        }
    }

    /// `launch_obj`: the boulder and the mine blow up.
    // C: trap.c launch_obj
    fn boulder_on_mine(&mut self, l: Launched, events: &mut Vec<GameEvent>) {
        let seen = self.cansee(l.at);
        say(events, Messages::boulder_triggers_a_mine(seen, self.locale));
        self.deltrap(l.at, events);
        let _ = self.level.remove_engraving(l.at); // del_engr_at
        self.lay_down(l.obj, l.at, events);
        self.arena.items[l.obj].trapped = false;
        self.fracture_rock(l.obj, events);
        let scflags = MAY_DESTROY | MAY_HIT | MAY_FRACTURE | VIS_EFFECTS;
        let _ = self.scatter(l.at, 4, scflags, None, events);
    }

    /// `launch_obj`: the boulder is gone to another place of the level, or
    /// to the level at depth `newlev`.
    // C: trap.c launch_obj
    fn boulder_teleports(&mut self, l: Launched, newlev: Option<i32>, events: &mut Vec<GameEvent>) {
        if self.cansee(l.at) {
            say(events, Messages::rolling_boulder_disappears(self.locale));
        } else if !self.deaf() {
            if let Some(hears) = self.you_hear() {
                say(events, &Messages::rumbling_stops(hears, self.locale));
            }
        }
        self.arena.items[l.obj].trapped = false;
        if let Some(newlev) = newlev {
            self.add_to_migration(l.obj);
            let (branch, dlevel) = self.get_level(newlev);
            let mut migrating = self.carry.migrating_objs.iter_mut();
            if let Some(entry) = migrating.find(|m| m.item == l.obj) {
                entry.dst = (branch as i16, dlevel as i16);
                entry.flags = migr::RANDOM;
            }
        } else {
            let _ = self.rloco(l.obj, events);
        }
        self.seetrap(l.at);
    }

    /// `launch_obj`: the boulder stops at another one, which rolls on in its
    /// place.
    // not modelled: Soundeffect (M8)
    // C: trap.c launch_obj
    fn boulder_sets_another_rolling(&mut self, l: &mut Launched, events: &mut Vec<GameEvent>) {
        let Some(other) = self.sobj_here(K::BOULDER, l.at) else {
            return;
        };
        let blocked = |c: Coord| self.level.get_tile(c).is_obstructed();
        let how = if !self.cansee(l.at) {
            Crash::Unseen
        } else if l.dist == 0 || l.next().is_none_or(blocked) {
            Crash::Hits
        } else {
            Crash::SetsInMotion
        };
        if let Some(hears) = self.you_hear() {
            say(events, &Messages::boulders_crash(hears, how, self.locale));
        }
        self.take_off_floor(other, l.at);
        // pass off the otrapped flag to the next boulder
        self.arena.items[other].trapped = self.arena.items[l.obj].trapped;
        self.arena.items[l.obj].trapped = false;
        self.lay_down(l.obj, l.at, events);
        l.obj = other;
        self.wake_nearto(l.at, 10 * 10, events);
    }

    /// `launch_obj`: a closed door does not stop the boulder.
    // C: trap.c launch_obj
    fn boulder_breaks_door(&mut self, l: Launched, events: &mut Vec<GameEvent>) {
        let mut tile = self.level.get_tile(l.at).clone();
        if !closed_door(&tile) {
            return;
        }
        if self.cansee(l.at) {
            say(
                events,
                Messages::boulder_crashes_through_a_door(self.locale),
            );
        }
        if let Tile::Door { state, .. } = &mut tile {
            *state = DoorState::Broken;
            self.level.set_tile(l.at, tile);
        }
        if l.dist != 0 {
            self.recalc_block_point(l.at);
        }
    }

    /// `launch_obj`: if about to hit something, do so now.
    // C: trap.c launch_obj
    fn launched_at_wall(&mut self, l: &mut Launched, events: &mut Vec<GameEvent>) -> Flight {
        let Some(ahead) = l.next().filter(|_| l.dist > 0) else {
            return Flight::On;
        };
        let tile = self.level.get_tile(ahead);
        if matches!(tile, Tile::IronBars) {
            l.end = l.at; // object stops here
            let mut obj = Some(l.obj);
            let always_hit = i32::from(self.rn2(20) == 0);
            if self.hits_bars(&mut obj, l.at, ahead, always_hit, 0, events) {
                return match obj {
                    Some(_) => Flight::Stops,
                    None => Flight::UsedUp,
                };
            }
        } else if is_stwall(tile.typ() as i8) || matches!(tile, Tile::Tree { .. }) {
            l.end = l.at; // object stops here
            if !self.deaf() {
                say(events, Messages::thump(self.locale));
            }
            self.wake_nearto(l.at, 16, events);
            return Flight::Stops;
        }
        Flight::On
    }
}
