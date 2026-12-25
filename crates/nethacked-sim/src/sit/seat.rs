//! `#sit` (sit.c `dosit`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{
    amorphous, eggs_in_water, humanoid, is_hider, lays_eggs, likes_lava, slithy,
};
use nethacked_data::symbols::{cmap, MAP_SYMS};
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M};
use nethacked_i18n::{Messages, SitLine as Line};
use nethacked_types::{ItemClass, Tile, TrapType};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::identify::is_box;
use crate::mdeath::sticks;
use crate::mtrap::mintrapflags::VIASITTING;
use crate::seduce::sex_of;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `dosit()`: whether it took a move, which a question that is open
    /// takes with its answer.
    // C: sit.c dosit
    pub(crate) fn dosit(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        let form = self.youmonst_data().cloned();
        let is = |test: fn(&nethacked_data::ruleset::MonsterDef) -> bool| {
            form.as_ref().is_some_and(test)
        };
        let upolyd = self.hero.upolyd();
        let gremlin = upolyd && is(|d| d.id == Some(M::GREMLIN));
        if self.cannot_sit(events) {
            return false;
        }
        let pool = self.is_pool(here);
        let fountain = matches!(self.level.get_tile(here), Tile::Fountain { .. });
        if (pool && !self.plight.uinwater) || (gremlin && (fountain || pool)) {
            self.sit_in_water(gremlin, events); // water walking
            return true;
        }
        // ensure we're not standing on the precipice
        let precipice = self.uteetering_at_seen_pit(here) || self.uescaped_shaft(here);
        let top = self.arena.items_at_floor(here).first().copied();
        let stuck = self.plight.utrap > 0
            && matches!(
                self.plight.utraptype,
                UTrapType::Lava | UTrapType::InFloor | UTrapType::BuriedBall
            );
        if let Some(obj) = top.filter(|_| !precipice) {
            self.sit_on_what_lies(obj, events);
        } else if self.trap_at(here).is_some() || stuck {
            self.sit_in_trap(events);
        } else if (self.plight.uinwater || self.is_waterlevel()) && !is(eggs_in_water) {
            let line = match self.is_waterlevel() {
                true => Line::NoCushions,
                false => Line::MuddyBottom,
            };
            say(events, line.text(self.locale));
        } else if pool && !is(eggs_in_water) {
            self.sit_in_water(gremlin, events);
        } else {
            return self.sit_on_terrain(events);
        }
        true
    }

    /// The hero who can't sit, and why.
    // C: part of `dosit` (sit.c)
    fn cannot_sit(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        if let Some(steed) = self.hero.mount.as_ref().map(|m| m.steed_id) {
            let steed = self.monster_view(steed);
            say(events, &Messages::already_sitting(&steed, loc));
            return true;
        }
        let ptr = self.youmonst_data();
        // trapper can stay hidden on floor
        let off_ceiling = ptr.is_some_and(|d| is_hider(d) && d.id != Some(M::TRAPPER));
        let holds = ptr.is_some_and(sticks);
        if off_ceiling {
            self.plight.uundetected = false; // no longer on the ceiling
        }
        if !self.can_reach_floor(false) {
            let line = match (self.plight.uswallow, self.levitation()) {
                (true, _) => Line::NoSeats,
                (false, true) => Line::Tumble,
                (false, false) => Line::OnAir,
            };
            say(events, line.text(loc));
            return true;
        }
        let Some(ustuck) = self.plight.ustuck.filter(|_| !holds) else {
            return false;
        };
        // holding monster is next to hero rather than beneath, but
        // hero is in no condition to actually sit at has/her own spot
        let his = self.mdat(ustuck).is_some_and(humanoid);
        let his = his.then(|| sex_of(self.mon_gender(ustuck)));
        let holder = self.monster_view(ustuck);
        say(events, &Messages::no_lap(&holder, his, loc));
        true
    }

    // C: part of `dosit` (sit.c), `OBJ_AT(u.ux, u.uy)`
    fn sit_on_what_lies(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let (otyp, class) = (self.otyp(obj), self.arena.items[obj].class);
        let quan = self.arena.items[obj].quantity;
        let dragon = self.youmonst_data().is_some_and(|d| d.glyph == 'D');
        if dragon && class == ItemClass::Coin {
            let meager = quan + self.player_gold < self.hero_level() * 1000;
            let line = match meager {
                true => Line::MeagerHoard,
                false => Line::Hoard,
            };
            say(events, line.text(loc));
            return;
        }
        if otyp == Some(K::TOWEL) {
            say(events, Line::Picnic.text(loc));
            return;
        }
        let coils = self.youmonst_data().is_some_and(slithy);
        let name = self.the_xname_observe(obj);
        say(events, &Messages::sit_on_object(&name, coils, loc));
        let corpse = self.corpsenm(obj).filter(|_| otyp == Some(K::CORPSE));
        if corpse.is_some_and(|m| amorphous(&self.ruleset.monsters[m])) {
            say(events, Line::Squishy.text(loc));
        } else if otyp == Some(K::CREAM_PIE) {
            if !self.deaf() {
                say(events, Line::Squelch.text(loc));
            }
            self.useupf(obj, quan, events);
        } else if !otyp.is_some_and(is_box) && self.material_of(obj) != Some(Material::Cloth) {
            say(events, Line::Uncomfortable.text(loc));
        }
    }

    // C: part of `dosit` (sit.c), `trap != 0 || (u.utrap && ...)`
    fn sit_in_trap(&mut self, events: &mut Vec<GameEvent>) {
        let (loc, here) = (self.locale, self.hero_coord());
        if self.plight.utrap == 0 {
            // when flying, she will immediately take off again unless she
            // becomes stuck in a holding trap
            let line = match self.flying() {
                true => Line::Land,
                false => Line::SitDown,
            };
            say(events, line.text(loc));
            self.dotrap(here, VIASITTING, events);
            return;
        }
        self.exercise(Attr::Wis, false, events); // you're getting stuck longer
        match self.plight.utraptype {
            UTrapType::BearTrap => {
                let foot = self.body_part(self.player_id, Part::Foot);
                say(events, &Messages::cant_sit_in_bear_trap(foot, loc));
                self.plight.utrap += 1;
            }
            UTrapType::Pit => {
                if self.trap_at(here) == Some(TrapType::SpikedPit) {
                    say(events, Line::OnSpike.text(loc));
                    let dmg = match self.half_physical_damage() {
                        true => self.rn2(2) as i32,
                        false => 1,
                    };
                    if self.losehp(dmg, Killer::by("sitting on an iron spike"), events) {
                        return; // C: done() does not come back
                    }
                    self.exercise(Attr::Str, false, events);
                } else {
                    say(events, Line::InPit.text(loc));
                }
                self.plight.utrap += self.rn2(5);
            }
            UTrapType::Web => {
                say(events, Line::InWeb.text(loc));
                self.plight.utrap += self.rn1(10, 5) as u32;
            }
            UTrapType::Lava => {
                // Must have fire resistance or they'd be dead already
                say(events, Line::InLava.text(loc));
                self.burn_away_slime(events);
                self.plight.utrap += self.rnd(4);
                let dmg = self.d(2, 10) as i32; // lava damage
                self.losehp(dmg, Killer::by("sitting in lava"), events);
            }
            UTrapType::InFloor | UTrapType::BuriedBall => {
                say(events, Line::CantManeuver.text(loc));
                self.plight.utrap += 1;
            }
            UTrapType::None => {}
        }
    }

    // C: sit.c dosit (in_water)
    fn sit_in_water(&mut self, gremlin: bool, events: &mut Vec<GameEvent>) {
        say(events, Line::InWater.text(self.locale));
        if gremlin {
            // splitting--or failing to do so--protects gear from the water
            let here = self.hero_coord();
            let fountain = matches!(self.level.get_tile(here), Tile::Fountain { .. });
            if self.split_hero(None, events).is_some() && fountain {
                self.dryup(here, true, events);
            }
            return;
        }
        let (uarm, uarmf) = (self.worn.uarm, self.worn.uarmf);
        if self.rn2(10) == 0 && uarm.is_some() {
            self.water_damage(uarm, Some("armor"), true, events);
        }
        let boots = uarmf.is_some_and(|b| self.otyp(b) != Some(K::WATER_WALKING_BOOTS));
        if self.rn2(10) == 0 && boots {
            // C wets the body armor for the boots too
            self.water_damage(self.worn.uarm, Some("armor"), true, events);
        }
    }

    /// The end of `dosit`: on what stands there, or on nothing at all.
    // C: part of `dosit` (sit.c)
    fn sit_on_terrain(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let (loc, here) = (self.locale, self.hero_coord());
        let on = |what: &str| Messages::sit_on_the(what, loc);
        let symbol = |sym: usize| on(MAP_SYMS[sym].explain);
        match self.level.get_tile(here) {
            Tile::Sink { .. } => {
                say(events, &symbol(cmap::S_sink));
                let line = match self.youmonst_data().is_none_or(humanoid) {
                    true => Line::RumpWet,
                    false => Line::UndersideWet,
                };
                say(events, line.text(loc));
            }
            Tile::Altar { .. } => {
                say(events, &symbol(cmap::S_altar));
                self.altar_wrath(here, events);
            }
            Tile::Grave { .. } => say(events, &symbol(cmap::S_grave)),
            Tile::Stairs { .. } | Tile::BranchStairs { .. } => say(events, &on("stairs")),
            Tile::Ladder { .. } => say(events, &on("ladder")),
            tile if tile.is_lava() => {
                say(events, &on("lava")); // must be WWalking
                self.sit_on_lava(events);
            }
            tile if tile.is_ice() => {
                say(events, &symbol(cmap::S_ice));
                if !self.cold_resistance() {
                    say(events, Line::IceCold.text(loc));
                }
            }
            Tile::Drawbridge { open: true, .. } => say(events, &on("drawbridge")),
            Tile::Throne { .. } => {
                say(events, &symbol(cmap::S_throne));
                return self.throne_sit_effect(events);
            }
            _ if self.youmonst_data().is_some_and(lays_eggs) => return self.lay_an_egg(events),
            _ => say(events, &Messages::fun_sitting(self.surface(here), loc)),
        }
        true
    }

    // C: part of `dosit` (sit.c), `is_lava(u.ux, u.uy)`
    fn sit_on_lava(&mut self, events: &mut Vec<GameEvent>) {
        self.burn_away_slime(events);
        if self.youmonst_data().is_some_and(likes_lava) {
            say(events, Line::LavaWarm.text(self.locale));
            return;
        }
        say(events, Line::LavaBurns.text(self.locale));
        let dice = if self.fire_resistance() { 2 } else { 10 };
        let dmg = self.d(dice, 10) as i32; // lava damage
        self.losehp(dmg, Killer::by("sitting on lava"), events);
    }
}
