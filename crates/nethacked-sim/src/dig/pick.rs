//! Applying a pick or an axe (dig.c `use_pick_axe`, `use_pick_axe2`), card D1.

use crate::question::{Asker, PendingQuestion};
use nethacked_arena::ItemId;
use nethacked_i18n::{Messages, Swing};
use nethacked_types::{Coord, Locale, Tile, TrapType};

use super::typ::*;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::monmove::isok;
use crate::mtrap::mintrapflags::FORCEBUNGLE;
use crate::mtravel::is_pit;
use crate::occupation::Occupation;
use crate::question::Aim;
use crate::shk::SHOP_PIT_COST;
use crate::sight::UTrapType;
use crate::trap::pits::{dir_180, xytodir, DIRS};
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// The movement keys of `DIRS` (C `Cmd.dirchars`).
pub(crate) const DIR_KEYS: [char; 8] = ['h', 'y', 'k', 'u', 'l', 'n', 'j', 'b'];

impl SimulationWorld {
    /// C `use_pick_axe(obj)`: the hero applies a pick or an axe. She wields
    /// it first, or is asked where to dig. Whether it took time.
    // C: dig.c use_pick_axe
    pub(crate) fn use_pick_axe(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.uwep() != Some(obj) {
            if !self.wield_tool(obj, Some("swing"), events) {
                return false;
            }
            // we're now wielding it. next turn, apply to dig.
            // cmdq_add_ec(CQ_CANNED, doapply) and the tool's letter
            // C: apply.c doapply
            self.moveloop.canned_rub = Some(obj);
            return true;
        }
        let chop = !self.is_pick(obj);
        if self.plight.utrap > 0 && self.plight.utraptype == UTrapType::Web {
            say(events, Messages::dig_in_a_web(chop, self.locale));
            return false;
        }
        let dirs = self.dig_directions(obj);
        if !self.plight.uswallow {
            self.plight.set_udir(0, 0, 0); // C movecmd of each way, up the last
        }
        let prompt = Messages::dig_direction(chop, &dirs, self.locale);
        self.ask_direction(prompt, obj, Aim::Dig);
        false
    }

    /// `use_pick_axe`: the keys of the directions it offers, as likely
    /// choices.
    // C: dig.c use_pick_axe
    fn dig_directions(&self, obj: ItemId) -> String {
        let here = self.hero_coord();
        let swallowed = self.plight.uswallow;
        let nodiag = self
            .youmonst_data()
            .is_some_and(crate::monmove::flags::nodiag);
        let useful = |(dx, dy): (i32, i32)| {
            swallowed
                || (!(nodiag && dx != 0 && dy != 0)
                    && isok(here.x as i32 + dx, here.y as i32 + dy)
                        .is_some_and(|c| self.dig_typ(obj, c) != DIGTYP_UNDIGGABLE))
        };
        let ways = DIRS.into_iter().zip(DIR_KEYS);
        let mut dirs: String = ways.filter(|(d, _)| useful(*d)).map(|(_, k)| k).collect();
        // up is a silly candidate, for a hero who floats high above the floor
        let downok = self.can_reach_floor(false);
        if downok || swallowed {
            dirs.push('>');
        }
        if !downok || swallowed {
            dirs.push('<');
        }
        dirs
    }

    /// C `use_pick_axe2(obj)`: `(dx, dy, dz)` are C's `u.dx`, `u.dy` and
    /// `u.dz`, which the engine has no field for; `dodown` digs with
    /// `(0, 0, 1)`. Always takes time.
    // C: dig.c use_pick_axe2
    pub(crate) fn use_pick_axe2(
        &mut self,
        obj: ItemId,
        (dx, dy, dz): (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (loc, here) = (self.locale, self.hero_coord());
        let chopping = !self.is_pick(obj);
        let held_by = self.plight.ustuck.filter(|_| self.plight.uswallow);
        if let Some(stuck) = held_by {
            let at = self.arena.actors[stuck].coord;
            if self.do_attack((stuck, at), false, events) {
                return true;
            }
        }
        if self.plight.uinwater {
            let line = Messages::swing_in_vain(Swing::Turbulence { chopping }, loc);
            say(events, line);
        } else if dz < 0 {
            if self.levitation() {
                say(events, Messages::swing_in_vain(Swing::NoLeverage, loc));
            } else {
                say(events, &Messages::cant_reach(self.ceiling(here), loc));
            }
        } else if (dx, dy, dz) == (0, 0, 0) {
            self.hits_herself_with(obj, events);
        } else if dz == 0 {
            self.dig_sideways(obj, (dx, dy), events);
        } else {
            self.dig_downward(obj, events);
        }
        true
    }

    /// `use_pick_axe2` with the direction `.`.
    // C: dig.c use_pick_axe2
    fn hits_herself_with(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let mut dam = self.rnd(2) as i32 + self.hero_strength_damage_bonus();
        dam += i32::from(self.arena.items[obj].enchantment);
        let tool = self.yname_observe(obj);
        say(events, &Messages::hit_yourself_with(&tool, self.locale));
        let name = self
            .otyp(obj)
            .and_then(|k| self.ruleset.item_by_id(k))
            .map_or(String::new(), |d| d.name.clone());
        let killer = Killer::by(format!("{} own {name}", self.uhis()));
        let dam = maybe_half_phys(dam.max(1), self.half_physical_damage());
        self.losehp(dam, killer, events);
    }

    /// `use_pick_axe2` in the plane of the map.
    // not modelled: autodig, off, and the messages it leaves out (M8)
    // C: dig.c use_pick_axe2
    fn dig_sideways(
        &mut self,
        obj: ItemId,
        (mut dx, mut dy): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let (loc, here) = (self.locale, self.hero_coord());
        if self.hero_moves_at_random() {
            let (x, y) = self.confdir().delta();
            (dx, dy) = (x as i32, y as i32);
        }
        let Some(at) = isok(here.x as i32 + dx, here.y as i32 + dy) else {
            say(events, Messages::swing_in_vain(Swing::Clash, loc));
            return;
        };
        if let Some(mon) = self.m_at(at) {
            if self.do_attack((mon, at), false, events) {
                if let Some(PendingQuestion::Attack(q)) = &mut self.pending {
                    q.asker = Asker::Dig {
                        tool: obj,
                        way: (dx, dy),
                    };
                }
                return;
            }
        }
        self.dig_that_way(obj, at, (dx, dy), events);
    }

    /// The target she was asked about dodged: C goes on to dig.
    // C: part of dig.c use_pick_axe2
    pub(crate) fn dig_where_dodged(
        &mut self,
        obj: ItemId,
        (dx, dy): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let here = self.hero_coord();
        if let Some(at) = isok(here.x as i32 + dx, here.y as i32 + dy) {
            self.dig_that_way(obj, at, (dx, dy), events);
        }
    }

    // C: part of dig.c use_pick_axe2
    fn dig_that_way(
        &mut self,
        obj: ItemId,
        at: Coord,
        (dx, dy): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let Some(target) = dig_target(self.dig_typ(obj, at)) else {
            self.swing_at_nothing(obj, at, (dx, dy), events);
            return;
        };
        let level = self.dig_level();
        let digging = &mut self.carry.digging;
        digging.quiet = false;
        let word = if digging.pos != Some(at) || digging.level != level || digging.down {
            (digging.down, digging.chew, digging.warned) = (false, false, false);
            (digging.pos, digging.level) = (Some(at), level);
            digging.effort = 0;
            "start"
        } else if std::mem::take(&mut digging.chew) {
            "begin"
        } else {
            "continue"
        };
        say(events, &Messages::start_digging(word, target, loc));
        self.set_digging(obj);
    }

    /// C `set_occupation(dig, verbing, 0)`, with `did_dig_msg` cleared: the
    /// engine names the occupation, C passes the function.
    // C: dig.c dig
    fn set_digging(&mut self, obj: ItemId) {
        self.moveloop.occupation = Some(Occupation::Digging {
            chopping: !self.is_pick(obj),
            did_dig_msg: false,
        });
    }

    /// `use_pick_axe2` toward a square that has nothing for the tool.
    // C: dig.c use_pick_axe2
    fn swing_at_nothing(
        &mut self,
        obj: ItemId,
        at: Coord,
        way: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let tile = self.level.get_tile(at).clone();
        let line = |swing| Messages::swing_in_vain(swing, loc);
        // ACCESSIBLE or POOL
        if self.trap_is(at, TrapType::Web) {
            self.tool_in_web(obj, at, events);
        } else if tile == Tile::IronBars {
            say(events, line(Swing::IronBars));
            self.wake_nearby(false, events);
        } else if tile.is_waterwall() || tile == Tile::LavaWall {
            say(events, line(Swing::Splash));
            if tile == Tile::LavaWall {
                self.fire_damage(obj, false, at, events);
            }
        } else if matches!(tile, Tile::Tree { .. }) {
            say(events, line(Swing::NeedAxe));
        } else if tile.is_obstructed() {
            say(events, line(Swing::NeedPick));
        } else if self.sobj_at(nethacked_data::ItemKindId::BOULDER, at)
            || self.sobj_at(nethacked_data::ItemKindId::STATUE, at)
        {
            self.whack_hard_object(obj, at, events);
        } else {
            self.swing_through_air(obj, at, way, events);
        }
    }

    /// `use_pick_axe2`: the tool sticks in a web, and the hero with it.
    // C: dig.c use_pick_axe2
    fn tool_in_web(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.level.traps[&at].tseen {
            self.seetrap(at);
            say(events, Messages::swing_in_vain(Swing::Web, loc));
        }
        let verb = (loc == Locale::En).then_some("become");
        let tool = self.yobjnam2_observe(obj, verb);
        say(events, &Messages::entangled_in_the_web(&tool, loc));
        // you ought to be able to let go; tough luck
        let turns = self.d(2, 2);
        self.nomul_helpless(turns, NoMoveMsg::PullFree, MultiReason::StuckInAWeb);
    }

    /// `use_pick_axe2`: an axe on a boulder or a statue, or a pick that does
    /// not reach it. The topmost boulder is what the map shows.
    // C: dig.c use_pick_axe2
    fn whack_hard_object(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let boulder = self.sobj_at(nethacked_data::ItemKindId::BOULDER, at);
        if self.is_pick(obj) {
            let what = if boulder { "boulder" } else { "statue" };
            say(events, &Messages::cant_reach(what, loc));
            return;
        }
        let vibrate = self.rn2(3) == 0;
        let sparks = Swing::Sparks { boulder, vibrate };
        say(events, Messages::swing_in_vain(sparks, loc));
        if vibrate {
            let dam = maybe_half_phys(2, self.half_physical_damage());
            self.losehp(dam, Killer::by("axing a hard object"), events);
        }
        self.wake_nearby(false, events);
    }

    /// `use_pick_axe2`: from a pit toward another one, or into thin air.
    // C: dig.c use_pick_axe2
    fn swing_through_air(
        &mut self,
        obj: ItemId,
        at: Coord,
        (dx, dy): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let (loc, here) = (self.locale, self.hero_coord());
        let in_pit = self.held_in_pit() && self.trap_at(here).is_some();
        if in_pit && self.trap_at(at).is_some_and(is_pit) && !self.conjoined_pits(at, here, false) {
            if let Some(idx) = xytodir(dx, dy) {
                self.join_pit(here, idx);
                self.join_pit(at, dir_180(idx));
                say(events, Messages::swing_in_vain(Swing::ClearDebris, loc));
            }
            return;
        }
        let tool = self.yobjnam_observe(obj, None);
        say(events, &Messages::swing_tool(&tool, in_pit, loc));
    }

    /// `use_pick_axe2` toward the floor.
    // C: dig.c use_pick_axe2
    fn dig_downward(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let (loc, here) = (self.locale, self.hero_coord());
        let chopping = !self.is_pick(obj);
        let trap = self.trap_at(here);
        let tile = self.level.get_tile(here);
        let (pool, lava) = (tile.is_pool(), tile.is_lava());
        if self.is_airlevel() || self.is_waterlevel() {
            // it must be air -- water checked by the caller
            let tool = self.yobjnam_observe(obj, None);
            say(events, &Messages::swing_tool(&tool, false, loc));
        } else if !self.can_reach_floor(false) {
            say(events, &Messages::cant_reach(self.surface(here), loc));
        } else if pool || lava {
            // Monsters which swim also happen not to be able to dig
            let swing = Swing::CannotStayUnder { lava: !pool };
            say(events, Messages::swing_in_vain(swing, loc));
        } else if trap.is_some() && (self.uteetering_at_seen_pit(here) || self.uescaped_shaft(here))
        {
            self.dotrap(here, FORCEBUNGLE, events);
            // might escape trap and still be teetering at brink
            if self.plight.utrap == 0 {
                // C reads the hero's square after the trap
                let here = self.hero_coord();
                let what = if self.can_reach_floor(false) {
                    "bottom of the pit"
                } else {
                    self.surface(here)
                };
                say(events, &Messages::cant_reach(what, loc));
            }
        } else if chopping && !matches!(trap, Some(TrapType::Landmine | TrapType::BearTrap)) {
            // can only dig down with an axe when doing so will trigger or
            // disarm a trap here
            let tool = self.yobjnam2_observe(obj, None);
            let line = Messages::merely_scratches(&tool, self.surface(here), loc);
            say(events, &line);
            events.extend(self.u_wipe_engr(3));
        } else {
            self.dig_down_starts(obj, events);
        }
    }

    /// `use_pick_axe2`: the hero starts to dig down, or goes on.
    // C: dig.c use_pick_axe2
    fn dig_down_starts(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let (loc, here, level) = (self.locale, self.hero_coord(), self.dig_level());
        let chopping = !self.is_pick(obj);
        let digging = &mut self.carry.digging;
        let again = digging.pos == Some(here) && digging.level == level && digging.down;
        if !again {
            (digging.chew, digging.down, digging.warned) = (false, true, false);
            (digging.pos, digging.level) = (Some(here), level);
            digging.effort = 0;
        }
        say(events, Messages::dig_downward(chopping, again, loc));
        if !again && self.hero_rooms.ushops[0] != 0 {
            self.shopdig(false, events);
            self.add_damage(here, SHOP_PIT_COST);
        }
        self.set_digging(obj);
    }
}
