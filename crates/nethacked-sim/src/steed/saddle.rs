//! The saddle she puts on a monster (C steed.c `use_saddle`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::touch_petrifies;
use nethacked_data::monsters::pmname;
use nethacked_data::{MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{an, Messages, SaddleLine};
use nethacked_types::{Coord, Skill, SkillLevel};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::monnam::mgender;
use crate::mtravel::levels::helpless;
use crate::question::Aim;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `use_saddle(otmp)` up to its direction: whether it took time.
    // C: steed.c use_saddle
    pub(crate) fn use_saddle(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if !self.u_handsy(events) {
            return false;
        }
        if self.plight.uswallow || self.plight.uinwater {
            say(events, Messages::never_mind(self.locale));
            return false;
        }
        let prompt = Messages::in_what_direction(self.locale).to_string();
        self.ask_direction(prompt, obj, Aim::Saddle);
        false
    }

    pub(super) fn saddle_says(&self, line: SaddleLine, events: &mut Vec<GameEvent>) {
        say(events, &Messages::saddle_line(line, self.locale));
    }

    /// The rest of `use_saddle(otmp)`: `dir` is `None` where getdir failed.
    // C: steed.c use_saddle
    pub(crate) fn use_saddle_aimed(
        &mut self,
        obj: Option<ItemId>,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (Some(obj), Some((dx, dy, _))) = (obj, dir) else {
            say(events, Messages::never_mind(self.locale));
            return false;
        };
        if (dx, dy) == (0, 0) {
            self.saddle_says(SaddleLine::Yourself, events);
            return false;
        }
        let here = self.hero_coord();
        let at = isok(here.x as i32 + dx, here.y as i32 + dy);
        let mtmp = at.and_then(|at: Coord| self.m_at(at));
        let Some(mtmp) = mtmp.filter(|&m| self.canspotmon(&self.arena.actors[m])) else {
            say(events, Messages::nobody_there(self.locale));
            return true;
        };
        if self.saddle_refused(mtmp, events) || self.ending.game.is_some() {
            return true;
        }
        let chance = self.saddle_chance(obj, mtmp);
        self.maybewakesteed(mtmp, events);
        let put = (self.rn2(100) as i32) < chance;
        let view = self.monster_view(mtmp);
        if put {
            let who = nethacked_i18n::monnam::mon_nam(&view, self.locale);
            self.saddle_says(SaddleLine::PutOn(&who), events);
            if self.owornmask(obj).bits() != 0 {
                self.remove_worn_item(obj, false, events);
            }
            self.freeinv(obj, events);
            self.put_saddle_on_mon(Some(obj), mtmp, events);
        } else {
            let who = monnam_cap(&view, self.locale);
            self.saddle_says(
                SaddleLine::Resists {
                    who: &who,
                    leash: false,
                },
                events,
            );
        }
        true
    }

    /// Whether `mtmp` cannot be given a saddle, with the line of it.
    // C: part of steed.c use_saddle
    fn saddle_refused(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let (view, loc) = (self.monster_view(mtmp), self.locale);
        let (nam, cap) = (
            nethacked_i18n::monnam::mon_nam(&view, loc),
            monnam_cap(&view, loc),
        );
        if self.which_armor(mtmp, WornMask::W_SADDLE).is_some() {
            self.saddle_says(SaddleLine::NeedsNoOther(&cap), events);
            return true;
        }
        let petrifies = self.mdat(mtmp).is_some_and(touch_petrifies);
        if petrifies && self.worn.uarmg.is_none() && !self.stone_resistance() {
            self.saddle_says(SaddleLine::Touch(&nam), events);
            if !self.stone_golem_instead(events) {
                let what = an(self.pmname_of(mtmp));
                self.instapetrify(&format!("attempting to saddle {what}"), events);
                if self.ending.game.is_some() {
                    return true;
                }
            }
        }
        if self.mdat(mtmp).and_then(|d| d.id) == Some(M::AMOROUS_DEMON) {
            self.saddle_says(SaddleLine::Shame, events);
            self.exercise(Attr::Wis, false, events);
            return true;
        }
        let m = &self.arena.actors[mtmp].mon;
        if m.isminion || m.isshk || m.ispriest || m.isgd || m.iswiz {
            self.saddle_says(SaddleLine::WouldMind(&nam), events);
            return true;
        }
        if !self.can_saddle(mtmp) {
            self.saddle_says(SaddleLine::NoSuchCreature, events);
            return true;
        }
        false
    }

    /// C `pmname(mtmp->data, Mgender(mtmp))`.
    pub(super) fn pmname_of(&self, mtmp: ActorId) -> &'static str {
        let id = self.mdat(mtmp).and_then(|d| d.id);
        id.map_or("", |id| pmname(id, mgender(&self.arena.actors[mtmp])))
    }

    /// Her chance to saddle `mtmp`, in a hundred.
    // C: part of steed.c use_saddle
    fn saddle_chance(&self, obj: ItemId, mtmp: ActorId) -> i32 {
        let m = &self.arena.actors[mtmp];
        let mtame = m.tameness as i32;
        let mut chance = self.acurr(Attr::Dex) + self.acurr(Attr::Cha) / 2 + 2 * mtame;
        chance += self.hero_level() as i32 * if mtame != 0 { 20 } else { 5 };
        if mtame == 0 {
            chance -= 10 * m.level as i32;
        }
        if self.role_is(RoleId::Knight) {
            chance += 20;
        }
        chance += match self.hero.skills.level(Skill::Riding) {
            SkillLevel::Basic => 0,
            SkillLevel::Skilled => 15,
            SkillLevel::Expert => 30,
            _ => -20,
        };
        let descr = |o: Option<ItemId>, what| o.is_some_and(|o| self.objdescr_is(o, what));
        if self.confusion() || self.fumbling() || self.h_or_e(Prop::Glib) {
            chance -= 20;
        } else if descr(self.worn.uarmg, "riding gloves") || descr(self.worn.uarmf, "riding boots")
        {
            chance += 10;
        }
        if self.is_cursed(obj) {
            chance -= 50;
        }
        chance
    }

    /// C `maybewakesteed(steed)`: one that she saddles or mounts may wake.
    // C: steed.c maybewakesteed
    pub(super) fn maybewakesteed(&mut self, steed: ActorId, events: &mut Vec<GameEvent>) {
        let wasimmobile = helpless(&self.arena.actors[steed]);
        let m = &mut self.arena.actors[steed].mon;
        m.msleeping = false;
        if m.mfrozen != 0 {
            let frozen = m.mfrozen.div_ceil(2);
            // might break out of timed sleep or paralysis
            let awake = self.rn2(frozen.into()) == 0;
            let m = &mut self.arena.actors[steed].mon;
            match awake {
                true => (m.mfrozen, m.mcanmove) = (0, true),
                false => m.mfrozen = frozen, // the remaining duration is halved
            }
        }
        if wasimmobile && !helpless(&self.arena.actors[steed]) {
            let who = monnam_cap(&self.monster_view(steed), self.locale);
            self.saddle_says(SaddleLine::WakesUp(&who), events);
        }
        // regardless of waking, terminate any meal in progress
        self.finish_meating(steed);
    }
}
