//! The figurine: brought to life by hand, or by its curse (C apply.c
//! `use_figurine`, `fig_transform`).

use nethacked_arena::{ActorId, ItemId, ItemLocation, MApType};
use nethacked_data::mondata::{hides_under, passes_walls, throws_rocks};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::{an, s_suffix};
use nethacked_i18n::monnam::{a_monnam, m_monnam};
use nethacked_i18n::{DropsFrom, FigurineLine, FigurineSet, Hides, Messages};
use nethacked_types::{Coord, Locale};

use crate::events::GameEvent;
use crate::monmove::gait::gait;
use crate::monmove::isok;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::question::Aim;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// What keeps the figurine from its place `at` (`None`: off the map).
    // C: apply.c figurine_location_checks
    fn figurine_location_checks(&self, obj: ItemId, at: Option<Coord>) -> Option<FigurineLine> {
        let carried = self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id);
        if carried && self.plight.uswallow {
            return Some(FigurineLine::NoRoomInHere);
        }
        let Some(at) = at else {
            return Some(FigurineLine::CannotPut);
        };
        let ptr = self.corpsenm(obj).map(|m| &self.ruleset.monsters[m]);
        let phases = ptr.is_some_and(passes_walls);
        if self.level.get_tile(at).is_obstructed() && !(phases && self.may_passwall(at)) {
            return Some(match self.is_tree(at) {
                true => FigurineLine::InTree,
                false => FigurineLine::InRock,
            });
        }
        let boulder = self.sobj_at(K::BOULDER, at);
        (boulder && !phases && !ptr.is_some_and(throws_rocks)).then_some(FigurineLine::OnBoulder)
    }

    /// Applying a figurine asks where to; whether it took the move already.
    // C: apply.c use_figurine
    pub(crate) fn use_figurine(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        // can't activate a figurine while swallowed
        if self.plight.uswallow {
            let here = self.hero_coord();
            if let Some(why) = self.figurine_location_checks(obj, Some(here)) {
                say(events, why.text(self.locale));
                return false;
            }
        }
        let prompt = Messages::in_what_direction(self.locale).into();
        self.ask_direction(prompt, obj, Aim::Figurine);
        false
    }

    /// The figurine is let go toward `dir` and comes to life.
    // C: apply.c use_figurine
    pub(crate) fn use_figurine_aimed(
        &mut self,
        obj: Option<ItemId>,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (Some(obj), Some((dx, dy, dz))) = (obj, dir) else {
            return false;
        };
        let u = self.hero_coord();
        let cc = isok(u.x as i32 + dx, u.y as i32 + dy);
        if let Some(why) = self.figurine_location_checks(obj, cc) {
            say(events, why.text(self.locale));
            return true;
        }
        let Some(at) = cc else {
            return true;
        };
        let how = if dx != 0 || dy != 0 {
            FigurineSet::Beside
        } else if self.is_airlevel() || self.is_waterlevel() || self.is_pool(at) {
            FigurineSet::Released
        } else if dz < 0 {
            FigurineSet::Tossed
        } else {
            FigurineSet::OnGround
        };
        let line = Messages::figurine_transforms(how, self.blind(), self.locale);
        say(events, &line);
        self.make_familiar(Some(obj), at, false, events);
        self.stop_fig_transform(obj);
        self.useup(obj);
        if self.blind() {
            self.map_invisible(at);
        }
        true
    }

    /// The timer of a cursed figurine ran out at `timeout`: it comes to life
    /// wherever it is, or tries again later.
    // C: apply.c fig_transform
    pub(crate) fn fig_transform(
        &mut self,
        figurine: ItemId,
        timeout: u64,
        events: &mut Vec<GameEvent>,
    ) {
        let silent = timeout != self.scheduler.turn; // happened while away
        let place = self.arena.items[figurine].location.clone();
        let mut cc = self.get_obj_location(figurine);
        if matches!(place, ItemLocation::CarriedBy(_)) {
            let ptr = self
                .corpsenm(figurine)
                .map(|m| self.ruleset.monsters[m].clone());
            cc = cc.zip(ptr).and_then(|(at, ptr)| self.enexto(at, &ptr));
        }
        let fits = cc.filter(|_| self.figurine_location_checks(figurine, cc).is_none());
        let Some(cc) = fits else {
            // reset the timer to try again later
            let (target, kind) = (
                ObjectTimerTarget::Active(figurine),
                ObjectTimerKind::FigTransform,
            );
            let when = u64::from(self.rnd(5000));
            let _ = self.start_object_timer(target, kind, when);
            return;
        };
        let cansee_spot = self.cansee(cc);
        if let Some(mtmp) = self.make_familiar(Some(figurine), cc, true, events) {
            self.figurine_came_alive(figurine, mtmp, cansee_spot && !silent, events);
        }
        // free figurine now
        if place == ItemLocation::CarriedBy(self.player_id) {
            self.useup(figurine);
        } else {
            self.obj_extract_self(figurine);
            self.obfree(figurine);
        }
    }

    /// What she sees of it; `seen`: the place, as it happens.
    // C: part of `fig_transform` (apply.c)
    fn figurine_came_alive(
        &mut self,
        figurine: ItemId,
        mtmp: ActorId,
        seen: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        // m_monnam yields accurate mon type, overriding hallucination
        let mut mon = m_monnam(&self.monster_view(mtmp), loc);
        if loc == Locale::En {
            mon = an(&mon);
        }
        let verb = self.figurine_verb(mtmp, ("drop", "падає"));
        let (hidden, under) = self.newcomer_hides(mtmp);
        let creeps = self.figurine_verb(mtmp, ("crawl", "повзе"));
        let then = match &under {
            Some(Some(what)) => Hides::Under(&creeps, what),
            Some(None) => Hides::Vanishes,
            None => Hides::No,
        };
        match self.arena.items[figurine].location {
            ItemLocation::CarriedBy(m) if m == self.player_id => {
                let line = match self.blind() || hidden {
                    true => Messages::something_drops_from_pack(&verb, loc),
                    false => Messages::drops_out_of(&mon, &verb, DropsFrom::YourPack, then, loc),
                };
                say(events, &line);
            }
            ItemLocation::CarriedBy(carrier) if seen && !hidden => {
                let who = self.carrier_seen(carrier);
                let from = match &who {
                    Ok(who) => DropsFrom::MonsterPack(who),
                    Err(from) => *from,
                };
                let line = Messages::drops_out_of(&mon, &verb, from, then, loc);
                say(events, &line);
            }
            ItemLocation::Floor(_) if seen => {
                let line = match hidden {
                    true => {
                        let name = self.xname_observe(figurine);
                        let name = if loc == Locale::En { an(&name) } else { name };
                        Messages::suddenly_vanishes(&name, loc)
                    }
                    false => Messages::figurine_becomes(&mon, then, loc),
                };
                say(events, &line);
            }
            _ => {}
        }
    }

    /// The monster whose pack it was, or what the newcomer seems to come out
    /// of when she cannot see that monster.
    // C: part of `fig_transform` (apply.c)
    fn carrier_seen(&self, carrier: ActorId) -> Result<String, DropsFrom<'static>> {
        let rec = &self.arena.actors[carrier];
        let (at, loc) = (rec.coord, self.locale);
        // figurine carrying monster might be invisible
        if self.canseemon(rec) && (rec.mon.wormno == 0 || self.cansee(at)) {
            let name = a_monnam(&self.monster_view(carrier), loc);
            return Ok(match loc {
                Locale::En => s_suffix(&name),
                Locale::Uk => name,
            });
        }
        Err(match self.is_pool(at) {
            true => DropsFrom::EmptyWater,
            false => DropsFrom::ThinAir,
        })
    }

    /// `locomotion(mtmp->data, def)`; `def` in English and Ukrainian.
    fn figurine_verb(&self, mtmp: ActorId, (en, uk): (&str, &str)) -> String {
        let ptr = self.mdat(mtmp);
        let def = match self.locale {
            Locale::En => en,
            Locale::Uk => uk,
        };
        ptr.map_or(def.into(), |p| {
            Messages::locomotion(gait(p), def, self.locale)
        })
    }

    /// C's `suppress_see` and `and_vanish`: whether the newcomer cannot be
    /// seen at all, and whether it goes out of sight, under an object or not.
    // C: part of `fig_transform` (apply.c)
    fn newcomer_hides(&self, mtmp: ActorId) -> (bool, Option<Option<String>>) {
        let (m, ptr) = (&self.arena.actors[mtmp], self.mdat(mtmp));
        let mimic = ptr.is_some_and(|p| p.glyph == 'm');
        let posing = mimic && m.mon.m_ap_type != MApType::Nothing;
        let unseen = (m.mon.minvis && !self.see_invisible()) || posing;
        if !m.mon.mundetected {
            return (unseen, None);
        }
        let shelter = self.arena.items_at_floor(m.coord).into_iter().next();
        match shelter.filter(|_| ptr.is_some_and(hides_under)) {
            Some(shelter) => (unseen, Some(Some(self.doname(shelter)))),
            None if mimic || ptr.is_some_and(|p| p.glyph == ';') => (true, None),
            None => (unseen, Some(None)),
        }
    }
}
