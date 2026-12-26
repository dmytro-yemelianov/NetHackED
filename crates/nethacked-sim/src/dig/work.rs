//! The occupation of a hero who digs (dig.c `dig`), card D1.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, RaceId, WornMask};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::monnam::mon_nam;
use nethacked_i18n::{DigDone, Fumble, Messages};
use nethacked_types::{Coord, DoorState, Tile, TrapType};

use super::check::{DigBy, DigCheck};
use super::typ::*;
use crate::carry_over::DigInfo;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags;
use crate::mtravel::is_pit;
use crate::occupation::Occupation;
use crate::shk::SHOP_DOOR_COST;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What a finished dig did: its line, and the damage to a shop.
type Opened = (Option<String>, Option<&'static str>);

/// `lev->doormask = D_NODOOR` of a new doorway.
pub(super) const DOORWAY: Tile = Tile::Door {
    state: DoorState::NoDoor,
    trapped: false,
};

impl SimulationWorld {
    /// C `on_level(&digging.level, &u.uz)`'s right side, as the engine keeps
    /// it.
    pub(crate) fn dig_level(&self) -> (i16, i16) {
        (self.current_branch as i16, self.depth as i16)
    }

    /// C `dig()`: a turn of the hero's dig; whether it goes on.
    // C: dig.c dig
    pub(crate) fn dig(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let at = self.carry.digging.pos;
        let (Some(at), Some(uwep)) = (at, self.uwep()) else {
            return false; // a nymph stole the pick-axe
        };
        let ispick = self.is_pick(uwep);
        let here = self.hero_coord();
        let down = self.carry.digging.down;
        let in_reach = if down {
            at == here
        } else {
            at.is_adjacent(here)
        };
        // or perhaps you teleported away
        if self.plight.uswallow
            || !(ispick || self.is_axe(uwep))
            || self.carry.digging.level != self.dig_level()
            || !in_reach
        {
            return false;
        }
        let mut dcresult = DigCheck::Passed;
        if down {
            dcresult = self.dig_check(DigBy::You, here);
            if dcresult.failed() {
                self.digcheck_fail_message(dcresult, DigBy::You, here, events);
                return false;
            }
        } else if self.dig_refused(at, uwep, events) {
            return false;
        }
        if self.fumbling() && self.rn2(3) == 0 {
            self.dig_fumbles(uwep, events);
            return false;
        }
        self.dig_effort(uwep);
        if down {
            return self.dig_down_on(at, (uwep, dcresult), events);
        }
        if self.carry.digging.effort > 100 {
            self.dig_through(at, uwep, events);
            return false;
        }
        self.dig_goes_on(at, uwep, events)
    }

    /// `dig`: a tree or a wall that nobody digs.
    // C: dig.c dig
    fn dig_refused(&self, at: Coord, uwep: ItemId, ev: &mut Vec<GameEvent>) -> bool {
        if !self.level.get_tile(at).is_obstructed() || self.may_dig(at) {
            return false;
        }
        match self.dig_typ(uwep, at) {
            DIGTYP_TREE => say(ev, Messages::petrified_tree(self.locale)),
            DIGTYP_ROCK => {
                let what = if self.is_db_wall(at) {
                    "drawbridge"
                } else {
                    "wall"
                };
                let chop = !self.is_pick(uwep);
                say(ev, &Messages::wall_too_hard(what, false, chop, self.locale));
            }
            _ => return false,
        }
        true
    }

    /// `dig` of a Fumbling hero.
    // C: dig.c dig
    fn dig_fumbles(&mut self, uwep: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        match self.rn2(3) {
            0 if !self.welded_learn(Some(uwep)) => {
                let tool = self.yname_observe(uwep);
                say(events, &Messages::dig_fumble(Fumble::Drop(&tool), loc));
                self.dropx(uwep, events);
            }
            0 => {
                let verb = (loc == nethacked_types::Locale::En).then_some("bounce");
                let tool = self.yobjnam2_observe(uwep, verb);
                let plural = self.is_plural(uwep);
                let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
                let steed = steed.map(|s| mon_nam(&self.monster_view(s), loc));
                let how = Fumble::Bounce {
                    tool: &tool,
                    plural,
                    steed: steed.as_deref(),
                };
                say(events, &Messages::dig_fumble(how, loc));
                let timex = 5 + self.rnd(5);
                self.set_wounded_legs(WornMask::W_RINGR, timex, events);
            }
            1 => {
                self.observe_for_name(uwep);
                let tool = self.the_xname(uwep);
                say(events, &Messages::dig_fumble(Fumble::BroadSide(&tool), loc));
                self.wake_nearby(false, events);
            }
            _ => say(events, &Messages::dig_fumble(Fumble::Miss, loc)),
        }
    }

    /// `dig`: what a turn adds to `digging.effort`.
    // C: dig.c dig
    fn dig_effort(&mut self, uwep: ItemId) {
        let mut add = 10 + self.rn2(5) as i32;
        add += self.hero_attribute_hit_bonus(self.hero_level());
        add += i32::from(self.arena.items[uwep].enchantment);
        add -= i32::from(self.greatest_erosion(uwep));
        add += self.progress.udaminc;
        let dwarf = self.hero_race == RaceId::Dwarf;
        let effort = &mut self.carry.digging.effort;
        *effort += add;
        if dwarf {
            *effort *= 2;
        }
    }

    /// `dig` downward; whether it goes on.
    // C: dig.c dig
    fn dig_down_on(
        &mut self,
        at: Coord,
        (uwep, dcresult): (ItemId, DigCheck),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let trap = self.trap_at(at);
        let effort = self.carry.digging.effort;
        if effort > 250 || trap == Some(TrapType::Hole) {
            self.dighole(false, false, None, events);
            self.carry.digging = DigInfo::default();
            return false; // done with digging
        }
        if effort <= 50 || trap.is_some_and(|t| t == TrapType::TrapDoor || is_pit(t)) {
            return true;
        }
        let held = self.plight.utrap > 0;
        match trap {
            Some(TrapType::BearTrap) if held => {
                self.dig_in_bear_trap(at, uwep, events);
                // we haven't made any progress toward a pit yet
                self.carry.digging.effort = 0;
                return false;
            }
            Some(TrapType::Landmine | TrapType::BearTrap) => {
                // digging onto a set object trap triggers it; hero should
                // have used #untrap first
                self.dotrap(at, mintrapflags::FORCETRAP, events);
                // restart completely from scratch if we resume digging
                self.carry.digging = DigInfo::default();
                return false;
            }
            Some(kind) if dcresult == DigCheck::PassedDestroyTrap => {
                if self.is_pick(uwep) {
                    let seen = self.level.traps[&at].tseen;
                    let tool = self.yobjnam_observe(uwep, None);
                    let name = crate::memory::trapname(kind);
                    let line = Messages::destroy_the_trap(name, seen, &tool, self.locale);
                    say(events, &line);
                }
                self.deltrap(at, events);
                self.carry.digging.effort = 0;
                return false;
            }
            _ => {}
        }
        // C's altar_wrath and angry_priest no dig reaches: `dig_check` refuses her an altar
        // make pit at <u.ux,u.uy>
        if self.dighole(true, false, None, events) {
            self.carry.digging.level = (0, -1);
        }
        false
    }

    /// `dig` in the bear trap that holds the hero.
    // C: dig.c dig
    fn dig_in_bear_trap(&mut self, at: Coord, uwep: ItemId, events: &mut Vec<GameEvent>) {
        let limit = if self.fumbling() { 1 } else { 4 };
        if self.rnl(7) > limit {
            let you = self.hero_target();
            let weapon = self.weapon_obj(uwep);
            let mut dmg = weapon.map_or(0, |w| self.dmgval(&w, &you));
            dmg += self.hero_strength_damage_bonus();
            if dmg < 1 {
                dmg = 1;
            } else if self.worn_in(ArmorSlot::Boots).is_some() {
                dmg = (dmg + 1) / 2;
            }
            let foot = self.body_part(self.player_id, Part::Foot);
            say(events, &Messages::hit_your_foot(foot, self.locale));
            let his = self.uhis();
            let killer = Killer::by(format!("chopping off {his} own {foot}"));
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, killer, events);
        } else {
            let tool = self.yobjnam_observe(uwep, None);
            say(events, &Messages::destroy_the_bear_trap(&tool, self.locale));
            self.deltrap(at, events);
            self.reset_utrap(true, events); // release from trap, maybe Lev or Fly
        }
    }

    /// C `uhis()`.
    // C: hack.h uhis
    pub(crate) fn uhis(&self) -> &'static str {
        if self.flags_female() {
            "her"
        } else {
            "his"
        }
    }

    /// `dig` before the effort is enough; whether it goes on.
    // C: dig.c dig
    fn dig_goes_on(&mut self, at: Coord, uwep: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let typ = self.dig_typ(uwep, at);
        let tile = self.level.get_tile(at);
        let (wall, door) = (tile.is_wall(), matches!(tile, Tile::Door { .. }));
        if wall || typ == DIGTYP_DOOR {
            if !self.in_rooms(at, SHOPBASE).is_empty() {
                let what = if door { "door" } else { "wall" };
                let chop = !self.is_pick(uwep);
                say(
                    events,
                    &Messages::wall_too_hard(what, true, chop, self.locale),
                );
                return false;
            }
        } else if typ == DIGTYP_UNDIGGABLE {
            return false; // statue or boulder got taken
        }
        // C gd.did_dig_msg
        if let Some(Occupation::Digging { did_dig_msg, .. }) = &mut self.moveloop.occupation {
            if !*did_dig_msg {
                *did_dig_msg = true;
                if let Some(target) = dig_target(typ) {
                    say(events, Messages::hit_with_all_might(target, self.locale));
                }
                self.wake_nearby(false, events);
            }
        }
        true
    }

    /// `dig` with effort enough: what she digs into gives way.
    // C: dig.c dig
    fn dig_through(&mut self, at: Coord, uwep: ItemId, events: &mut Vec<GameEvent>) {
        let earth = self.is_earthlevel();
        let typ = self.dig_typ(uwep, at);
        let rock = matches!(
            self.level.get_tile(at),
            Tile::Stone | Tile::SecretCorr | Tile::Tree { .. }
        );
        let loose = !matches!(typ, DIGTYP_STATUE | DIGTYP_BOULDER);
        if earth && loose && rock && self.dig_makes_cave(uwep, events) {
            self.dig_done();
            return;
        }
        let Some((digtxt, dmgtxt)) = self.dig_opens(at, (uwep, typ), events) else {
            return; // statue or boulder got taken
        };
        if !self.does_block(at) {
            self.unblock_point(at); // vision: can see through
        }
        if let Some(line) = digtxt.filter(|_| !self.carry.digging.quiet) {
            say(events, &line);
        }
        if let Some(dmgtxt) = dmgtxt {
            self.pay_for_damage(dmgtxt, false, events);
        }
        if earth && self.rn2(3) == 0 {
            self.debris_alive(at, events);
        }
        if let Tile::Door { trapped: true, .. } = self.level.get_tile(at) {
            self.level.set_tile(at, DOORWAY);
            self.b_trapped("door", false, events);
            self.recalc_block_point(at);
        }
        self.dig_done();
    }

    /// `dig`'s `cleanup`.
    // C: dig.c dig
    fn dig_done(&mut self) {
        let moves = self.scheduler.turn as i64;
        let digging = &mut self.carry.digging;
        digging.lastdigtime = moves;
        digging.quiet = false;
        digging.level = (0, -1);
    }

    /// `dig`: the statue, the boulder or the square gives way; `None` if what
    /// she dug is not there any more.
    // C: dig.c dig
    fn dig_opens(
        &mut self,
        at: Coord,
        (uwep, typ): (ItemId, i32),
        events: &mut Vec<GameEvent>,
    ) -> Option<Opened> {
        let loc = self.locale;
        if typ == DIGTYP_STATUE {
            let statue = self.sobj_here(K::STATUE, at)?;
            // a statue trap told of itself and updated the screen
            let broke = self.break_statue(statue, at, events);
            let line = broke.then(|| Messages::statue_shatters("statue", loc));
            return Some((line, None));
        }
        if typ == DIGTYP_BOULDER {
            self.dig_breaks_boulder(at, events)?;
            return Some((Some(Messages::boulder_falls_apart(loc).into()), None));
        }
        let shopedge = !self.in_rooms(at, SHOPBASE).is_empty();
        let mut dmgtxt = None;
        let done = match self.level.get_tile(at).clone() {
            Tile::Stone | Tile::SecretCorr | Tile::Tree { .. } if typ == DIGTYP_TREE => {
                self.dig_fells_tree(at);
                DigDone::Tree
            }
            Tile::Stone | Tile::SecretCorr | Tile::Tree { .. } => {
                self.level.set_tile(at, Tile::Corr);
                DigDone::Rock
            }
            tile if tile.is_wall() => {
                if shopedge {
                    self.add_damage(at, 10 * i64::from(self.acurrstr())); // SHOP_WALL_DMG
                    dmgtxt = Some("damage");
                }
                self.level.set_tile(at, self.dug_wall(at));
                DigDone::Wall
            }
            Tile::SecretDoor { .. } => {
                self.cvt_sdoor_to_door(at);
                self.break_door_down(at);
                DigDone::SecretDoor
            }
            tile if tile.is_closed_door() => {
                if shopedge {
                    self.add_damage(at, SHOP_DOOR_COST);
                    dmgtxt = Some("break");
                }
                self.break_door_down(at);
                let tool = self.simpleonames(uwep);
                return Some((Some(Messages::dig_done(DigDone::Door(&tool), loc)), dmgtxt));
            }
            _ => return None,
        };
        Some((Some(Messages::dig_done(done, loc)), dmgtxt))
    }

    // C: part of dig (dig.c)
    fn dig_breaks_boulder(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Option<()> {
        let boulder = self.floor_boulder_at(at)?;
        self.fracture_rock(boulder, events);
        if let Some(another) = self.floor_boulder_at(at) {
            // another boulder here, restack it to the top
            self.obj_extract_self(another);
            self.place_object_with(another, at, events);
        }
        Some(())
    }

    /// `dig`: a door that is not trapped is broken.
    // C: dig.c dig
    fn break_door_down(&mut self, at: Coord) {
        if let Tile::Door {
            state,
            trapped: false,
        } = self.level.get_tile_mut(at)
        {
            *state = DoorState::Broken;
        }
    }

    /// `dig` and `mdig_tunnel`: what a wall at `at` becomes.
    // C: dig.c dig, mdig_tunnel
    pub(crate) fn dug_wall(&self, at: Coord) -> Tile {
        if self.is_maze_lev() {
            Tile::Room
        } else if self.level.flags.is_cavernous_lev && !self.in_town(at) {
            Tile::Corr
        } else {
            DOORWAY
        }
    }

    /// `dig`: the tree is cut down.
    // C: dig.c dig
    fn dig_fells_tree(&mut self, at: Coord) {
        self.level.set_tile(at, Tile::Room);
        if self.rn2(5) == 0 {
            self.rnd_treefruit_at(at);
        }
        if self.hero_race == RaceId::Elf || self.role_is(nethacked_data::RoleId::Ranger) {
            self.adjalign_now(-1);
        }
    }
}
