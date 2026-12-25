//! Pits and holes the hero, a monster or a blast digs (dig.c `dighole`,
//! `digactualhole`), card D1.

use nethacked_arena::ItemId;
use nethacked_data::attack_tables::EXPL_MAGICAL;
use nethacked_data::mondata::{is_clinger, is_floater, is_flyer};
use nethacked_data::{ItemKindId as K, MonsterSize};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{DigFail, HeldByPet, Messages};
use nethacked_types::{Coord, DbUnder, Locale, Tile, TrapType};

use super::check::{DigBy, DigCheck};
use crate::events::GameEvent;
use crate::explode::TRAP_EXPLODE;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::mtravel::is_pit;
use crate::muse::MIGR_RANDOM;
use crate::priest::amask2align;
use crate::shk::SHOP_PIT_COST;
use crate::sight::UTrapType;
use crate::trap::undestroyable_trap;
use crate::world::{say, SimulationWorld};

/// What `digactualhole` knows of the square before the trap changes it.
struct Dug {
    at: Coord,
    madeby: DigBy,
    hole: bool,
    old: Tile,
    /// C `surface_type`.
    surface: &'static str,
    /// C `furniture`, by its own word.
    furniture: &'static str,
    shopdoor: bool,
    pile: Vec<ItemId>,
}

impl Dug {
    /// BY_OBJECT means the hero broke a wand, so blame her for it.
    fn heros_fault(&self) -> bool {
        !matches!(self.madeby, DigBy::Monster(_))
    }
}

impl SimulationWorld {
    /// C `furniture_handled(x, y, madeby_u)`: a fountain, a sink or a
    /// drawbridge that is dug is destroyed in its own way. Whether it was one.
    // C: dig.c furniture_handled
    fn furniture_handled(
        &mut self,
        at: Coord,
        madeby_u: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match self.level.get_tile(at) {
            Tile::Fountain { .. } => {
                self.dogushforth(0, events);
                if let Tile::Fountain { warned, .. } = self.level.get_tile_mut(at) {
                    *warned = true; // force dryup
                }
                self.dryup(at, madeby_u, events);
            }
            Tile::Sink { .. } => self.breaksink(at, events),
            _ if self.bridge_or_portcullis(at) => {
                // if under the portcullis, the bridge is adjacent
                let bridge = self.find_drawbridge(at).unwrap_or(at);
                self.destroy_drawbridge(bridge, events);
            }
            _ => return false,
        }
        true
    }

    /// C `digactualhole(x, y, madeby, ttyp)`: a pit or a hole at `at`, and
    /// what it does to who is there.
    // C: dig.c digactualhole
    pub(crate) fn digactualhole(
        &mut self,
        at: Coord,
        madeby: DigBy,
        mut ttyp: TrapType,
        events: &mut Vec<GameEvent>,
    ) {
        if at == self.hero_coord() && self.plight.utrap > 0 {
            match self.plight.utraptype {
                UTrapType::BuriedBall => self.buried_ball_to_punishment(events),
                UTrapType::InFloor => self.reset_utrap(false, events),
                _ => {}
            }
        }
        if self.furniture_handled(at, madeby == DigBy::You, events) {
            return;
        }
        if ttyp != TrapType::Pit && !self.can_dig_down() && !self.level.sq(at).candig {
            ttyp = TrapType::Pit; // C impossible()
        }
        // maketrap() might change terrain type but we deliver messages after
        // that, so prepare in advance
        let old = self.level.get_tile(at).clone();
        let furniture = self.surface(at);
        let dug = Dug {
            at,
            madeby,
            hole: ttyp != TrapType::Pit,
            surface: match old.is_furniture() {
                true if self.is_earthlevel() => "ground",
                true => "floor",
                false => furniture,
            },
            furniture,
            shopdoor: matches!(old, Tile::Door { .. }) && !self.in_rooms(at, SHOPBASE).is_empty(),
            pile: self.arena.items_at_floor(at),
            old,
        };
        if !self.maketrap(at, ttyp, events) {
            return;
        }
        if let Some(trap) = self.level.traps.get_mut(&at) {
            trap.madeby_u = dug.heros_fault();
            trap.tseen = false;
        }
        if self.cansee(at) {
            self.seetrap(at);
        } else if madeby == DigBy::You {
            self.feeltrap(at);
        }
        self.hole_lines(&dug, events);
        match (dug.hole, at == self.hero_coord()) {
            (false, _) => self.pit_dug(&dug, events),
            (true, true) => self.hole_under_hero(&dug, events),
            (true, false) => self.hole_under_monster(&dug, events),
        }
    }

    /// `digactualhole`'s lines of the new pit or hole. Its `tname`, never
    /// hallucinated, is "pit" or "hole": `hole` picks the whole line.
    // C: dig.c digactualhole
    // C: trap.c trapname
    fn hole_lines(&mut self, dug: &Dug, events: &mut Vec<GameEvent>) {
        let (loc, hole, seen) = (self.locale, dug.hole, self.cansee(dug.at));
        let digger = match dug.madeby {
            DigBy::Monster(m) if self.canseemon(&self.arena.actors[m]) => Some(m),
            _ => None,
        };
        if dug.madeby == DigBy::You {
            let here = dug.at == self.hero_coord();
            say(
                events,
                &Messages::you_dig(hole, here.then_some(dug.surface), loc),
            );
        } else if let Some(m) = digger {
            let view = self.monster_view(m);
            say(events, &Messages::mon_digs(&view, hole, dug.surface, loc));
        } else if seen {
            let crumbles = dug.old.is_wall() || dug.old == Tile::Stone; // IS_STWALL
            say(
                events,
                &Messages::hole_appears(crumbles, hole, dug.surface, loc),
            );
        }
        if dug.old.is_furniture() && seen {
            let align = match dug.old {
                Tile::Altar { align, .. } => {
                    Some(nethacked_i18n::t_align(align, Locale::En).to_lowercase())
                }
                _ => None,
            };
            say(
                events,
                &Messages::furniture_falls((align.as_deref(), dug.furniture), hole, loc),
            );
        }
        // wrath should immediately follow altar destruction message
        if let Tile::Altar { align, .. } = dug.old {
            if dug.heros_fault() {
                self.desecrate_altar(false, amask2align(align) as i8, events);
            }
        }
    }

    /// `digactualhole`: what a new pit does.
    // C: dig.c digactualhole
    fn pit_dug(&mut self, dug: &Dug, events: &mut Vec<GameEvent>) {
        let at = dug.at;
        if dug.shopdoor && dug.heros_fault() {
            self.pay_for_damage("ruin", false, events);
        } else {
            self.add_damage(at, if dug.heros_fault() { SHOP_PIT_COST } else { 0 });
        }
        if dug.madeby == DigBy::You {
            self.wake_nearby(false, events);
        }
        let aloft = self.levitation() || self.flying();
        // in case we're digging down while encased in solid rock which is
        // blocking levitation or flight
        self.switch_terrain(events);
        let wont_fall = aloft || self.levitation() || self.flying();
        if at == self.hero_coord() {
            if wont_fall {
                self.reset_utrap(true, events);
            } else {
                let tim = self.rn1(4, 2).max(0) as u32;
                self.set_utrap(tim, UTrapType::Pit);
                self.vision.full_recalc = true; // vision limits change
            }
            if self.arena.items_at_floor(at) != dug.pile {
                let _ = self.autopickup(events); // something unearthed
            }
        } else if let Some(mtmp) = self.m_at(at) {
            let (flies, floats) = self
                .mdat(mtmp)
                .map_or((false, false), |d| (is_flyer(d), is_floater(d)));
            if flies || floats {
                if self.canseemon(&self.arena.actors[mtmp]) {
                    let view = self.monster_view(mtmp);
                    say(
                        events,
                        &Messages::mon_over_the_pit(&view, flies, self.locale),
                    );
                }
            } else if dug.madeby != DigBy::Monster(mtmp) {
                self.mintrap(mtmp, NO_TRAP_FLAGS, events);
            }
        }
    }

    /// `digactualhole`: a hole opens under the hero.
    // C: dig.c digactualhole
    fn hole_under_hero(&mut self, dug: &Dug, events: &mut Vec<GameEvent>) {
        let at = dug.at;
        let aloft = self.levitation() || self.flying();
        self.switch_terrain(events);
        let mut wont_fall = aloft || self.levitation() || self.flying();
        // check for leashed pet that can't fall right now
        if self.plight.ustuck.is_none() && !wont_fall && !self.next_to_u(events) {
            say(
                events,
                Messages::held_by_pet(HeldByPet::Jerked, self.locale),
            );
            wont_fall = true;
        }
        // Floor objects get a chance of falling down. The case where the hero
        // does fall down is treated in goto_level().
        if self.plight.ustuck.is_some() || wont_fall {
            let pile = self.arena.items_at_floor(at);
            if !pile.is_empty() {
                self.impact_drop(None, at, 0, events);
            }
            if pile != dug.pile {
                let _ = self.autopickup(events);
            }
            if dug.shopdoor && dug.heros_fault() {
                self.pay_for_damage("ruin", false, events);
            }
            return;
        }
        if self.hero_rooms.ushops[0] != 0 && dug.heros_fault() {
            self.shopdig(true, events); // shk might snatch pack
        } else {
            // handle any earlier hero-caused damage
            self.pay_for_damage("dig into", true, events);
        }
        say(events, Messages::you_fall_through(self.locale));
        self.goto_level_below(events);
        if self.ending.game.is_some() {
            return; // C: done() does not come back
        }
        // messages for arriving in special rooms
        let here = self.hero_coord();
        self.spoteffects_from(here, false, events);
    }

    /// `digactualhole`: a hole opens elsewhere, perhaps under a monster.
    // C: dig.c digactualhole
    fn hole_under_monster(&mut self, dug: &Dug, events: &mut Vec<GameEvent>) {
        let at = dug.at;
        if dug.shopdoor && dug.heros_fault() {
            self.pay_for_damage("ruin", false, events);
        }
        if !self.arena.items_at_floor(at).is_empty() {
            self.impact_drop(None, at, 0, events);
        }
        let Some(mtmp) = self.m_at(at) else { return };
        let ceiling = self.has_ceiling();
        let stays = self.mdat(mtmp).is_none_or(|d| {
            let grounded = !(is_flyer(d) || is_floater(d) || is_clinger(d) && ceiling);
            !grounded || d.size >= MonsterSize::Huge
        });
        let long = self.arena.actors[mtmp].mon.wormno != 0 && self.count_wsegs(mtmp) > 5;
        // the holder is probably a vortex
        if stays || long || self.plight.ustuck == Some(mtmp) {
            return;
        }
        if !self.teleport_pet(mtmp, false, events) {
            return;
        }
        let castle = self.Is_stronghold();
        if self.is_botlevel() && !castle {
            if self.canseemon(&self.arena.actors[mtmp]) {
                let view = self.monster_view(mtmp);
                say(events, &Messages::mon_avoids_the_trap(&view, self.locale));
            }
            return;
        }
        let tolevel = match castle {
            true => self.valley_level(),
            false => self.get_level(self.cur_depth() + 1),
        };
        if self.arena.actors[mtmp].mon.isshk {
            self.make_angry_shk(mtmp, Coord::new_unchecked(0, 0), events);
        }
        self.migrate_to_level(mtmp, tolevel, (MIGR_RANDOM, None), events);
    }

    /// C `dighole(pit_only, by_magic, cc)`: a pit or a hole is dug at `cc`,
    /// or under the hero. Whether the digging succeeded.
    // C: dig.c dighole
    pub(crate) fn dighole(
        &mut self,
        pit_only: bool,
        by_magic: bool,
        cc: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let at = cc.unwrap_or_else(|| self.hero_coord());
        let there = at != self.hero_coord();
        let trap = self.trap_at(at);
        let old = self.level.get_tile(at).clone();
        let check = self.dig_check(DigBy::You, at);
        let nohole = matches!(check, DigCheck::FailCantDig | DigCheck::FailTooHard);
        let hard_rock = old.is_obstructed()
            && !matches!(old, Tile::SecretDoor { .. })
            && self.level.sq(at).nondiggable;
        let bridge = matches!(old, Tile::Drawbridge { open: true, .. })
            || self.is_drawbridge_wall(at).is_some();
        // what a raised bridge spans counts as the square's liquid
        let under = self.db_under_typ(at).unwrap_or_else(|| old.clone());
        let loc = self.locale;
        let mut dug = false;
        if trap.is_some_and(|t| undestroyable_trap(t) || nohole) || hard_rock {
            say(
                events,
                &Messages::hole_too_hard(self.surface(at), there, loc),
            );
        } else if trap.is_some_and(is_magical_trap) {
            let dam = 20 + self.d(3, 6) as i32;
            self.explode(at, 0, dam, TRAP_EXPLODE, EXPL_MAGICAL, events);
            self.deltrap(at, events);
        } else if under.is_pool() || under.is_lava() {
            say(events, &Messages::liquid_sloshes(under.is_lava(), loc));
            self.wake_nearby(false, events); // splashing
        } else if bridge {
            dug = self.dig_at_bridge(at, pit_only, events);
        } else if let Some(boulder) = self.floor_boulder_at(at) {
            self.boulder_fills_hole(at, (boulder, trap), events);
        } else if matches!(old, Tile::Grave { .. }) {
            self.digactualhole(at, DigBy::You, TrapType::Pit, events);
            self.dig_up_grave(at, events);
            dug = true;
        } else if matches!(old, Tile::Drawbridge { .. }) {
            // must be floor or ice, other cases handled above
            dug = self.dig_under_bridge(at, trap, events);
        } else if matches!(old, Tile::Throne { .. }) {
            // these two are here for the wand of digging
            say(events, &Messages::dig_fail(DigFail::Throne, false, loc));
        } else if matches!(old, Tile::Altar { .. }) {
            say(events, &Messages::dig_fail(DigFail::Altar, false, loc));
        } else {
            let pit = nohole
                || pit_only
                || matches!(check, DigCheck::PassedDestroyTrap | DigCheck::PassedPitOnly);
            self.dig_open_ground(at, (pit, by_magic), events);
            dug = true;
        }
        self.spot_checks(at, &old);
        dug
    }

    /// `dighole` before a raised drawbridge: a "pit", and the fluid flows in, if it can; a hole
    /// would destroy the bridge. Whether it was dug.
    // C: dig.c dighole
    fn dig_under_bridge(
        &mut self,
        at: Coord,
        trap: Option<TrapType>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let typ = self.fillholetyp(at, false);
        let Some(liquid) = super::liquid::liquid_tile(typ) else {
            let there = at != self.hero_coord();
            let line = Messages::hole_too_hard(self.surface(at), there, self.locale);
            say(events, &line);
            return false;
        };
        let lava = liquid.is_lava();
        self.set_db_under(at, if lava { DbUnder::Lava } else { DbUnder::Moat });
        let fill = Messages::hole_fills(lava, self.locale);
        self.liquid_flow(at, typ, trap.map(|_| at), Some(&fill), events);
        true
    }

    /// `dighole` on a lowered drawbridge or at its portcullis; whether it
    /// gives way.
    // C: dig.c dighole
    fn dig_at_bridge(&mut self, at: Coord, pit_only: bool, events: &mut Vec<GameEvent>) -> bool {
        if pit_only {
            say(events, Messages::drawbridge_too_hard(self.locale));
        } else {
            let bridge = self.find_drawbridge(at).unwrap_or(at);
            self.destroy_drawbridge(bridge, events);
        }
        !pit_only
    }

    /// `dighole` under a boulder: it settles into the pit, or it fills the
    /// hole at once. Final outcome: no hole, no boulder.
    // C: dig.c dighole
    fn boulder_fills_hole(
        &mut self,
        at: Coord,
        (boulder, trap): (ItemId, Option<TrapType>),
        events: &mut Vec<GameEvent>,
    ) {
        if trap.is_some_and(is_pit) && self.rn2(2) != 0 {
            let adjacent = at != self.hero_coord();
            say(events, Messages::boulder_settles(adjacent, self.locale));
            if let Some(trap) = self.level.traps.get_mut(&at) {
                trap.trap_type = TrapType::Pit; // crush spikes
            }
        } else {
            say(events, Messages::kadoom(self.locale));
            self.wake_nearby(false, events);
            self.delfloortrap(at, events);
        }
        self.delobj(boulder, events);
    }

    /// `dighole` where nothing resists: liquid nearby fills the hole, or a
    /// pit (`pit`) or a hole is made.
    // C: dig.c dighole
    fn dig_open_ground(
        &mut self,
        at: Coord,
        (pit, by_magic): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let trap = self.trap_at(at);
        let typ = self.fillholetyp(at, false);
        // C clears lev->flags here; what the square becomes has none
        if let Some(liquid) = super::liquid::liquid_tile(typ) {
            if !self.furniture_handled(at, true, events) {
                let fill = Messages::hole_fills(liquid.is_lava(), self.locale);
                self.level.set_tile(at, liquid);
                self.liquid_flow(at, typ, trap.map(|_| at), Some(&fill), events);
            }
            return;
        }
        // magical digging disarms settable traps
        let otyp = match trap {
            Some(TrapType::Landmine) if by_magic => Some(K::LAND_MINE),
            Some(TrapType::BearTrap) if by_magic => Some(K::BEARTRAP),
            _ => None,
        };
        if let Some(otyp) = otyp {
            // convert trap into buried object (deletes trap)
            self.cnv_trap_obj(i32::from(otyp.0), 1, at, true, events);
        }
        // finally we get to make a hole
        let ttyp = if pit { TrapType::Pit } else { TrapType::Hole };
        self.digactualhole(at, DigBy::You, ttyp, events);
    }
}

/// C `is_magical_trap(ttyp)` (trap.h).
// C: trap.h is_magical_trap
pub(crate) fn is_magical_trap(typ: TrapType) -> bool {
    use TrapType::*;
    matches!(
        typ,
        Teleport | LevelTeleport | Magic | AntiMagic | Polymorph
    )
}
