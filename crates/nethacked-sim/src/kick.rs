//! The hero's kick (C dokick.c): `dokick`, a kick at nothing, at something
//! hard and at a door. A monster is in [`monster`], what lies on the floor in
//! [`object`], furniture and secret doors in [`fixture`].

mod fixture;
mod monster;
mod object;

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{digests, is_giant, is_watch, nolimbs, passes_walls};
use nethacked_data::mondata::{slithy, verysmall};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{CannotKick, KickLine, Messages, WoundedLeg};
use nethacked_types::{Coord, Direction, DoorState, Tile};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::shk::SHOP_DOOR_COST;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::maybe_half_phys;
use crate::world::{say, SimulationWorld};

/// The square kicked, `None` off the map, and the way there.
#[derive(Clone, Copy)]
struct Aim {
    at: Option<Coord>,
    dir: (i32, i32),
}

/// C `kickstr`'s name of the terrain (`gm.maploc`).
// C: dokick.c kickstr
fn kicked_terrain(tile: Option<&Tile>) -> &'static str {
    let Some(tile) = tile else {
        return "nothing";
    };
    match tile {
        Tile::Door { .. } => "a door",
        Tile::Tree { .. } => "a tree",
        t if t.is_stwall() => "a wall",
        t if t.is_obstructed() => "a rock",
        Tile::Throne { .. } => "a throne",
        Tile::Fountain { .. } => "a fountain",
        Tile::Grave { .. } => "a headstone",
        Tile::Sink { .. } => "a sink",
        Tile::Altar { .. } => "an altar",
        Tile::Drawbridge { .. } => "a drawbridge",
        Tile::Stairs { .. } | Tile::BranchStairs { .. } => "the stairs",
        Tile::Ladder { .. } => "a ladder",
        Tile::IronBars => "an iron bar",
        _ => "something weird",
    }
}

impl SimulationWorld {
    /// The `#kick` command toward `target`, next to the hero; whether it took
    /// her turn.
    // not modelled: a form's kick attacks, `damageum` (M7); the kick of a
    // steed (M7); a tree and an altar (M7)
    // C: dokick.c dokick
    pub(crate) fn dokick(&mut self, target: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.hero.mount.is_some() {
            say(events, Messages::not_yet(self.locale));
            return false;
        }
        if let Some(why) = self.cannot_kick() {
            self.say_cannot_kick(why, events);
            return false;
        }
        let Some(dir) = self.getdir_toward(target).filter(|d| *d != (0, 0)) else {
            return false;
        };
        let u = self.hero_coord();
        let at = isok(u.x as i32 + dir.0, u.y as i32 + dir.1);
        // C dokick.c: gk.kickedloc, so that pets avoid the place
        (self.kickedloc, self.moveloop.kicked_now) = (at, true);
        let swung = at.map(|at| GameEvent::KickSwung { at });
        if self.plight.uswallow {
            events.extend(swung);
            self.kick_inside(events);
            return true;
        } else if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit {
            // must be Passes_walls
            events.extend(swung);
            self.kick_says(KickLine::SideOfPit, events);
            return true;
        }
        if self.levitation() && !self.braced_against(dir) {
            self.say_cannot_kick(CannotKick::NothingToBrace, events);
            return false;
        }
        let tile = at.map(|c| self.level.get_tile(c).clone());
        let mtmp = at.and_then(|c| Some((self.m_at(c)?, c)));
        let unported = match mtmp {
            Some(_) => self.kicks_as_a_form(),
            None => {
                matches!(tile, Some(Tile::Altar { .. } | Tile::Tree { .. }))
                    && at.is_some_and(|c| self.arena.items_at_floor(c).is_empty())
            }
        };
        if unported {
            say(events, Messages::not_yet(self.locale));
            return false;
        }
        if let Some((mon, c)) = mtmp {
            if self.maybe_kick_monster(mon, c, events) {
                self.kick_lands_on(mon, c, dir, events);
            }
            return true; // a refusal gives the time back
        }
        events.extend(swung);
        self.wake_nearby(false, events);
        events.extend(self.u_wipe_engr(2));
        self.kick_at(Aim { at, dir }, events);
        true
    }

    /// `dokick` once the kick is on its way: what is on the square, in C's
    /// order.
    // C: dokick.c dokick
    fn kick_at(&mut self, aim: Aim, events: &mut Vec<GameEvent>) {
        let Some(at) = aim.at else {
            return self.kick_ouch(aim, None, events);
        };
        self.unmap_invisible(at);
        let tile = self.level.get_tile(at).clone();
        let pool = self.is_pool(at);
        if (pool || tile == Tile::LavaWall) != self.plight.uinwater {
            // objects normally can't be removed from water by kicking
            return say(events, Messages::kick_splashes(!pool, self.locale));
        }
        let floats = self.levitation() && !self.is_airlevel() && !self.is_waterlevel();
        let pile = !self.arena.items_at_floor(at).is_empty();
        if pile && (!floats || self.sobj_at(K::BOULDER, at)) {
            return match self.kick_object(at, aim.dir, events) {
                Ok(()) if self.is_airlevel() => {
                    // assume it's light
                    self.hurtle(-aim.dir.0, -aim.dir.1, 1, true, events);
                }
                Ok(()) => {}
                Err(name) => self.kick_ouch(aim, Some(&name), events),
            };
        }
        match tile {
            Tile::Door { state, trapped } => self.kick_door(aim, at, (state, trapped), events),
            tile => self.kick_nondoor(aim, at, &tile, events),
        }
    }

    fn kick_says(&self, line: KickLine, events: &mut Vec<GameEvent>) {
        say(events, Messages::kick_line(line, self.locale));
    }

    fn say_cannot_kick(&self, why: CannotKick, events: &mut Vec<GameEvent>) {
        let leg = self.body_part(self.player_id, Part::Leg);
        say(events, &Messages::cannot_kick(why, leg, self.locale));
    }

    /// C `Passes_walls`.
    fn hero_passes_walls(&self) -> bool {
        self.h_or_e(Prop::PassesWalls) || self.youmonst_data().is_some_and(passes_walls)
    }

    /// `dokick`: why the hero cannot kick at all.
    // C: dokick.c dokick
    fn cannot_kick(&mut self) -> Option<CannotKick> {
        let form = |test: fn(&nethacked_data::ruleset::MonsterDef) -> bool| {
            self.youmonst_data().is_some_and(test)
        };
        if form(|d| nolimbs(d) || slithy(d)) {
            return Some(CannotKick::NoLegs);
        } else if form(verysmall) {
            return Some(CannotKick::TooSmall);
        }
        if self.wounded_legs() {
            let legs = self.uprop(Prop::WoundedLegs).extrinsic;
            let left = legs & WornMask::W_RINGL.bits() != 0;
            let right = legs & WornMask::W_RINGR.bits() != 0;
            return Some(CannotKick::Wounded(match (left, right) {
                (true, true) => WoundedLeg::Both,
                (true, false) => WoundedLeg::Left,
                _ => WoundedLeg::Right,
            }));
        } else if self.calc_capacity(0) > EncumbranceTier::Burdened {
            return Some(CannotKick::Loaded);
        } else if form(|d| d.glyph == ':') {
            return Some(CannotKick::Lizard); // S_LIZARD
        } else if self.plight.uinwater && self.rn2(2) == 0 {
            return Some(CannotKick::Swimming);
        }
        let ghostly = self.hero_passes_walls();
        if self.plight.utrap != 0 {
            return match self.plight.utraptype {
                UTrapType::Pit if ghostly => None,
                UTrapType::Pit => Some(CannotKick::InPit),
                // C has no line for lava, the floor and a buried ball
                _ => Some(CannotKick::Held),
            };
        }
        let boulder = self.sobj_at(K::BOULDER, self.hero_coord()) && !ghostly;
        boulder.then_some(CannotKick::UnderBoulder)
    }

    /// `dokick` inside an engulfer.
    // C: dokick.c dokick
    fn kick_inside(&mut self, events: &mut Vec<GameEvent>) {
        let roll = self.rn2(3);
        let engulfer = self.plight.ustuck;
        let digester = engulfer.filter(|m| self.mdat(*m).is_some_and(digests));
        match (roll, digester) {
            (0, _) => self.say_cannot_kick(CannotKick::Held, events),
            (1, Some(mon)) => {
                let who = nethacked_i18n::monnam::monnam_cap(&self.monster_view(mon), self.locale);
                say(events, &Messages::burps_loudly(&who, self.locale));
            }
            _ => self.kick_says(KickLine::Feeble, events),
        }
    }

    /// `dokick`: a floating hero has something behind her to brace herself
    /// against.
    // C: dokick.c dokick
    fn braced_against(&self, dir: (i32, i32)) -> bool {
        let u = self.hero_coord();
        let Some(back) = isok(u.x as i32 - dir.0, u.y as i32 - dir.1) else {
            return true;
        };
        let tile = self.level.get_tile(back);
        let pile = !self.arena.items_at_floor(back).is_empty();
        tile.is_obstructed() || matches!(tile, Tile::Door { .. }) || (self.is_airlevel() && pile)
    }

    /// C `martial()`: martial arts users, a sasquatch and kicking boots.
    fn martial(&self) -> bool {
        self.martial_bonus()
            || self
                .youmonst_data()
                .is_some_and(|d| d.id == Some(M::SASQUATCH))
            || self.wears_kicking_boots()
    }

    fn wears_kicking_boots(&self) -> bool {
        let boots = self.worn_in(ArmorSlot::Boots);
        self.otyp(boots) == Some(K::KICKING_BOOTS)
    }

    /// `dokick`'s `avrg_attrib`: kicking boots always succeed.
    // C: dokick.c dokick
    fn kick_attrib(&self) -> i32 {
        if self.wears_kicking_boots() {
            return 99;
        }
        (self.acurrstr() + self.acurr(Attr::Dex) + self.acurr(Attr::Con)) / 3
    }

    /// C `kick_dumb(x, y)`: she kicks at nothing.
    // C: dokick.c kick_dumb
    fn kick_dumb(&mut self, aim: Aim, events: &mut Vec<GameEvent>) {
        self.exercise(Attr::Dex, false, events);
        if self.martial() || self.acurr(Attr::Dex) >= 16 || self.rn2(3) != 0 {
            self.kick_says(KickLine::EmptySpace, events);
            if let Some(at) = aim.at {
                self.feel_newsym(at, events);
            }
        } else {
            self.kick_says(KickLine::DumbMove, events);
            self.exercise(Attr::Str, false, events);
            let timex = 5 + self.rnd(5);
            self.set_wounded_legs(WornMask::W_RINGR, timex, events);
        }
        if (self.is_airlevel() || self.levitation()) && self.rn2(2) != 0 {
            self.hurtle(-aim.dir.0, -aim.dir.1, 1, true, events);
        }
    }

    /// C `kick_ouch(x, y, kickobjnam)`: she kicks something hard; `obj` is
    /// the `killer_xname` of an object.
    // C: dokick.c kick_ouch
    fn kick_ouch(&mut self, aim: Aim, obj: Option<&str>, events: &mut Vec<GameEvent>) {
        self.kick_says(KickLine::Ouch, events);
        self.exercise(Attr::Dex, false, events);
        self.exercise(Attr::Str, false, events);
        let mut what = kicked_terrain(aim.at.map(|c| self.level.get_tile(c)));
        if let Some(mut at) = aim.at {
            self.feel_newsym(at, events); // we know we hit it
            if self.is_drawbridge_wall(at).is_some() {
                self.kick_says(KickLine::DrawbridgeUnaffected, events);
                at = self.find_drawbridge(at).unwrap_or(at);
                what = kicked_terrain(Some(self.level.get_tile(at)));
            }
            self.wake_nearto(at, 5 * 5, events);
        }
        if self.rn2(3) == 0 {
            let timex = 5 + self.rnd(5);
            self.set_wounded_legs(WornMask::W_RINGR, timex, events);
        }
        let sides = if self.acurr(Attr::Con) > 15 { 3 } else { 5 };
        let dmg = maybe_half_phys(self.rnd(sides) as i32, self.half_physical_damage());
        let killer = Killer::by(format!("kicking {}", obj.unwrap_or(what)));
        if self.losehp(dmg, killer, events) {
            return;
        }
        if self.is_airlevel() || self.levitation() {
            let range = self.rn1(2, 4); // assume it's heavy
            self.hurtle(-aim.dir.0, -aim.dir.1, range, true, events);
        }
    }

    /// C `kick_door(x, y, avrg_attrib)`.
    // C: dokick.c kick_door
    fn kick_door(
        &mut self,
        aim: Aim,
        at: Coord,
        (state, trapped): (DoorState, bool),
        events: &mut Vec<GameEvent>,
    ) {
        if !matches!(state, DoorState::Closed | DoorState::Locked) {
            return self.kick_dumb(aim, events);
        }
        // not enough leverage to kick open doors while levitating
        if self.levitation() {
            return self.kick_ouch(aim, None, events);
        }
        self.exercise(Attr::Dex, true, events);
        let giant = self.hero.polymorph.is_some() && self.youmonst_data().is_some_and(is_giant);
        let martial = if self.martial() {
            self.acurr(Attr::Dex)
        } else {
            0
        };
        if giant || (self.rnl(35) as i32) < self.kick_attrib() + martial {
            return self.door_gives_way(at, trapped, events);
        }
        self.feel_newsym(at, events); // we know we hit it
        self.exercise(Attr::Str, true, events);
        let thwack = self.deaf() || self.rn2(3) == 0;
        let sound = if thwack {
            KickLine::Thwack
        } else {
            KickLine::Whammm
        };
        self.kick_says(sound, events);
        if self.in_town(at) {
            self.watchman_door_damage(at, events);
        }
    }

    /// `kick_door`: the door breaks.
    // C: dokick.c kick_door
    fn door_gives_way(&mut self, at: Coord, trapped: bool, events: &mut Vec<GameEvent>) {
        let shopdoor = !self.in_rooms(at, SHOPBASE).is_empty();
        if trapped {
            self.kick_says(KickLine::DoorKicked, events);
            self.exercise(Attr::Str, false, events);
            self.kicked_door_is(at, DoorState::NoDoor, events);
            self.b_trapped("door", true, events);
        } else if self.acurr(Attr::Str) > 18 && self.rn2(5) == 0 && !shopdoor {
            self.kick_says(KickLine::DoorShatters, events);
            self.exercise(Attr::Str, true, events);
            self.kicked_door_is(at, DoorState::NoDoor, events);
        } else {
            self.kick_says(KickLine::DoorCrashesOpen, events);
            self.exercise(Attr::Str, true, events);
            self.kicked_door_is(at, DoorState::Broken, events);
        }
        self.feel_newsym(at, events); // we know we broke it
        self.recalc_block_point(at);
        if self.ending.game.is_some() {
            return;
        }
        if shopdoor {
            self.add_damage(at, SHOP_DOOR_COST);
            self.pay_for_damage("break", false, events);
        }
        if self.in_town(at) {
            self.watchman_thief_arrest(events);
        }
    }

    fn kicked_door_is(&mut self, at: Coord, state: DoorState, events: &mut Vec<GameEvent>) {
        let trapped = false;
        self.level.set_tile(at, Tile::Door { state, trapped });
        events.push(GameEvent::DoorToggled {
            coord: at,
            new_state: state,
        });
    }

    /// Whether `mtmp` is a peaceful watchman in the hero's line of sight.
    // C: dokick.c watchman_thief_arrest, watchman_door_damage
    fn watchman_near(&self, mtmp: ActorId) -> bool {
        let m = &self.arena.actors[mtmp];
        self.mdat(mtmp).is_some_and(is_watch) && self.couldsee(m.coord) && m.is_peaceful
    }

    /// C `get_iter_mons(watchman_thief_arrest)`.
    // C: dokick.c watchman_thief_arrest
    fn watchman_thief_arrest(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(mtmp) = self.get_iter_mons(Self::watchman_near) {
            let shout = Messages::kick_line(KickLine::ArrestThief, self.locale);
            self.mon_yells(mtmp, shout, events);
            self.angry_guards(false, events);
        }
    }

    /// C `get_iter_mons_xy(watchman_door_damage, x, y)`. C keeps `D_WARNED`
    /// in the bit of the door's trap (rm.h:270).
    // C: dokick.c watchman_door_damage
    fn watchman_door_damage(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Some(mtmp) = self.get_iter_mons(Self::watchman_near) else {
            return;
        };
        let Tile::Door { trapped, .. } = self.level.get_tile_mut(at) else {
            return;
        };
        let warned = std::mem::replace(trapped, true);
        let line = match warned {
            true => KickLine::ArrestVandal,
            false => KickLine::StopDamagingDoor,
        };
        self.mon_yells(mtmp, Messages::kick_line(line, self.locale), events);
        if warned {
            self.angry_guards(false, events);
        }
    }
}

/// The way `dir` as a direction of a throw.
fn direction((dx, dy): (i32, i32)) -> Direction {
    match (dx, dy) {
        (0, -1) => Direction::North,
        (0, 1) => Direction::South,
        (1, 0) => Direction::East,
        (-1, 0) => Direction::West,
        (1, -1) => Direction::NorthEast,
        (-1, -1) => Direction::NorthWest,
        (1, 1) => Direction::SouthEast,
        (-1, 1) => Direction::SouthWest,
        _ => Direction::None,
    }
}
