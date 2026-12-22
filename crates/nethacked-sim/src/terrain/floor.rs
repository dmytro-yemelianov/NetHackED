//! What a thing does as it lands on the floor (C do.c `flooreffects`,
//! `boulder_hits_pool`), card W1.

use nethacked_arena::ItemId;
use nethacked_data::mondata::{nonliving, passes_walls, throws_rocks};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{BoulderPlugs, FloorLine, Messages};
use nethacked_types::{Buc, Coord, ItemClass, Tile, TrapType};

use super::damage::ER_DESTROYED;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mkobj::kinds::is_pudding;
use crate::mtravel::is_pit;
use crate::trap::pits::is_hole;
use crate::uhitm::Hmon;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// C `WT_SPLASH_THRESHOLD` (weight.h:11).
const WT_SPLASH_THRESHOLD: u32 = 9;

impl SimulationWorld {
    /// Says `line` with the opening of `You_hear`, if the hero can hear.
    // C: pline.c You_hear
    pub(super) fn hear_line(
        &self,
        line: impl FnOnce(&'static str) -> String,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(you) = self.you_hear() {
            say(events, &line(you));
        }
    }

    /// C `boulder_hits_pool(otmp, rx, ry, pushing)`: the boulder `otmp`,
    /// free or `pushing` on the floor beside, goes into the water or the lava
    /// at `at` and may fill it. False where there is neither.
    // C: do.c boulder_hits_pool
    pub(crate) fn boulder_hits_pool(
        &mut self,
        otmp: ItemId,
        at: Coord,
        pushing: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let tile = self.level.get_tile(at).clone();
        let lava = tile.is_lava();
        if !lava && !self.is_pool(at) {
            return false;
        }
        let what = self.waterbody_name(at);
        let chance = self.rn2(10); // water: 90%; lava: 10%
                                   // not modelled: the Plane of Water, which no boulder fills (M6c)
        let fills_up = match (tile.is_waterwall(), lava) {
            (true, _) => chance < 5,
            (false, true) => chance == 0,
            (false, false) => chance != 0,
        };
        if fills_up {
            self.boulder_fills_pool(at, events);
            if pushing {
                // not modelled: the steed that pushes (M7)
                let name = self.the_xname_observe(otmp);
                say(events, &Messages::you_push_into(&name, what, self.locale));
                if !self.blind() {
                    say(events, FloorLine::NowCross.text(self.locale));
                }
            }
        }
        if !fills_up || !pushing {
            let sees = if pushing {
                !self.blind()
            } else {
                self.cansee(at)
            };
            if !self.plight.uinwater {
                if sees {
                    let name = self.the_xname_observe(otmp);
                    let line = Messages::large_splash(&name, fills_up, what, self.locale);
                    say(events, &line);
                } else {
                    let l = self.locale;
                    self.hear_line(|you| Messages::hears_splash(you, lava, l), events);
                }
                self.wake_nearto(at, 40, events);
            }
            self.after_splash(at, (fills_up, lava, sees), events);
        }
        // boulder is now gone
        if pushing {
            let all = self.arena.items[otmp].quantity;
            self.useupf(otmp, all, events);
        } else {
            self.obfree(otmp);
        }
        true
    }

    /// `boulder_hits_pool` when the pool is full: floor, and whoever was in
    /// it is buried with what lay there.
    // C: do.c boulder_hits_pool
    fn boulder_fills_pool(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        // not modelled: a raised drawbridge's DB_UNDER, which becomes floor:
        // the engine's bridge has no mask (M6b)
        if !matches!(self.level.get_tile(at), Tile::Drawbridge { .. }) {
            self.level.set_tile(at, Tile::Room);
            self.recalc_block_point(at);
        }
        if let Some(mtmp) = self.m_at(at) {
            if self.arena.actors[mtmp].hp > 0 && !self.m_in_air(mtmp) {
                self.mondied(mtmp, events);
            }
        }
        if self.level.traps.contains_key(&at) {
            self.delfloortrap(at, events);
        }
        self.bury_objs(at, events);
    }

    /// `boulder_hits_pool` after the splash: the hero in the filled pool is
    /// on dry land, the one beside lava is hit by it.
    // C: do.c boulder_hits_pool
    fn after_splash(
        &mut self,
        at: Coord,
        (fills_up, lava, sees): (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let hero = self.hero_coord();
        if fills_up && self.plight.uinwater && hero == at {
            self.set_uinwater(false, events);
            self.vision.full_recalc = true;
            say(events, FloorLine::DryLandAgain.text(self.locale));
        } else if lava && hero.chebyshev_distance(at) <= 1 {
            let resists = self.fire_resistance();
            // not modelled: hliquid's hallucinated liquids (M7)
            let line = Messages::hit_by_molten_lava(resists, self.locale);
            say(events, line);
            self.burn_away_slime(events);
            let dmg = self.d(if resists { 1 } else { 3 }, 6) as i32;
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, Killer::by("molten lava"), events);
        } else if !fills_up && sees {
            say(events, FloorLine::SinksWithoutTrace.text(self.locale));
        }
    }

    /// C `flooreffects(obj, x, y, verb)`: what `at` does to `obj`, which is
    /// on no list, as it comes to lie there; `verb` is "fall", "drop" or "".
    /// True when `obj` is gone.
    // C: do.c flooreffects
    pub(crate) fn flooreffects(
        &mut self,
        obj: ItemId,
        at: Coord,
        verb: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // erode_obj() needs bhitpos, which wand zapping has in use too
        let save_bhitpos = self.attack.bhitpos;
        self.attack.bhitpos = Some(at);
        let boulder = self.otyp(obj) == Some(K::BOULDER);
        let trap = self.level.traps.get(&at).map(|t| t.trap_type);
        let here = at == self.hero_coord();
        let res = if boulder && self.boulder_hits_pool(obj, at, false, events) {
            true
        } else if boulder && trap.is_some_and(|t| is_pit(t) || is_hole(t)) {
            self.boulder_plugs_trap(obj, at, verb, events)
        } else if self.level.get_tile(at).is_lava() {
            self.lava_damage(obj, at, events)
        } else if self.is_pool(at) {
            self.falls_into_water(obj, here, events)
        } else if here && (self.uteetering_at_seen_pit(at) || self.uescaped_shaft(at)) {
            self.tumbles_down(obj, at, events)
        } else if is_pudding(self.otyp(obj)) {
            self.globs_stick_together(obj, at, events)
        } else if self.attack.mon_moving
            && matches!(
                self.level.get_tile(at),
                Tile::Altar { .. } | Tile::HighAltar { .. }
            )
            && self.cansee(at)
        {
            self.doaltarobj(obj, events);
            false
        } else {
            self.potion_on_hot_ground(obj, at, events)
        };
        self.attack.bhitpos = save_bhitpos;
        res
    }

    /// `flooreffects` of a boulder onto a pit or a hole: it hits who is
    /// trapped there, then fills it.
    // C: do.c flooreffects
    fn boulder_plugs_trap(
        &mut self,
        obj: ItemId,
        at: Coord,
        verb: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some((ttyp, tseen)) = self.level.traps.get(&at).map(|t| (t.trap_type, t.tseen)) else {
            return false;
        };
        let here = at == self.hero_coord();
        let mtmp = self.m_at(at);
        let trapped = mtmp.filter(|&m| self.arena.actors[m].mon.mtrapped);
        let mut squished = false;
        if trapped.is_some() || (self.plight.utrap != 0 && here) {
            if !verb.is_empty() && (self.cansee(at) || here) {
                let with_you = mtmp.is_none();
                let line = Messages::boulder_into_pit(self.blind(), verb, with_you, self.locale);
                say(events, &line);
            }
            if let Some(m) = mtmp {
                let gone = |d: &_| passes_walls(d) || throws_rocks(d);
                if !self.mdat(m).is_some_and(gone) {
                    self.boulder_hits_trapped(m, obj, events);
                }
                if let Some(m) = self.arena.actors.get_mut(m) {
                    m.mon.mtrapped = false;
                }
            } else if !self.passes_walls() && !self.youmonst_data().is_some_and(throws_rocks) {
                let dmg = self.rnd(15) as i32;
                let dmg = maybe_half_phys(dmg, self.half_physical_damage());
                if self.losehp(dmg, Killer::bare("squished under a boulder"), events) {
                    return true;
                }
                squished = true;
            } else {
                self.reset_utrap(true, events);
            }
        }
        if !verb.is_empty() && !squished {
            self.say_boulder_plugs((ttyp, tseen), at, verb, events);
        }
        // the trap might have gone away with the monster (fill_pit)
        if self.level.traps.contains_key(&at) {
            self.delfloortrap(at, events);
            if self.plight.utrap != 0 && here {
                self.reset_utrap(false, events);
            }
        }
        self.useupf(obj, 1, events);
        self.bury_objs(at, events);
        true
    }

    /// What the hero sees or hears of a boulder that fills a trap.
    // C: do.c flooreffects
    fn say_boulder_plugs(
        &self,
        (ttyp, tseen): (TrapType, bool),
        at: Coord,
        verb: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let (here, l) = (at == self.hero_coord(), self.locale);
        if self.blind() && here {
            self.hear_line(|you| Messages::hears_boulder(you, true, verb, l), events);
        } else if self.cansee(at) {
            let what = match ttyp {
                TrapType::TrapDoor => BoulderPlugs::TrapDoor { unseen: !tseen },
                TrapType::Hole => BoulderPlugs::Hole,
                _ => BoulderPlugs::Pit,
            };
            say(events, Messages::boulder_plugs(what, l));
        } else {
            self.hear_line(|you| Messages::hears_boulder(you, false, verb, l), events);
        }
    }

    /// `flooreffects`: the boulder hits the monster in the pit, the hero's
    /// doing or, in the monsters' turn, nobody's.
    // C: do.c flooreffects
    fn boulder_hits_trapped(
        &mut self,
        mtmp: nethacked_arena::ActorId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(wobj) = self.weapon_obj(obj) else {
            return;
        };
        let target = self.weapon_target(&self.arena.actors[mtmp]);
        if !self.attack.mon_moving {
            self.hmon_boulder(mtmp, &wobj, &target, events);
            return;
        }
        let damage = self.dmgval(&wobj, &target).max(0) as u32;
        let m = &mut self.arena.actors[mtmp];
        m.hp = m.hp.saturating_sub(damage);
        if m.hp == 0 {
            if self.canspotmon(&self.arena.actors[mtmp]) {
                let vamp = self.is_vampshifter(mtmp);
                let dead = self.mdat(mtmp).is_some_and(nonliving) || vamp;
                let how = if dead { "destroyed" } else { "killed" };
                let who = self.ray_monnam(mtmp);
                say(events, &Messages::explosion_kills(&who, how, self.locale));
            }
            self.mondied(mtmp, events);
        }
    }

    /// C `hmon(mtmp, obj, HMON_THROWN, 1)` of a boulder into a pit.
    // C: uhitm.c hmon
    fn hmon_boulder(
        &mut self,
        mon: nethacked_arena::ActorId,
        wobj: &crate::weapon::WeaponObj,
        target: &crate::weapon::Target,
        events: &mut Vec<GameEvent>,
    ) {
        let anger_guards = self.anger_guards(mon);
        let (damage, _) = self.hmon_hitmon(Some(wobj), target, Hmon::Thrown, 0, events);
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(damage);
        let lethal = m.hp == 0;
        m.is_dead = lethal;
        self.hmon_hitmon_pet(mon, damage, lethal, events);
        if lethal {
            self.hero_blow_kills(mon, Some(wobj.id), events);
        } else {
            let name = self.obj_name_observe(wobj.id);
            let who = self.hit_target(mon);
            let it = who == Messages::ray_it(self.locale);
            let force = if damage <= 4 || it { "." } else { "!" };
            let line = Messages::missile_hits(name.obj(), None, &who, force, self.locale);
            say(events, &line);
            self.wakeup(mon, true, events);
        }
        if self.arena.actors.contains_key(mon) {
            self.hmon_after(mon, anger_guards, events);
        }
    }

    /// `flooreffects` in water: a splash the hero hears at her feet, then
    /// what water does.
    // C: do.c flooreffects
    fn falls_into_water(&mut self, obj: ItemId, here: bool, events: &mut Vec<GameEvent>) -> bool {
        let aloft = self.levitation() || self.flying();
        if (self.blind() || aloft) && !self.deaf() && here && !self.plight.uinwater {
            if self.weight(obj) > WT_SPLASH_THRESHOLD {
                say(events, FloorLine::Splash.text(self.locale));
            } else if aloft {
                say(events, FloorLine::Plop.text(self.locale));
            }
        }
        self.water_damage(Some(obj), None, false, events) == ER_DESTROYED
    }

    /// `flooreffects` at the edge of a pit or a hole the hero stands over.
    // C: do.c flooreffects
    fn tumbles_down(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some((ttyp, by_u)) = self.level.traps.get(&at).map(|t| (t.trap_type, t.madeby_u))
        else {
            return false;
        };
        if !is_pit(ttyp) {
            // ship_object says that it falls through the hole
            return self.ship_object(obj, at, false, events);
        }
        let l = self.locale;
        if self.blind() && !self.deaf() {
            let name = self.the_xname_observe(obj);
            self.hear_line(|you| Messages::hears_tumble(you, &name, l), events);
        } else {
            let verb = Messages::verb_of_falling(false, self.is_plural(obj), l);
            let tumbles = self.tobjnam_observe(obj, Some(verb));
            say(events, &Messages::tumbles_into_pit(&tumbles, by_u, l));
        }
        false
    }

    /// `flooreffects` of a glob: it takes in the globs it touches, or one of
    /// them takes it.
    // C: do.c flooreffects
    fn globs_stick_together(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        while let Some(otmp) = self.obj_nexto_xy(obj, at, true) {
            self.pudding_merge_message(obj, otmp, events);
            if self.obj_meld(obj, otmp, events) != Some(obj) {
                return true;
            }
        }
        false
    }

    /// `flooreffects` of a potion on a hot level: it may shatter.
    // C: do.c flooreffects
    fn potion_on_hot_ground(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let ground = matches!(self.level.get_tile(at), Tile::Room | Tile::Corr);
        if self.oclass(obj) != Some(ItemClass::Potion)
            || self.level.flags.temperature <= 0
            || !ground
        {
            return false;
        }
        let (seen, l) = (self.cansee(at), self.locale);
        let plural = self.is_plural(obj);
        if seen {
            let verb = Messages::verb_of_falling(true, plural, l);
            let heats = self.tobjnam_observe(obj, Some(verb));
            say(events, &Messages::heats_up(&heats, plural, l));
        }
        let item = &self.arena.items[obj];
        let mut survival = if item.buc == Buc::Blessed { 70 } else { 50 };
        if item.obj.invlet != '\0' {
            survival += self.player_luck * 2;
        }
        if self.otyp(obj) == Some(K::POT_OIL) {
            survival = 100;
        }
        if self.obj_resists(obj, survival.max(0) as u32, 100) {
            return false;
        }
        if seen {
            say(events, &Messages::shatters_from_heat(plural, l));
        } else {
            self.hear_line(|you| Messages::hears_shattering(you, l), events);
        }
        self.breakobj(obj, at, false, false, events);
        true
    }
}
